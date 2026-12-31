use fretgrid_core::dsp::FFT_SIZE;
use fretgrid_core::{AudioChannelMode, Synth};
use js_sys::{Array, ArrayBuffer, Object, Promise, Reflect, Uint8Array};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    window, AnalyserNode, AudioBuffer, AudioContext, AudioContextState, Blob, BlobPropertyBag,
    ChannelSplitterNode, DisplayMediaStreamConstraints, DynamicsCompressorNode, File, GainNode,
    HtmlAudioElement, MediaDeviceInfo, MediaDeviceKind, MediaElementAudioSourceNode, MediaStream,
    MediaStreamAudioSourceNode, MediaStreamConstraints, Url,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioInputDevice {
    pub device_id: String,
    pub label: String,
}

pub struct AudioManager {
    ctx: Option<AudioContext>,
    stream: Option<MediaStream>,
    source: Option<MediaStreamAudioSourceNode>,
    splitter: Option<ChannelSplitterNode>,
    ch_gain_l: Option<GainNode>,
    ch_gain_r: Option<GainNode>,
    input_gain: Option<GainNode>,
    monitor_gain: Option<GainNode>,
    compressor: Option<DynamicsCompressorNode>,
    analyser: Option<AnalyserNode>,
    time_buf: Vec<f32>,
    pub listening: bool,
    pub sample_rate: f32,

    // Separate Song Audio Pipeline (dual-stream play-along with electric guitar input)
    song_audio_el: Option<HtmlAudioElement>,
    song_object_url: Option<String>,
    song_el_source: Option<MediaElementAudioSourceNode>,
    song_tab_stream: Option<MediaStream>,
    song_tab_source: Option<MediaStreamAudioSourceNode>,
    song_analyser: Option<AnalyserNode>,
    song_time_buf: Vec<f32>,
    pub song_tab_active: bool,
}

impl Default for AudioManager {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioManager {
    pub fn new() -> Self {
        Self {
            ctx: None,
            stream: None,
            source: None,
            splitter: None,
            ch_gain_l: None,
            ch_gain_r: None,
            input_gain: None,
            monitor_gain: None,
            compressor: None,
            analyser: None,
            time_buf: vec![0.0; FFT_SIZE],
            listening: false,
            sample_rate: 48_000.0,
            song_audio_el: None,
            song_object_url: None,
            song_el_source: None,
            song_tab_stream: None,
            song_tab_source: None,
            song_analyser: None,
            song_time_buf: vec![0.0; FFT_SIZE],
            song_tab_active: false,
        }
    }

    pub fn ensure_context(&mut self) -> Result<&AudioContext, String> {
        if self.ctx.is_none() {
            let ctx = AudioContext::new().map_err(|e| format!("AudioContext failed: {:?}", e))?;
            self.sample_rate = ctx.sample_rate();
            self.ctx = Some(ctx);
        }
        let ctx = self.ctx.as_ref().unwrap();
        if ctx.state() == AudioContextState::Suspended {
            let _ = ctx.resume();
        }
        Ok(ctx)
    }

    pub fn current_sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub fn play_pcm(&mut self, samples: &[f32], sample_rate: f32) {
        if samples.is_empty() {
            return;
        }
        let Ok(ctx) = self.ensure_context() else {
            return;
        };
        let Ok(buffer) = ctx.create_buffer(1, samples.len() as u32, sample_rate) else {
            return;
        };
        if buffer.copy_to_channel(samples, 0).is_err() {
            return;
        }
        let Ok(src) = ctx.create_buffer_source() else {
            return;
        };
        src.set_buffer(Some(&buffer));
        if src.connect_with_audio_node(&ctx.destination()).is_ok() {
            let _ = src.start();
        }
    }

    pub fn play_metronome(&mut self, accent: bool) {
        let sr = self.sample_rate;
        let pcm = Synth::metronome_click(accent, sr);
        self.play_pcm(&pcm, sr);
    }

    pub fn read_time_domain(&mut self) -> Option<&[f32]> {
        if !self.listening {
            return None;
        }
        let analyser = self.analyser.as_ref()?;
        analyser.get_float_time_domain_data(&mut self.time_buf);
        Some(&self.time_buf)
    }

    pub fn read_song_time_domain(&mut self) -> Option<&[f32]> {
        let analyser = self.song_analyser.as_ref()?;
        analyser.get_float_time_domain_data(&mut self.song_time_buf);
        Some(&self.song_time_buf)
    }

    pub fn apply_routing(
        &self,
        channel_mode: AudioChannelMode,
        gain_db: f32,
        di_monitor: bool,
    ) {
        let (gl, gr) = match channel_mode {
            AudioChannelMode::Ch1Left => (1.0_f32, 0.0_f32),
            AudioChannelMode::Ch2Right => (0.0_f32, 1.0_f32),
            AudioChannelMode::MonoMix => (0.5_f32, 0.5_f32),
        };
        if let Some(ref n) = self.ch_gain_l {
            n.gain().set_value(gl);
        }
        if let Some(ref n) = self.ch_gain_r {
            n.gain().set_value(gr);
        }
        if let Some(ref n) = self.input_gain {
            n.gain().set_value(10.0_f32.powf(gain_db / 20.0));
        }
        if let Some(ref n) = self.monitor_gain {
            n.gain().set_value(if di_monitor { 0.35 } else { 0.0 });
        }
    }

    pub fn stop_input(&mut self) {
        if let Some(ref src) = self.source {
            let _ = src.disconnect();
        }
        if let Some(ref split) = self.splitter {
            let _ = split.disconnect();
        }
        if let Some(ref gl) = self.ch_gain_l {
            let _ = gl.disconnect();
        }
        if let Some(ref gr) = self.ch_gain_r {
            let _ = gr.disconnect();
        }
        if let Some(ref ig) = self.input_gain {
            let _ = ig.disconnect();
        }
        if let Some(ref mg) = self.monitor_gain {
            let _ = mg.disconnect();
        }
        if let Some(ref comp) = self.compressor {
            let _ = comp.disconnect();
        }
        if let Some(stream) = self.stream.take() {
            let tracks = stream.get_tracks();
            for i in 0..tracks.length() {
                if let Ok(track) = tracks.get(i).dyn_into::<web_sys::MediaStreamTrack>() {
                    track.stop();
                }
            }
        }
        self.source = None;
        self.splitter = None;
        self.ch_gain_l = None;
        self.ch_gain_r = None;
        self.input_gain = None;
        self.monitor_gain = None;
        self.compressor = None;
        self.analyser = None;
        self.listening = false;
    }

    pub fn attach_stream(
        &mut self,
        stream: MediaStream,
        channel_mode: AudioChannelMode,
        gain_db: f32,
        di_monitor: bool,
    ) -> Result<f32, String> {
        self.stop_input();
        let ctx = self.ensure_context()?.clone();
        self.sample_rate = ctx.sample_rate();

        let source = ctx
            .create_media_stream_source(&stream)
            .map_err(|e| format!("create_media_stream_source failed: {:?}", e))?;
        let splitter = ctx
            .create_channel_splitter_with_number_of_outputs(2)
            .map_err(|e| format!("create_channel_splitter failed: {:?}", e))?;
        let ch_gain_l = ctx
            .create_gain()
            .map_err(|e| format!("create_gain L failed: {:?}", e))?;
        let ch_gain_r = ctx
            .create_gain()
            .map_err(|e| format!("create_gain R failed: {:?}", e))?;
        let input_gain = ctx
            .create_gain()
            .map_err(|e| format!("create_gain input failed: {:?}", e))?;
        let monitor_gain = ctx
            .create_gain()
            .map_err(|e| format!("create_gain monitor failed: {:?}", e))?;
        let compressor = ctx
            .create_dynamics_compressor()
            .map_err(|e| format!("create_dynamics_compressor failed: {:?}", e))?;
        let analyser = ctx
            .create_analyser()
            .map_err(|e| format!("create_analyser failed: {:?}", e))?;

        analyser.set_fft_size(FFT_SIZE as u32);
        analyser.set_smoothing_time_constant(0.0);

        compressor.threshold().set_value(-12.0);
        compressor.ratio().set_value(8.0);

        // Route: source -> splitter(2) -> L/R channel gains -> input_gain -> analyser
        source
            .connect_with_audio_node(&splitter)
            .map_err(|e| format!("connect splitter failed: {:?}", e))?;
        let _ = splitter.connect_with_audio_node_and_output(&ch_gain_l, 0);
        let _ = splitter.connect_with_audio_node_and_output(&ch_gain_r, 1);
        let _ = ch_gain_l.connect_with_audio_node(&input_gain);
        let _ = ch_gain_r.connect_with_audio_node(&input_gain);
        let _ = input_gain.connect_with_audio_node(&analyser);

        // Optional DI Clean Monitor branch (off by default to prevent mic feedback)
        let _ = input_gain.connect_with_audio_node(&monitor_gain);
        let _ = monitor_gain.connect_with_audio_node(&compressor);
        let _ = compressor.connect_with_audio_node(&ctx.destination());

        self.stream = Some(stream);
        self.source = Some(source);
        self.splitter = Some(splitter);
        self.ch_gain_l = Some(ch_gain_l);
        self.ch_gain_r = Some(ch_gain_r);
        self.input_gain = Some(input_gain);
        self.monitor_gain = Some(monitor_gain);
        self.compressor = Some(compressor);
        self.analyser = Some(analyser);
        self.listening = true;

        self.apply_routing(channel_mode, gain_db, di_monitor);
        Ok(self.sample_rate)
    }

    // -------------------------------------------------------------------------
    // Song AI Audio Pipeline (Files, Demo Backing Track WAV, Tab Audio Capture)
    // -------------------------------------------------------------------------

    fn ensure_song_analyser(&mut self) -> Result<AnalyserNode, String> {
        if let Some(ref a) = self.song_analyser {
            return Ok(a.clone());
        }
        let ctx = self.ensure_context()?.clone();
        let analyser = ctx
            .create_analyser()
            .map_err(|e| format!("create song analyser failed: {:?}", e))?;
        analyser.set_fft_size(FFT_SIZE as u32);
        analyser.set_smoothing_time_constant(0.0);
        self.song_analyser = Some(analyser.clone());
        Ok(analyser)
    }

    pub fn stop_song_tab_capture(&mut self) {
        if let Some(ref src) = self.song_tab_source {
            let _ = src.disconnect();
        }
        if let Some(stream) = self.song_tab_stream.take() {
            let tracks = stream.get_tracks();
            for i in 0..tracks.length() {
                if let Ok(track) = tracks.get(i).dyn_into::<web_sys::MediaStreamTrack>() {
                    track.stop();
                }
            }
        }
        self.song_tab_source = None;
        self.song_tab_active = false;
    }

    pub fn attach_song_tab_stream(&mut self, stream: MediaStream) -> Result<f32, String> {
        self.stop_song_tab_capture();
        self.pause_song_file();

        // Stop any video tracks immediately — we only need tab audio
        let vtracks = stream.get_video_tracks();
        for i in 0..vtracks.length() {
            if let Ok(vt) = vtracks.get(i).dyn_into::<web_sys::MediaStreamTrack>() {
                vt.stop();
            }
        }
        if stream.get_audio_tracks().length() == 0 {
            return Err(
                "No audio track shared. Re-try and check 'Share tab audio' in the browser dialog."
                    .into(),
            );
        }

        let ctx = self.ensure_context()?.clone();
        let analyser = self.ensure_song_analyser()?;
        let src = ctx
            .create_media_stream_source(&stream)
            .map_err(|e| format!("Tab audio source failed: {:?}", e))?;
        src.connect_with_audio_node(&analyser)
            .map_err(|e| format!("Connect tab audio failed: {:?}", e))?;

        self.song_tab_stream = Some(stream);
        self.song_tab_source = Some(src);
        self.song_tab_active = true;
        Ok(ctx.sample_rate())
    }

    pub fn load_song_blob(&mut self, blob: &Blob) -> Result<(), String> {
        self.stop_song_tab_capture();
        let url = Url::create_object_url_with_blob(blob)
            .map_err(|e| format!("createObjectURL failed: {:?}", e))?;

        if let Some(old) = self.song_object_url.replace(url.clone()) {
            let _ = Url::revoke_object_url(&old);
        }

        let el = if let Some(ref existing) = self.song_audio_el {
            existing.clone()
        } else {
            let audio_el = HtmlAudioElement::new()
                .map_err(|e| format!("HtmlAudioElement failed: {:?}", e))?;
            audio_el.set_cross_origin(Some("anonymous"));
            // Preserve concert pitch when practicing at 50%-125% speed
            let _ = Reflect::set(&audio_el, &"preservesPitch".into(), &JsValue::TRUE);
            let ctx = self.ensure_context()?.clone();
            let analyser = self.ensure_song_analyser()?;
            let src = ctx
                .create_media_element_source(&audio_el)
                .map_err(|e| format!("MediaElementAudioSourceNode failed: {:?}", e))?;
            let _ = src.connect_with_audio_node(&analyser);
            let _ = analyser.connect_with_audio_node(&ctx.destination());
            self.song_el_source = Some(src);
            self.song_audio_el = Some(audio_el.clone());
            audio_el
        };

        el.set_src(&url);
        el.load();
        Ok(())
    }

    pub fn load_song_wav_bytes(&mut self, wav_bytes: &[u8]) -> Result<(), String> {
        let arr = Uint8Array::from(wav_bytes);
        let parts = Array::new();
        parts.push(&arr.buffer());
        let bag = BlobPropertyBag::new();
        bag.set_type("audio/wav");
        let blob = Blob::new_with_buffer_source_sequence_and_options(&parts, &bag)
            .map_err(|e| format!("WAV Blob creation failed: {:?}", e))?;
        self.load_song_blob(&blob)
    }

    pub fn play_song_file(&mut self) -> Result<(), String> {
        let _ = self.ensure_context();
        if let Some(ref el) = self.song_audio_el {
            let _ = el.play();
        }
        Ok(())
    }

    pub fn pause_song_file(&self) {
        if let Some(ref el) = self.song_audio_el {
            let _ = el.pause();
        }
    }

    pub fn song_is_playing(&self) -> bool {
        self.song_audio_el
            .as_ref()
            .is_some_and(|el| !el.paused() && !el.ended())
    }

    pub fn song_current_time(&self) -> f32 {
        self.song_audio_el
            .as_ref()
            .map(|el| el.current_time() as f32)
            .unwrap_or(0.0)
    }

    pub fn song_duration(&self) -> f32 {
        self.song_audio_el
            .as_ref()
            .map(|el| {
                let d = el.duration();
                if d.is_finite() && d > 0.0 {
                    d as f32
                } else {
                    0.0
                }
            })
            .unwrap_or(0.0)
    }

    pub fn seek_song(&self, time_sec: f32) {
        if let Some(ref el) = self.song_audio_el {
            el.set_current_time(time_sec.max(0.0) as f64);
        }
    }

    pub fn set_song_speed(&self, speed: f32) {
        if let Some(ref el) = self.song_audio_el {
            el.set_playback_rate((speed as f64).clamp(0.5, 1.5));
        }
    }
}

/// Decodes any browser-supported audio File (MP3/WAV/OGG/FLAC/M4A) into mono f32 PCM.
pub async fn decode_audio_file_mono(file: &File) -> Result<(Vec<f32>, f32), String> {
    let ab_val = JsFuture::from(file.array_buffer())
        .await
        .map_err(|e| format!("Failed reading file bytes: {:?}", e))?;
    let ab: ArrayBuffer = ab_val
        .dyn_into()
        .map_err(|_| "File arrayBuffer conversion failed.".to_string())?;
    let ctx = AudioContext::new().map_err(|e| format!("AudioContext failed: {:?}", e))?;
    let decode_promise = ctx
        .decode_audio_data(&ab)
        .map_err(|e| format!("decodeAudioData rejected: {:?}", e))?;
    let decoded_val = JsFuture::from(decode_promise)
        .await
        .map_err(|e| format!("Unsupported or corrupt audio file: {:?}", e))?;
    let buf: AudioBuffer = decoded_val
        .dyn_into()
        .map_err(|_| "Decoded object was not an AudioBuffer.".to_string())?;

    let sr = buf.sample_rate();
    let channels = buf.number_of_channels();
    let len = buf.length() as usize;
    let mut mono = vec![0.0_f32; len];
    if channels > 0 {
        let mut ch_buf = vec![0.0_f32; len];
        for c in 0..channels {
            if buf.copy_from_channel(&mut ch_buf, c as i32).is_ok() {
                for (dst, &s) in mono.iter_mut().zip(ch_buf.iter()) {
                    *dst += s;
                }
            }
        }
        let scale = 1.0 / channels as f32;
        for v in &mut mono {
            *v *= scale;
        }
    }
    let _ = ctx.close();
    Ok((mono, sr))
}

/// Prompts the browser screen/tab picker to capture live audio from YouTube, Spotify, etc.
pub async fn request_tab_audio_stream() -> Result<MediaStream, String> {
    let nav = window()
        .ok_or_else(|| "No window object".to_string())?
        .navigator();
    let md = nav
        .media_devices()
        .map_err(|_| "MediaDevices API unavailable (requires HTTPS or localhost).".to_string())?;
    let opts = DisplayMediaStreamConstraints::new();
    opts.set_video(&JsValue::TRUE);
    opts.set_audio(&JsValue::TRUE);
    let promise = md
        .get_display_media_with_constraints(&opts)
        .map_err(|e| format!("Tab audio capture rejected: {:?}", e))?;
    let val = JsFuture::from(promise)
        .await
        .map_err(|e| format!("Tab audio capture cancelled or unsupported: {:?}", e))?;
    val.dyn_into::<MediaStream>()
        .map_err(|_| "Returned value was not a MediaStream.".to_string())
}

/// Requests raw electric guitar / instrument audio input (echo/noise/AGC disabled).
pub async fn request_guitar_stream(device_id: Option<&str>) -> Result<MediaStream, String> {
    let nav = window()
        .ok_or_else(|| "No window object".to_string())?
        .navigator();
    let media_devices = nav
        .media_devices()
        .map_err(|_| "MediaDevices API unavailable (requires HTTPS or localhost).".to_string())?;

    let audio_opts = Object::new();
    let _ = Reflect::set(&audio_opts, &"echoCancellation".into(), &JsValue::FALSE);
    let _ = Reflect::set(&audio_opts, &"noiseSuppression".into(), &JsValue::FALSE);
    let _ = Reflect::set(&audio_opts, &"autoGainControl".into(), &JsValue::FALSE);
    if let Some(id) = device_id {
        if !id.is_empty() {
            let exact = Object::new();
            let _ = Reflect::set(&exact, &"exact".into(), &JsValue::from_str(id));
            let _ = Reflect::set(&audio_opts, &"deviceId".into(), &exact);
        }
    }

    let constraints = MediaStreamConstraints::new();
    constraints.set_audio(&audio_opts);
    constraints.set_video(&JsValue::FALSE);

    let promise: Promise = media_devices
        .get_user_media_with_constraints(&constraints)
        .map_err(|e| format!("getUserMedia rejected: {:?}", e))?;
    let val = JsFuture::from(promise)
        .await
        .map_err(|e| format!("Microphone/Interface access denied: {:?}", e))?;
    val.dyn_into::<MediaStream>()
        .map_err(|_| "Returned value was not a MediaStream.".to_string())
}

pub async fn list_audio_inputs() -> Vec<AudioInputDevice> {
    let Some(win) = window() else {
        return Vec::new();
    };
    let Ok(md) = win.navigator().media_devices() else {
        return Vec::new();
    };
    let Ok(promise) = md.enumerate_devices() else {
        return Vec::new();
    };
    let Ok(val) = JsFuture::from(promise).await else {
        return Vec::new();
    };
    let arr = Array::from(&val);
    let mut out = Vec::new();
    let mut idx = 1usize;
    for item in arr.iter() {
        if let Ok(info) = item.dyn_into::<MediaDeviceInfo>() {
            if info.kind() == MediaDeviceKind::Audioinput {
                let raw_label = info.label();
                let label = if raw_label.trim().is_empty() {
                    format!("Audio Input {}", idx)
                } else {
                    raw_label
                };
                out.push(AudioInputDevice {
                    device_id: info.device_id(),
                    label,
                });
                idx += 1;
            }
        }
    }
    out
}

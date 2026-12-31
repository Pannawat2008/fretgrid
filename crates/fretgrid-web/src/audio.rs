use fretgrid_core::dsp::FFT_SIZE;
use fretgrid_core::{
    encode_wav_pcm16_bytes, AudioChannelMode, StemBuffers, StemPreset, Synth,
};
use js_sys::{Array, ArrayBuffer, Object, Promise, Reflect, Uint8Array};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    window, AnalyserNode, AudioBuffer, AudioBufferSourceNode, AudioContext, AudioContextState,
    BiquadFilterNode, BiquadFilterType, Blob, BlobPropertyBag, ChannelSplitterNode,
    DisplayMediaStreamConstraints, DynamicsCompressorNode, File, GainNode, HtmlAnchorElement,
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

    // Phase-locked 4-stem AudioBuffer playback (1.0x speed)
    stem_buffers: [Option<AudioBuffer>; 4],
    stem_sources: [Option<AudioBufferSourceNode>; 4],
    stem_gains: [Option<GainNode>; 4],
    stem_master: Option<GainNode>,
    stem_playing: bool,
    stem_start_ctx_time: f64,
    stem_offset_sec: f32,
    stem_duration_sec: f32,
    pub using_stem_nodes: bool,
    pub song_speed: f32,
    last_stem_gains: [f32; 4],

    // One-shot isolated chord slice audition
    audition_source: Option<AudioBufferSourceNode>,
    audition_audio_el: Option<HtmlAudioElement>,
    audition_object_url: Option<String>,

    // Live Tab Audio low-latency Mid/Side + guitar focus filter graph
    tab_splitter: Option<ChannelSplitterNode>,
    tab_mid_l: Option<GainNode>,
    tab_mid_r: Option<GainNode>,
    tab_mid_sum: Option<GainNode>,
    tab_side_l: Option<GainNode>,
    tab_side_r: Option<GainNode>,
    tab_side_sum: Option<GainNode>,
    tab_hp: Option<BiquadFilterNode>,
    tab_lp: Option<BiquadFilterNode>,
    tab_vocal_cut: Option<BiquadFilterNode>,
    tab_mid_guitar_trim: Option<GainNode>,
    tab_minus_eq: Option<BiquadFilterNode>,
    tab_full_gain: Option<GainNode>,
    tab_guitar_gain: Option<GainNode>,
    tab_minus_gain: Option<GainNode>,
    tab_bus: Option<GainNode>,
    tab_monitor_gain: Option<GainNode>,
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
            stem_buffers: [None, None, None, None],
            stem_sources: [None, None, None, None],
            stem_gains: [None, None, None, None],
            stem_master: None,
            stem_playing: false,
            stem_start_ctx_time: 0.0,
            stem_offset_sec: 0.0,
            stem_duration_sec: 0.0,
            using_stem_nodes: false,
            song_speed: 1.0,
            last_stem_gains: [1.0, 1.0, 1.0, 1.0],
            audition_source: None,
            audition_audio_el: None,
            audition_object_url: None,
            tab_splitter: None,
            tab_mid_l: None,
            tab_mid_r: None,
            tab_mid_sum: None,
            tab_side_l: None,
            tab_side_r: None,
            tab_side_sum: None,
            tab_hp: None,
            tab_lp: None,
            tab_vocal_cut: None,
            tab_mid_guitar_trim: None,
            tab_minus_eq: None,
            tab_full_gain: None,
            tab_guitar_gain: None,
            tab_minus_gain: None,
            tab_bus: None,
            tab_monitor_gain: None,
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

        source
            .connect_with_audio_node(&splitter)
            .map_err(|e| format!("connect splitter failed: {:?}", e))?;
        let _ = splitter.connect_with_audio_node_and_output(&ch_gain_l, 0);
        let _ = splitter.connect_with_audio_node_and_output(&ch_gain_r, 1);
        let _ = ch_gain_l.connect_with_audio_node(&input_gain);
        let _ = ch_gain_r.connect_with_audio_node(&input_gain);
        let _ = input_gain.connect_with_audio_node(&analyser);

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
    // Song AI Audio Pipeline (Files, Demo Backing Track WAV, Live Tab Filter)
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

    fn disconnect_opt<N: AsRef<web_sys::AudioNode>>(node: &mut Option<N>) {
        if let Some(n) = node.take() {
            let _ = n.as_ref().disconnect();
        }
    }

    pub fn stop_song_tab_capture(&mut self) {
        Self::disconnect_opt(&mut self.song_tab_source);
        Self::disconnect_opt(&mut self.tab_splitter);
        Self::disconnect_opt(&mut self.tab_mid_l);
        Self::disconnect_opt(&mut self.tab_mid_r);
        Self::disconnect_opt(&mut self.tab_mid_sum);
        Self::disconnect_opt(&mut self.tab_side_l);
        Self::disconnect_opt(&mut self.tab_side_r);
        Self::disconnect_opt(&mut self.tab_side_sum);
        Self::disconnect_opt(&mut self.tab_hp);
        Self::disconnect_opt(&mut self.tab_lp);
        Self::disconnect_opt(&mut self.tab_vocal_cut);
        Self::disconnect_opt(&mut self.tab_mid_guitar_trim);
        Self::disconnect_opt(&mut self.tab_minus_eq);
        Self::disconnect_opt(&mut self.tab_full_gain);
        Self::disconnect_opt(&mut self.tab_guitar_gain);
        Self::disconnect_opt(&mut self.tab_minus_gain);
        Self::disconnect_opt(&mut self.tab_bus);
        Self::disconnect_opt(&mut self.tab_monitor_gain);

        if let Some(stream) = self.song_tab_stream.take() {
            let tracks = stream.get_tracks();
            for i in 0..tracks.length() {
                if let Ok(track) = tracks.get(i).dyn_into::<web_sys::MediaStreamTrack>() {
                    track.stop();
                }
            }
        }
        self.song_tab_active = false;
    }

    pub fn attach_song_tab_stream(
        &mut self,
        stream: MediaStream,
        preset: StemPreset,
        monitor_on: bool,
    ) -> Result<f32, String> {
        self.stop_song_tab_capture();
        self.pause_stems();
        self.pause_song_element();
        self.using_stem_nodes = false;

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

        // Low-latency live Mid/Side + guitar focus / vocal cut filter matrix
        let splitter = ctx
            .create_channel_splitter_with_number_of_outputs(2)
            .map_err(|e| format!("Tab splitter failed: {:?}", e))?;
        let mid_l = ctx.create_gain().map_err(|e| format!("{:?}", e))?;
        let mid_r = ctx.create_gain().map_err(|e| format!("{:?}", e))?;
        let mid_sum = ctx.create_gain().map_err(|e| format!("{:?}", e))?;
        let side_l = ctx.create_gain().map_err(|e| format!("{:?}", e))?;
        let side_r = ctx.create_gain().map_err(|e| format!("{:?}", e))?;
        let side_sum = ctx.create_gain().map_err(|e| format!("{:?}", e))?;
        let hp = ctx.create_biquad_filter().map_err(|e| format!("{:?}", e))?;
        let lp = ctx.create_biquad_filter().map_err(|e| format!("{:?}", e))?;
        let vocal_cut = ctx.create_biquad_filter().map_err(|e| format!("{:?}", e))?;
        let mid_guitar_trim = ctx.create_gain().map_err(|e| format!("{:?}", e))?;
        let minus_eq = ctx.create_biquad_filter().map_err(|e| format!("{:?}", e))?;
        let full_gain = ctx.create_gain().map_err(|e| format!("{:?}", e))?;
        let guitar_gain = ctx.create_gain().map_err(|e| format!("{:?}", e))?;
        let minus_gain = ctx.create_gain().map_err(|e| format!("{:?}", e))?;
        let tab_bus = ctx.create_gain().map_err(|e| format!("{:?}", e))?;
        let tab_monitor = ctx.create_gain().map_err(|e| format!("{:?}", e))?;

        mid_l.gain().set_value(0.5);
        mid_r.gain().set_value(0.5);
        side_l.gain().set_value(0.5);
        side_r.gain().set_value(-0.5);

        hp.set_type(BiquadFilterType::Highpass);
        hp.frequency().set_value(115.0);
        lp.set_type(BiquadFilterType::Lowpass);
        lp.frequency().set_value(4600.0);
        vocal_cut.set_type(BiquadFilterType::Peaking);
        vocal_cut.frequency().set_value(1200.0);
        vocal_cut.q().set_value(1.1);
        vocal_cut.gain().set_value(-7.0);
        mid_guitar_trim.gain().set_value(0.45);

        minus_eq.set_type(BiquadFilterType::Peaking);
        minus_eq.frequency().set_value(850.0);
        minus_eq.q().set_value(0.8);
        minus_eq.gain().set_value(-6.0);

        // Full branch
        let _ = src.connect_with_audio_node(&full_gain);
        let _ = full_gain.connect_with_audio_node(&tab_bus);

        // Mid/Side splitter
        let _ = src.connect_with_audio_node(&splitter);
        let _ = splitter.connect_with_audio_node_and_output(&mid_l, 0);
        let _ = splitter.connect_with_audio_node_and_output(&mid_r, 1);
        let _ = mid_l.connect_with_audio_node(&mid_sum);
        let _ = mid_r.connect_with_audio_node(&mid_sum);
        let _ = splitter.connect_with_audio_node_and_output(&side_l, 0);
        let _ = splitter.connect_with_audio_node_and_output(&side_r, 1);
        let _ = side_l.connect_with_audio_node(&side_sum);
        let _ = side_r.connect_with_audio_node(&side_sum);

        // Guitar Focus branch
        let _ = side_sum.connect_with_audio_node(&guitar_gain);
        let _ = mid_sum.connect_with_audio_node(&hp);
        let _ = hp.connect_with_audio_node(&lp);
        let _ = lp.connect_with_audio_node(&vocal_cut);
        let _ = vocal_cut.connect_with_audio_node(&mid_guitar_trim);
        let _ = mid_guitar_trim.connect_with_audio_node(&guitar_gain);
        let _ = guitar_gain.connect_with_audio_node(&tab_bus);

        // Minus Guitar branch
        let _ = mid_sum.connect_with_audio_node(&minus_eq);
        let _ = minus_eq.connect_with_audio_node(&minus_gain);
        let _ = minus_gain.connect_with_audio_node(&tab_bus);

        // Feed live analyser & optional speaker monitor (default OFF)
        let _ = tab_bus.connect_with_audio_node(&analyser);
        let _ = tab_bus.connect_with_audio_node(&tab_monitor);
        let _ = tab_monitor.connect_with_audio_node(&ctx.destination());

        self.song_tab_stream = Some(stream);
        self.song_tab_source = Some(src);
        self.tab_splitter = Some(splitter);
        self.tab_mid_l = Some(mid_l);
        self.tab_mid_r = Some(mid_r);
        self.tab_mid_sum = Some(mid_sum);
        self.tab_side_l = Some(side_l);
        self.tab_side_r = Some(side_r);
        self.tab_side_sum = Some(side_sum);
        self.tab_hp = Some(hp);
        self.tab_lp = Some(lp);
        self.tab_vocal_cut = Some(vocal_cut);
        self.tab_mid_guitar_trim = Some(mid_guitar_trim);
        self.tab_minus_eq = Some(minus_eq);
        self.tab_full_gain = Some(full_gain);
        self.tab_guitar_gain = Some(guitar_gain);
        self.tab_minus_gain = Some(minus_gain);
        self.tab_bus = Some(tab_bus);
        self.tab_monitor_gain = Some(tab_monitor);
        self.song_tab_active = true;

        self.apply_tab_filter_mode(preset, monitor_on);
        Ok(ctx.sample_rate())
    }

    pub fn apply_tab_filter_mode(&self, preset: StemPreset, monitor_on: bool) {
        let (gf, gg, gm) = match preset {
            StemPreset::GuitarSolo => (0.0_f32, 1.35_f32, 0.0_f32),
            StemPreset::MinusGuitar => (0.0_f32, 0.0_f32, 1.0_f32),
            StemPreset::FullMix | StemPreset::Custom => (1.0_f32, 0.0_f32, 0.0_f32),
        };
        if let Some(ref n) = self.tab_full_gain {
            n.gain().set_value(gf);
        }
        if let Some(ref n) = self.tab_guitar_gain {
            n.gain().set_value(gg);
        }
        if let Some(ref n) = self.tab_minus_gain {
            n.gain().set_value(gm);
        }
        if let Some(ref n) = self.tab_monitor_gain {
            n.gain().set_value(if monitor_on { 0.9 } else { 0.0 });
        }
    }

    fn ensure_song_audio_element(&mut self) -> Result<HtmlAudioElement, String> {
        if let Some(ref existing) = self.song_audio_el {
            return Ok(existing.clone());
        }
        let audio_el =
            HtmlAudioElement::new().map_err(|e| format!("HtmlAudioElement failed: {:?}", e))?;
        audio_el.set_cross_origin(Some("anonymous"));
        let _ = Reflect::set(&audio_el, &"preservesPitch".into(), &JsValue::TRUE);
        let ctx = self.ensure_context()?.clone();
        let analyser = self.ensure_song_analyser()?;
        let src = ctx
            .create_media_element_source(&audio_el)
            .map_err(|e| format!("MediaElementAudioSourceNode failed: {:?}", e))?;
        let _ = src.connect_with_audio_node(&analyser);
        let _ = src.connect_with_audio_node(&ctx.destination());
        self.song_el_source = Some(src);
        self.song_audio_el = Some(audio_el.clone());
        Ok(audio_el)
    }

    pub fn load_song_blob(&mut self, blob: &Blob) -> Result<(), String> {
        self.stop_song_tab_capture();
        self.pause_stems();
        self.using_stem_nodes = false;
        let url = Url::create_object_url_with_blob(blob)
            .map_err(|e| format!("createObjectURL failed: {:?}", e))?;

        if let Some(old) = self.song_object_url.replace(url.clone()) {
            let _ = Url::revoke_object_url(&old);
        }
        let el = self.ensure_song_audio_element()?;
        el.set_src(&url);
        el.load();
        Ok(())
    }

    pub fn load_song_wav_bytes(&mut self, wav_bytes: &[u8]) -> Result<(), String> {
        let blob = bytes_to_wav_blob(wav_bytes)?;
        self.load_song_blob(&blob)
    }

    /// Loads a mixed stem WAV into `song_audio_el` (used when `speed != 1.0` for pitch preservation).
    pub fn load_mixed_stem_wav_at(
        &mut self,
        wav_bytes: &[u8],
        offset_sec: f32,
        speed: f32,
        auto_play: bool,
    ) -> Result<(), String> {
        self.pause_stems();
        self.using_stem_nodes = false;
        self.song_speed = speed;
        let blob = bytes_to_wav_blob(wav_bytes)?;
        let url = Url::create_object_url_with_blob(&blob)
            .map_err(|e| format!("createObjectURL failed: {:?}", e))?;
        if let Some(old) = self.song_object_url.replace(url.clone()) {
            let _ = Url::revoke_object_url(&old);
        }
        let el = self.ensure_song_audio_element()?;
        el.set_src(&url);
        el.load();
        el.set_playback_rate((speed as f64).clamp(0.5, 1.5));
        el.set_current_time(offset_sec.max(0.0) as f64);
        if auto_play {
            let _ = el.play();
        }
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Phase-locked 4-Stem AudioBuffer Playback (1.0x speed)
    // -------------------------------------------------------------------------

    fn stop_stem_sources(&mut self) {
        for slot in &mut self.stem_sources {
            if let Some(src) = slot.take() {
                let _ = web_sys::AudioScheduledSourceNode::stop(src.as_ref());
                let _ = src.disconnect();
            }
        }
    }

    pub fn load_stem_buffers(&mut self, stems: &StemBuffers) -> Result<(), String> {
        self.stop_stem_sources();
        self.stem_playing = false;
        self.stem_offset_sec = 0.0;
        self.stem_duration_sec = stems.duration_sec;

        let ctx = self.ensure_context()?.clone();
        let analyser = self.ensure_song_analyser()?;

        if self.stem_master.is_none() {
            let master = ctx
                .create_gain()
                .map_err(|e| format!("stem_master gain failed: {:?}", e))?;
            let _ = master.connect_with_audio_node(&analyser);
            let _ = master.connect_with_audio_node(&ctx.destination());
            for (i, slot) in self.stem_gains.iter_mut().enumerate() {
                let g = ctx
                    .create_gain()
                    .map_err(|e| format!("stem_gain {} failed: {:?}", i, e))?;
                let _ = g.connect_with_audio_node(&master);
                *slot = Some(g);
            }
            self.stem_master = Some(master);
        }

        let channels: [&[f32]; 4] = [
            &stems.guitar,
            &stems.bass,
            &stems.drums,
            &stems.vocals_other,
        ];
        for (i, pcm) in channels.into_iter().enumerate() {
            if pcm.is_empty() {
                self.stem_buffers[i] = None;
                continue;
            }
            let buf = ctx
                .create_buffer(1, pcm.len() as u32, stems.sample_rate)
                .map_err(|e| format!("create stem buffer {} failed: {:?}", i, e))?;
            buf.copy_to_channel(pcm, 0)
                .map_err(|e| format!("copy stem buffer {} failed: {:?}", i, e))?;
            self.stem_buffers[i] = Some(buf);
        }
        Ok(())
    }

    pub fn has_stem_buffers(&self) -> bool {
        self.stem_buffers.iter().any(|b| b.is_some())
    }

    pub fn clear_stem_buffers(&mut self) {
        self.stop_stem_sources();
        self.stem_playing = false;
        self.using_stem_nodes = false;
        self.stem_buffers = [None, None, None, None];
        self.stem_duration_sec = 0.0;
        self.stem_offset_sec = 0.0;
    }

    pub fn apply_stem_gains(&mut self, gains: [f32; 4]) {
        self.last_stem_gains = gains;
        for (i, &val) in gains.iter().enumerate() {
            if let Some(ref g) = self.stem_gains[i] {
                g.gain().set_value(val.clamp(0.0, 1.5));
            }
        }
    }

    pub fn play_stems_at(&mut self, offset_sec: f32, gains: [f32; 4]) -> Result<(), String> {
        self.pause_song_element();
        self.stop_stem_sources();
        self.apply_stem_gains(gains);
        let ctx = self.ensure_context()?.clone();
        let offset = offset_sec.clamp(0.0, (self.stem_duration_sec - 0.04).max(0.0));
        let t0 = ctx.current_time() + 0.005;
        for i in 0..4 {
            let (Some(ref buf), Some(ref g)) = (&self.stem_buffers[i], &self.stem_gains[i]) else {
                continue;
            };
            let src = ctx
                .create_buffer_source()
                .map_err(|e| format!("create stem source failed: {:?}", e))?;
            src.set_buffer(Some(buf));
            src.connect_with_audio_node(g)
                .map_err(|e| format!("connect stem source failed: {:?}", e))?;
            let _ = src.start_with_when_and_grain_offset(t0, offset as f64);
            self.stem_sources[i] = Some(src);
        }
        self.stem_start_ctx_time = t0;
        self.stem_offset_sec = offset;
        self.stem_playing = true;
        self.using_stem_nodes = true;
        Ok(())
    }

    pub fn pause_stems(&mut self) {
        if self.stem_playing {
            self.stem_offset_sec = self.song_current_time();
        }
        self.stop_stem_sources();
        self.stem_playing = false;
    }

    pub fn tick_stem_end(&mut self) -> bool {
        if self.using_stem_nodes
            && self.stem_playing
            && self.stem_duration_sec > 0.0
            && self.song_current_time() >= self.stem_duration_sec
        {
            self.stop_stem_sources();
            self.stem_playing = false;
            self.stem_offset_sec = 0.0;
            return true;
        }
        false
    }

    fn pause_song_element(&self) {
        if let Some(ref el) = self.song_audio_el {
            let _ = el.pause();
        }
    }

    pub fn play_song_file(&mut self) -> Result<(), String> {
        let _ = self.ensure_context();
        if self.using_stem_nodes && self.has_stem_buffers() {
            let off = if self.stem_offset_sec >= (self.stem_duration_sec - 0.06).max(0.0) {
                0.0
            } else {
                self.stem_offset_sec
            };
            self.play_stems_at(off, self.last_stem_gains)
        } else {
            if let Some(ref el) = self.song_audio_el {
                let _ = el.play();
            }
            Ok(())
        }
    }

    pub fn pause_song_file(&mut self) {
        if self.using_stem_nodes {
            self.pause_stems();
        }
        self.pause_song_element();
    }

    pub fn song_is_playing(&self) -> bool {
        if self.using_stem_nodes {
            self.stem_playing
        } else {
            self.song_audio_el
                .as_ref()
                .is_some_and(|el| !el.paused() && !el.ended())
        }
    }

    pub fn song_current_time(&self) -> f32 {
        if self.using_stem_nodes {
            if self.stem_playing {
                if let Some(ref ctx) = self.ctx {
                    let elapsed = (ctx.current_time() - self.stem_start_ctx_time).max(0.0) as f32;
                    return (self.stem_offset_sec + elapsed).min(self.stem_duration_sec.max(0.0));
                }
            }
            self.stem_offset_sec
        } else {
            self.song_audio_el
                .as_ref()
                .map(|el| el.current_time() as f32)
                .unwrap_or(0.0)
        }
    }

    pub fn song_duration(&self) -> f32 {
        if self.using_stem_nodes && self.stem_duration_sec > 0.0 {
            self.stem_duration_sec
        } else {
            self.song_audio_el
                .as_ref()
                .map(|el| {
                    let d = el.duration();
                    if d.is_finite() && d > 0.0 {
                        d as f32
                    } else {
                        self.stem_duration_sec
                    }
                })
                .unwrap_or(self.stem_duration_sec)
        }
    }

    pub fn seek_song(&mut self, time_sec: f32) {
        let t = time_sec.max(0.0);
        if self.using_stem_nodes && self.has_stem_buffers() {
            let clamped = t.min(self.stem_duration_sec.max(0.0));
            if self.stem_playing {
                let _ = self.play_stems_at(clamped, self.last_stem_gains);
            } else {
                self.stem_offset_sec = clamped;
            }
        } else if let Some(ref el) = self.song_audio_el {
            el.set_current_time(t as f64);
        }
    }

    pub fn set_song_speed(&mut self, speed: f32) {
        self.song_speed = speed;
        if let Some(ref el) = self.song_audio_el {
            el.set_playback_rate((speed as f64).clamp(0.5, 1.5));
        }
    }

    // -------------------------------------------------------------------------
    // Isolated Chord Slice Audition (stops previous slice to avoid overlap)
    // -------------------------------------------------------------------------

    pub fn stop_chord_audition(&mut self) {
        if let Some(src) = self.audition_source.take() {
            let _ = web_sys::AudioScheduledSourceNode::stop(src.as_ref());
            let _ = src.disconnect();
        }
        if let Some(ref el) = self.audition_audio_el {
            let _ = el.pause();
        }
    }

    pub fn play_chord_slice(&mut self, pcm: &[f32], sr: f32, speed: f32) {
        self.stop_chord_audition();
        if pcm.is_empty() {
            return;
        }
        if (speed - 1.0).abs() < 0.01 {
            let Ok(ctx) = self.ensure_context() else {
                return;
            };
            let Ok(buf) = ctx.create_buffer(1, pcm.len() as u32, sr) else {
                return;
            };
            if buf.copy_to_channel(pcm, 0).is_err() {
                return;
            }
            let Ok(src) = ctx.create_buffer_source() else {
                return;
            };
            src.set_buffer(Some(&buf));
            if src.connect_with_audio_node(&ctx.destination()).is_ok() {
                let _ = src.start();
                self.audition_source = Some(src);
            }
        } else {
            let wav = encode_wav_pcm16_bytes(pcm, sr.round() as u32);
            let Ok(blob) = bytes_to_wav_blob(&wav) else {
                return;
            };
            let Ok(url) = Url::create_object_url_with_blob(&blob) else {
                return;
            };
            if let Some(old) = self.audition_object_url.replace(url.clone()) {
                let _ = Url::revoke_object_url(&old);
            }
            let el = if let Some(ref existing) = self.audition_audio_el {
                existing.clone()
            } else if let Ok(created) = HtmlAudioElement::new() {
                let _ = Reflect::set(&created, &"preservesPitch".into(), &JsValue::TRUE);
                self.audition_audio_el = Some(created.clone());
                created
            } else {
                return;
            };
            el.set_src(&url);
            el.set_playback_rate((speed as f64).clamp(0.5, 1.5));
            let _ = el.play();
        }
    }
}

fn bytes_to_wav_blob(wav_bytes: &[u8]) -> Result<Blob, String> {
    let arr = Uint8Array::from(wav_bytes);
    let parts = Array::new();
    parts.push(&arr.buffer());
    let bag = BlobPropertyBag::new();
    bag.set_type("audio/wav");
    Blob::new_with_buffer_source_sequence_and_options(&parts, &bag)
        .map_err(|e| format!("WAV Blob creation failed: {:?}", e))
}

/// Triggers a browser download for a generated WAV file (e.g. `fretgrid-guitar.wav`).
pub fn trigger_wav_download(filename: &str, wav_bytes: &[u8]) -> Result<(), String> {
    let blob = bytes_to_wav_blob(wav_bytes)?;
    let url = Url::create_object_url_with_blob(&blob)
        .map_err(|e| format!("createObjectURL failed: {:?}", e))?;
    let doc = window()
        .and_then(|w| w.document())
        .ok_or_else(|| "Document unavailable".to_string())?;
    let el = doc
        .create_element("a")
        .map_err(|e| format!("create_element(a) failed: {:?}", e))?;
    let a: HtmlAnchorElement = el
        .dyn_into()
        .map_err(|_| "Anchor cast failed".to_string())?;
    a.set_href(&url);
    a.set_download(filename);
    a.click();
    let _ = Url::revoke_object_url(&url);
    Ok(())
}

/// Decodes any browser-supported audio File into stereo `(left, right, sample_rate)`.
pub async fn decode_audio_file_stereo(file: &File) -> Result<(Vec<f32>, Vec<f32>, f32), String> {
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
    let mut left = vec![0.0_f32; len];
    let mut right = vec![0.0_f32; len];
    if channels >= 1 {
        let _ = buf.copy_from_channel(&mut left, 0);
    }
    if channels >= 2 {
        let _ = buf.copy_from_channel(&mut right, 1);
    } else {
        right.clone_from(&left);
    }
    let _ = ctx.close();
    Ok((left, right, sr))
}

/// Decodes raw audio bytes (MP3/WAV/FLAC from neural stem APIs) into mono f32 PCM.
pub async fn decode_audio_bytes_mono(bytes: &[u8]) -> Result<(Vec<f32>, f32), String> {
    let arr = Uint8Array::from(bytes);
    let ab = arr.buffer();
    let ctx = AudioContext::new().map_err(|e| format!("AudioContext failed: {:?}", e))?;
    let decode_promise = ctx
        .decode_audio_data(&ab)
        .map_err(|e| format!("decodeAudioData rejected: {:?}", e))?;
    let decoded_val = JsFuture::from(decode_promise)
        .await
        .map_err(|e| format!("Failed decoding stem audio: {:?}", e))?;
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

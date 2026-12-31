use std::collections::VecDeque;
use std::f32::consts::PI;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::ai_provider::apply_proxy;
use crate::dsp::{fft_in_place, ifft_in_place};

pub const STEM_SAMPLE_RATE: f32 = 22_050.0;
pub const STEM_FFT_SIZE: usize = 1024;
pub const STEM_HOP_SIZE: usize = 512;
pub const STEM_HPSS_FRAMES: usize = 9;
pub const STEM_MAX_SEC: f32 = 360.0;
const STEM_HALF_BINS: usize = STEM_FFT_SIZE / 2 + 1;

pub const DEFAULT_REPLICATE_DEMUCS_VERSION: &str =
    "abf8fe28e407afa6d8e41e86a759caccc0af8e49c3c68016006b62cb0968441e";
pub const DEFAULT_CUSTOM_DEMUCS_URL: &str = "http://localhost:8000/separate";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum StemPreset {
    #[default]
    FullMix,
    GuitarSolo,
    MinusGuitar,
    Custom,
}

impl StemPreset {
    pub fn label(self) -> &'static str {
        match self {
            StemPreset::FullMix => "FULL MIX",
            StemPreset::GuitarSolo => "GUITAR SOLO",
            StemPreset::MinusGuitar => "MINUS GUITAR",
            StemPreset::Custom => "CUSTOM",
        }
    }

    pub fn cycle_quick(self) -> Self {
        match self {
            StemPreset::FullMix => StemPreset::GuitarSolo,
            StemPreset::GuitarSolo => StemPreset::MinusGuitar,
            StemPreset::MinusGuitar | StemPreset::Custom => StemPreset::FullMix,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ChordAuditionMode {
    #[default]
    IsolatedGuitar,
    SynthChord,
    Both,
}

impl ChordAuditionMode {
    pub const ALL: [ChordAuditionMode; 3] = [
        ChordAuditionMode::IsolatedGuitar,
        ChordAuditionMode::SynthChord,
        ChordAuditionMode::Both,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ChordAuditionMode::IsolatedGuitar => "ISOLATED GUITAR",
            ChordAuditionMode::SynthChord => "SYNTH CHORD",
            ChordAuditionMode::Both => "BOTH",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum StemBackendPreset {
    #[default]
    ReplicateHtdemucs6s,
    CustomDemucsHttp,
    LocalDsp,
}

impl StemBackendPreset {
    pub const CLOUD_ALL: [StemBackendPreset; 2] = [
        StemBackendPreset::ReplicateHtdemucs6s,
        StemBackendPreset::CustomDemucsHttp,
    ];

    pub fn label(self) -> &'static str {
        match self {
            StemBackendPreset::LocalDsp => "Local Rust DSP (4-Stem)",
            StemBackendPreset::ReplicateHtdemucs6s => "Replicate htdemucs_6s (6-Stem)",
            StemBackendPreset::CustomDemucsHttp => "Custom Demucs HTTP Endpoint",
        }
    }
}

/// Persisted stem separator settings — API keys are intentionally NOT stored here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StemConfig {
    pub enabled: bool,
    pub analyze_from_guitar_stem: bool,
    pub backend: StemBackendPreset,
    pub replicate_version: String,
    pub custom_endpoint_url: String,
    pub persist_key_local: bool,
    pub audition_mode: ChordAuditionMode,
}

impl Default for StemConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            analyze_from_guitar_stem: true,
            backend: StemBackendPreset::ReplicateHtdemucs6s,
            replicate_version: DEFAULT_REPLICATE_DEMUCS_VERSION.into(),
            custom_endpoint_url: DEFAULT_CUSTOM_DEMUCS_URL.into(),
            persist_key_local: false,
            audition_mode: ChordAuditionMode::IsolatedGuitar,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemMixState {
    pub preset: StemPreset,
    /// Channel order: `[guitar, bass, drums, vocals_other]`, each `0.0..=1.5`.
    pub gains: [f32; 4],
    pub muted: [bool; 4],
    pub solo: [bool; 4],
}

impl Default for StemMixState {
    fn default() -> Self {
        Self {
            preset: StemPreset::FullMix,
            gains: [1.0, 1.0, 1.0, 1.0],
            muted: [false; 4],
            solo: [false; 4],
        }
    }
}

impl StemMixState {
    pub const CHANNEL_LABELS: [&'static str; 4] = ["GUITAR", "BASS", "DRUMS", "VOCAL / OTHER"];

    pub fn effective_gains(&self) -> [f32; 4] {
        let any_solo = self.solo.iter().any(|&s| s);
        let mut out = [0.0_f32; 4];
        for i in 0..4 {
            if self.muted[i] || (any_solo && !self.solo[i]) {
                out[i] = 0.0;
            } else {
                out[i] = self.gains[i].clamp(0.0, 1.5);
            }
        }
        out
    }

    pub fn apply_preset(&mut self, preset: StemPreset) {
        self.preset = preset;
        match preset {
            StemPreset::FullMix => {
                self.gains = [1.0, 1.0, 1.0, 1.0];
                self.muted = [false; 4];
                self.solo = [false; 4];
            }
            StemPreset::GuitarSolo => {
                self.gains = [1.0, 1.0, 1.0, 1.0];
                self.muted = [false, true, true, true];
                self.solo = [true, false, false, false];
            }
            StemPreset::MinusGuitar => {
                self.gains = [1.0, 1.0, 1.0, 1.0];
                self.muted = [true, false, false, false];
                self.solo = [false; 4];
            }
            StemPreset::Custom => {}
        }
    }

    pub fn set_guitar_level(&mut self, v: f32) {
        self.gains[0] = v.clamp(0.0, 1.5);
        self.muted[0] = false;
        self.preset = StemPreset::Custom;
    }

    pub fn backing_level(&self) -> f32 {
        (self.gains[1] + self.gains[2] + self.gains[3]) / 3.0
    }

    pub fn set_backing_level(&mut self, v: f32) {
        let clamped = v.clamp(0.0, 1.5);
        self.gains[1] = clamped;
        self.gains[2] = clamped;
        self.gains[3] = clamped;
        self.preset = StemPreset::Custom;
    }

    pub fn set_channel_gain(&mut self, ch: usize, v: f32) {
        if ch < 4 {
            self.gains[ch] = v.clamp(0.0, 1.5);
            self.preset = StemPreset::Custom;
        }
    }

    pub fn toggle_mute(&mut self, ch: usize) {
        if ch < 4 {
            self.muted[ch] = !self.muted[ch];
            self.preset = StemPreset::Custom;
        }
    }

    pub fn toggle_solo(&mut self, ch: usize) {
        if ch < 4 {
            self.solo[ch] = !self.solo[ch];
            self.preset = StemPreset::Custom;
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemBuffers {
    pub sample_rate: f32,
    pub guitar: Vec<f32>,
    pub bass: Vec<f32>,
    pub drums: Vec<f32>,
    pub vocals_other: Vec<f32>,
    pub source_tag: String,
    pub duration_sec: f32,
}

impl StemBuffers {
    pub fn mix_with_gains(&self, gains: [f32; 4]) -> Vec<f32> {
        let len = self
            .guitar
            .len()
            .max(self.bass.len())
            .max(self.drums.len())
            .max(self.vocals_other.len());
        let mut out = vec![0.0_f32; len];
        for (i, dst) in out.iter_mut().enumerate() {
            let s = self.guitar.get(i).copied().unwrap_or(0.0) * gains[0]
                + self.bass.get(i).copied().unwrap_or(0.0) * gains[1]
                + self.drums.get(i).copied().unwrap_or(0.0) * gains[2]
                + self.vocals_other.get(i).copied().unwrap_or(0.0) * gains[3];
            *dst = s.clamp(-1.0, 1.0);
        }
        out
    }

    pub fn backing_mix(&self) -> Vec<f32> {
        self.mix_with_gains([0.0, 1.0, 1.0, 1.0])
    }

    /// Extracts a guitar stem slice with 15 ms raised-cosine fade-in/out for click-free audition.
    pub fn extract_guitar_slice(&self, start_sec: f32, end_sec: f32) -> Vec<f32> {
        extract_pcm_slice(&self.guitar, self.sample_rate, start_sec, end_sec)
    }

    pub fn chord_analysis_source_tag(&self) -> &'static str {
        if self.source_tag.contains("NEURAL") || self.source_tag.contains("DEMUCS") {
            "NEURAL GUITAR STEM + VITERBI"
        } else {
            "GUITAR STEM + VITERBI"
        }
    }
}

/// Selects the separated guitar stem when stems and guitar-stem analysis are enabled
/// and non-empty guitar PCM exists; otherwise falls back to the full mono mix.
pub fn select_analysis_pcm<'a>(
    full_mono: &'a [f32],
    full_sr: f32,
    stems: Option<&'a StemBuffers>,
    stems_enabled: bool,
    analyze_from_guitar_stem: bool,
) -> (&'a [f32], f32, Option<&'static str>) {
    if stems_enabled && analyze_from_guitar_stem {
        if let Some(s) = stems {
            if !s.guitar.is_empty() {
                return (&s.guitar, s.sample_rate, Some(s.chord_analysis_source_tag()));
            }
        }
    }
    (full_mono, full_sr, None)
}

/// Extracts a slice `[start_sec..end_sec]` from mono PCM with 15 ms raised-cosine edge fades.
pub fn extract_pcm_slice(pcm: &[f32], sample_rate: f32, start_sec: f32, end_sec: f32) -> Vec<f32> {
    if pcm.is_empty() || sample_rate <= 0.0 {
        return Vec::new();
    }
    let s0 = (start_sec.max(0.0) * sample_rate).floor() as usize;
    let s1 = (end_sec.max(start_sec + 0.08) * sample_rate).ceil() as usize;
    let start = s0.min(pcm.len());
    let end = s1.min(pcm.len());
    if end <= start {
        return Vec::new();
    }
    let mut slice = pcm[start..end].to_vec();
    let fade = ((0.015 * sample_rate).round() as usize).min(slice.len() / 2);
    if fade > 1 {
        let denom = (fade - 1) as f32;
        for i in 0..fade {
            let g = 0.5 * (1.0 - (PI * i as f32 / denom).cos());
            slice[i] *= g;
            let tail = slice.len() - 1 - i;
            slice[tail] *= g;
        }
    }
    slice
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn median_in_place(buf: &mut [f32]) -> f32 {
    let n = buf.len();
    if n == 0 {
        return 0.0;
    }
    buf.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    buf[n / 2]
}

fn resample_linear(input: &[f32], src_sr: f32, dst_sr: f32, max_sec: f32) -> Vec<f32> {
    if input.is_empty() {
        return Vec::new();
    }
    let sr_in = src_sr.max(8_000.0);
    let max_in = (max_sec.max(0.5) * sr_in) as usize;
    let capped = &input[..input.len().min(max_in)];
    if (sr_in - dst_sr).abs() < 1.0 {
        return capped.to_vec();
    }
    let out_len = ((capped.len() as f64) * (dst_sr as f64 / sr_in as f64)).round() as usize;
    let ratio = sr_in as f64 / dst_sr as f64;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = i as f64 * ratio;
        let idx = pos.floor() as usize;
        let frac = (pos - idx as f64) as f32;
        let s0 = capped.get(idx).copied().unwrap_or(0.0);
        let s1 = capped.get(idx + 1).copied().unwrap_or(s0);
        out.push(s0 * (1.0 - frac) + s1 * frac);
    }
    out
}

struct FrameSpec {
    idx: usize,
    mid_re: Vec<f32>,
    mid_im: Vec<f32>,
    e_mid: Vec<f32>,
    e_side: Vec<f32>,
    mag_tot: Vec<f32>,
}

/// Instant pure-Rust/WASM 4-stem separator using Mid/Side + 9-frame STFT HPSS + band masking.
/// Guarantees partition-of-unity masks summing to exact `1.0` so `guitar + bass + drums + vocals`
/// reconstructs the Mid signal cleanly with periodic sine COLA windowing.
pub fn separate_stems_dsp(left: &[f32], right: &[f32], src_sr: f32) -> StemBuffers {
    let r_src = if right.is_empty() { left } else { right };
    let l_rs = resample_linear(left, src_sr, STEM_SAMPLE_RATE, STEM_MAX_SEC);
    let mut r_rs = resample_linear(r_src, src_sr, STEM_SAMPLE_RATE, STEM_MAX_SEC);
    if r_rs.len() < l_rs.len() {
        r_rs.resize(l_rs.len(), 0.0);
    }
    let orig_len = l_rs.len();
    if orig_len == 0 {
        return StemBuffers {
            sample_rate: STEM_SAMPLE_RATE,
            guitar: Vec::new(),
            bass: Vec::new(),
            drums: Vec::new(),
            vocals_other: Vec::new(),
            source_tag: "LOCAL DSP 4-STEM".into(),
            duration_sec: 0.0,
        };
    }

    let mut mid = vec![0.0_f32; orig_len];
    let mut side = vec![0.0_f32; orig_len];
    let mut mid_energy = 0.0_f64;
    let mut side_energy = 0.0_f64;
    for i in 0..orig_len {
        let m = (l_rs[i] + r_rs[i]) * 0.5;
        let s = (l_rs[i] - r_rs[i]) * 0.5;
        mid[i] = m;
        side[i] = s;
        mid_energy += (m * m) as f64;
        side_energy += (s * s) as f64;
    }
    let track_has_stereo = side_energy > 0.015 * mid_energy;

    // Periodic sine window: w[n]^2 + w[n + N/2]^2 == 1.0 exactly (COLA at 50% overlap)
    let win: Vec<f32> = (0..STEM_FFT_SIZE)
        .map(|n| (PI * (n as f32 + 0.5) / STEM_FFT_SIZE as f32).sin())
        .collect();

    // Pad with HOP leading zeros and enough trailing zeros for exact frame alignment
    let min_padded = orig_len + STEM_HOP_SIZE * 2;
    let rem = (min_padded.saturating_sub(STEM_FFT_SIZE)) % STEM_HOP_SIZE;
    let padded_len = if min_padded < STEM_FFT_SIZE {
        STEM_FFT_SIZE
    } else if rem == 0 {
        min_padded
    } else {
        min_padded + (STEM_HOP_SIZE - rem)
    };
    let num_frames = (padded_len - STEM_FFT_SIZE) / STEM_HOP_SIZE + 1;

    let mut pad_mid = vec![0.0_f32; padded_len];
    let mut pad_side = vec![0.0_f32; padded_len];
    pad_mid[STEM_HOP_SIZE..STEM_HOP_SIZE + orig_len].copy_from_slice(&mid);
    pad_side[STEM_HOP_SIZE..STEM_HOP_SIZE + orig_len].copy_from_slice(&side);

    let mut out_guitar = vec![0.0_f32; padded_len];
    let mut out_bass = vec![0.0_f32; padded_len];
    let mut out_drums = vec![0.0_f32; padded_len];
    let mut out_vocals = vec![0.0_f32; padded_len];

    let mut m_re = vec![0.0_f32; STEM_FFT_SIZE];
    let mut m_im = vec![0.0_f32; STEM_FFT_SIZE];
    let mut s_re = vec![0.0_f32; STEM_FFT_SIZE];
    let mut s_im = vec![0.0_f32; STEM_FFT_SIZE];
    let mut synth_re = vec![0.0_f32; STEM_FFT_SIZE];
    let mut synth_im = vec![0.0_f32; STEM_FFT_SIZE];

    let bin_hz = STEM_SAMPLE_RATE / STEM_FFT_SIZE as f32;
    let half_w = STEM_HPSS_FRAMES / 2;
    let mut deque: VecDeque<FrameSpec> = VecDeque::with_capacity(STEM_HPSS_FRAMES + 1);
    let mut t_scratch = Vec::with_capacity(STEM_HPSS_FRAMES);
    let mut f_scratch = Vec::with_capacity(STEM_HPSS_FRAMES);
    let mut masks = [[0.0_f32; STEM_HALF_BINS]; 4];

    for t_step in 0..(num_frames + half_w) {
        if t_step < num_frames {
            let off = t_step * STEM_HOP_SIZE;
            for n in 0..STEM_FFT_SIZE {
                let w = win[n];
                m_re[n] = pad_mid[off + n] * w;
                m_im[n] = 0.0;
                s_re[n] = pad_side[off + n] * w;
                s_im[n] = 0.0;
            }
            fft_in_place(&mut m_re, &mut m_im);
            fft_in_place(&mut s_re, &mut s_im);

            let mut mid_re = vec![0.0_f32; STEM_HALF_BINS];
            let mut mid_im = vec![0.0_f32; STEM_HALF_BINS];
            let mut e_mid = vec![0.0_f32; STEM_HALF_BINS];
            let mut e_side = vec![0.0_f32; STEM_HALF_BINS];
            let mut mag_tot = vec![0.0_f32; STEM_HALF_BINS];
            for k in 0..STEM_HALF_BINS {
                let mr = m_re[k];
                let mi = m_im[k];
                let sr = s_re[k];
                let si = s_im[k];
                let em = mr * mr + mi * mi;
                let es = sr * sr + si * si;
                mid_re[k] = mr;
                mid_im[k] = mi;
                e_mid[k] = em;
                e_side[k] = es;
                mag_tot[k] = (em + es).sqrt();
            }
            deque.push_back(FrameSpec {
                idx: t_step,
                mid_re,
                mid_im,
                e_mid,
                e_side,
                mag_tot,
            });
        }

        if t_step < half_w {
            continue;
        }
        let t_out = t_step - half_w;
        while deque.front().is_some_and(|f| f.idx + half_w < t_out) {
            deque.pop_front();
        }
        let Some(center_pos) = deque.iter().position(|f| f.idx == t_out) else {
            continue;
        };
        let center = &deque[center_pos];

        for k in 0..STEM_HALF_BINS {
            t_scratch.clear();
            for fr in &deque {
                t_scratch.push(fr.mag_tot[k]);
            }
            let h = median_in_place(&mut t_scratch);

            f_scratch.clear();
            let k_lo = k.saturating_sub(half_w);
            let k_hi = (k + half_w).min(STEM_HALF_BINS - 1);
            f_scratch.extend_from_slice(&center.mag_tot[k_lo..=k_hi]);
            let p = median_in_place(&mut f_scratch);

            let h2 = h * h;
            let p2 = p * p;
            let m_perc = p2 / (h2 + p2 + 1e-12);
            let m_harm = 1.0 - m_perc;

            let freq = k as f32 * bin_hz;
            let em = center.e_mid[k];
            let es = center.e_side[k];
            let center_ratio = em / (em + es + 1e-12);
            let side_ratio = 1.0 - center_ratio;

            let m_drums = m_perc;
            let bass_band = smoothstep(230.0, 120.0, freq);
            let m_bass = m_harm * bass_band * (0.35 + 0.65 * center_ratio);
            let rem_harm = (m_harm - m_bass).max(0.0);

            let (m_guitar, m_vocals) = if track_has_stereo {
                let vocal_band =
                    smoothstep(220.0, 380.0, freq) * smoothstep(4200.0, 2600.0, freq);
                let high_air = smoothstep(4600.0, 6200.0, freq);
                let center_focus = (1.0 - (side_ratio * 4.0).clamp(0.0, 1.0)).powi(2);
                let vocal_share =
                    (vocal_band * center_focus * 0.85 + high_air * 0.70).clamp(0.0, 0.92);
                let mv = rem_harm * vocal_share;
                let mg = rem_harm - mv;
                (mg, mv)
            } else {
                let guitar_band =
                    smoothstep(85.0, 150.0, freq) * smoothstep(5200.0, 3800.0, freq);
                let mg = rem_harm * guitar_band;
                let mv = rem_harm - mg;
                (mg, mv)
            };

            masks[0][k] = m_guitar;
            masks[1][k] = m_bass;
            masks[2][k] = m_drums;
            masks[3][k] = m_vocals;
        }

        let off = t_out * STEM_HOP_SIZE;
        let outs: [&mut [f32]; 4] = [
            &mut out_guitar,
            &mut out_bass,
            &mut out_drums,
            &mut out_vocals,
        ];
        for (s_idx, out_buf) in outs.into_iter().enumerate() {
            let mask = &masks[s_idx];
            synth_re[0] = center.mid_re[0] * mask[0];
            synth_im[0] = 0.0;
            let nyq = STEM_FFT_SIZE / 2;
            synth_re[nyq] = center.mid_re[nyq] * mask[nyq];
            synth_im[nyq] = 0.0;
            for k in 1..nyq {
                let mk = mask[k];
                let re = center.mid_re[k] * mk;
                let im = center.mid_im[k] * mk;
                synth_re[k] = re;
                synth_im[k] = im;
                synth_re[STEM_FFT_SIZE - k] = re;
                synth_im[STEM_FFT_SIZE - k] = -im;
            }
            ifft_in_place(&mut synth_re, &mut synth_im);
            for n in 0..STEM_FFT_SIZE {
                out_buf[off + n] += synth_re[n] * win[n];
            }
        }
    }

    let end = STEM_HOP_SIZE + orig_len;
    StemBuffers {
        sample_rate: STEM_SAMPLE_RATE,
        guitar: out_guitar[STEM_HOP_SIZE..end].to_vec(),
        bass: out_bass[STEM_HOP_SIZE..end].to_vec(),
        drums: out_drums[STEM_HOP_SIZE..end].to_vec(),
        vocals_other: out_vocals[STEM_HOP_SIZE..end].to_vec(),
        source_tag: "LOCAL DSP 4-STEM".into(),
        duration_sec: orig_len as f32 / STEM_SAMPLE_RATE,
    }
}

/// Encodes mono f32 PCM into a 16-bit PCM mono WAV at the exact provided `sample_rate`.
pub fn encode_wav_pcm16_bytes(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let sr = sample_rate.max(8_000);
    let data_bytes = (samples.len() * 2) as u32;
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // Mono
    buf.extend_from_slice(&sr.to_le_bytes());
    buf.extend_from_slice(&(sr * 2).to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let pcm16 = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        buf.extend_from_slice(&pcm16.to_le_bytes());
    }
    buf
}

// -----------------------------------------------------------------------------
// Cloud Neural 6-Stem API Protocol Helpers (Replicate htdemucs_6s + Custom HTTP)
// -----------------------------------------------------------------------------

pub fn replicate_predictions_url(cors_proxy_url: &str) -> String {
    apply_proxy(cors_proxy_url, "https://api.replicate.com/v1/predictions")
}

pub fn replicate_files_url(cors_proxy_url: &str) -> String {
    apply_proxy(cors_proxy_url, "https://api.replicate.com/v1/files")
}

pub fn build_replicate_demucs_payload(version: &str, audio_uri: &str) -> String {
    let ver = if version.trim().is_empty() {
        DEFAULT_REPLICATE_DEMUCS_VERSION
    } else {
        version.trim()
    };
    json!({
        "version": ver,
        "input": {
            "audio": audio_uri,
            "model_name": "htdemucs_6s",
            "output_format": "mp3",
            "clip_mode": "rescale"
        }
    })
    .to_string()
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct NeuralStemUrls {
    pub guitar: Option<String>,
    pub bass: Option<String>,
    pub drums: Option<String>,
    pub vocals: Option<String>,
    pub piano: Option<String>,
    pub other: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReplicatePrediction {
    pub status: String,
    pub poll_url: Option<String>,
    pub error: Option<String>,
    pub stem_urls: Option<NeuralStemUrls>,
}

fn extract_stem_urls_from_obj(obj: &Value) -> NeuralStemUrls {
    let get_s = |k: &str| {
        obj.get(k)
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string())
    };
    NeuralStemUrls {
        guitar: get_s("guitar"),
        bass: get_s("bass"),
        drums: get_s("drums"),
        vocals: get_s("vocals"),
        piano: get_s("piano"),
        other: get_s("other").or_else(|| get_s("vocals_other")),
    }
}

pub fn parse_replicate_prediction(body: &str) -> Result<ReplicatePrediction, String> {
    let v: Value =
        serde_json::from_str(body).map_err(|e| format!("Invalid Replicate JSON: {}", e))?;
    let status = v
        .get("status")
        .and_then(|s| s.as_str())
        .unwrap_or("unknown")
        .to_string();
    let poll_url = v
        .get("urls")
        .and_then(|u| u.get("get"))
        .and_then(|s| s.as_str())
        .map(|s| s.to_string());
    let error = v.get("error").and_then(|e| {
        if e.is_null() {
            None
        } else if let Some(s) = e.as_str() {
            Some(s.to_string())
        } else {
            Some(e.to_string())
        }
    });
    let stem_urls = v
        .get("output")
        .filter(|o| o.is_object())
        .map(extract_stem_urls_from_obj);
    Ok(ReplicatePrediction {
        status,
        poll_url,
        error,
        stem_urls,
    })
}

pub fn parse_custom_demucs_response(body: &str) -> Result<NeuralStemUrls, String> {
    let v: Value =
        serde_json::from_str(body).map_err(|e| format!("Invalid custom Demucs JSON: {}", e))?;
    let root = v.get("stems").filter(|s| s.is_object()).unwrap_or(&v);
    let urls = extract_stem_urls_from_obj(root);
    if urls.guitar.is_none()
        && urls.bass.is_none()
        && urls.drums.is_none()
        && urls.vocals.is_none()
        && urls.other.is_none()
    {
        return Err(
            "Custom Demucs response contained no recognized stem keys (guitar/bass/drums/vocals/other)."
                .into(),
        );
    }
    Ok(urls)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song_ai::{analyze_song_pcm, generate_demo_song_stereo};
    use crate::theory::TuningId;

    fn low_band_energy(sig: &[f32], sr: f32) -> f64 {
        let n = sig.len().min(4096);
        if n < 1024 {
            return 0.0;
        }
        let mut re = vec![0.0_f32; 4096];
        let mut im = vec![0.0_f32; 4096];
        let start = sig.len() / 2 - n / 2;
        re[..n].copy_from_slice(&sig[start..(start + n)]);
        fft_in_place(&mut re, &mut im);
        let max_bin = ((110.0 * 4096.0 / sr).ceil() as usize).min(2047);
        (1..=max_bin)
            .map(|k| (re[k] * re[k] + im[k] * im[k]) as f64)
            .sum()
    }

    #[test]
    fn dsp_separator_perfect_reconstruction_and_guitar_isolation() {
        let sr = 48_000.0;
        let (left, right) = generate_demo_song_stereo(sr, 440.0);
        let stems = separate_stems_dsp(&left, &right, sr);

        let l_rs = resample_linear(&left, sr, STEM_SAMPLE_RATE, STEM_MAX_SEC);
        let r_rs = resample_linear(&right, sr, STEM_SAMPLE_RATE, STEM_MAX_SEC);
        assert_eq!(stems.guitar.len(), l_rs.len());

        // Check interior partition-of-unity exact reconstruction against Mid
        let margin = STEM_FFT_SIZE;
        let mut sq_err = 0.0_f64;
        let mut count = 0usize;
        for i in margin..(l_rs.len() - margin) {
            let mid = (l_rs[i] + r_rs[i]) * 0.5;
            let sum = stems.guitar[i] + stems.bass[i] + stems.drums[i] + stems.vocals_other[i];
            let d = (mid - sum) as f64;
            sq_err += d * d;
            count += 1;
        }
        let rms_err = (sq_err / count.max(1) as f64).sqrt();
        assert!(
            rms_err < 1e-3,
            "Expected interior reconstruction RMS error < 1e-3, got {}",
            rms_err
        );

        let g_rms = (stems.guitar.iter().map(|v| (*v * *v) as f64).sum::<f64>()
            / stems.guitar.len() as f64)
            .sqrt();
        let d_rms = (stems.drums.iter().map(|v| (*v * *v) as f64).sum::<f64>()
            / stems.drums.len() as f64)
            .sqrt();
        assert!(g_rms > 0.02, "Expected guitar stem energy > 0.02, got {}", g_rms);
        assert!(d_rms > 0.005, "Expected drums stem energy > 0.005, got {}", d_rms);

        let g_low = low_band_energy(&stems.guitar, stems.sample_rate);
        let b_low = low_band_energy(&stems.bass, stems.sample_rate);
        assert!(
            b_low > g_low * 3.0,
            "Expected bass stem to dominate <110Hz (bass={}, guitar={})",
            b_low,
            g_low
        );

        // Analyzing the isolated guitar stem directly must preserve Em -> G -> D -> C
        let tuning = TuningId::StandardE.tuning();
        let analysis = analyze_song_pcm(
            "Isolated Guitar",
            &stems.guitar,
            stems.sample_rate,
            440.0,
            &tuning,
            0,
        );
        let labels: Vec<&str> = analysis.segments.iter().map(|s| s.label.as_str()).collect();
        let expected = ["Em", "G", "D", "C"];
        let mut cursor = 0usize;
        for &exp in &expected {
            let found = labels[cursor..].iter().position(|&l| l == exp);
            assert!(
                found.is_some(),
                "Expected chord '{}' after index {} in guitar-stem sequence {:?}",
                exp,
                cursor,
                labels
            );
            cursor += found.unwrap() + 1;
        }
    }

    #[test]
    fn chord_slice_has_smooth_fades() {
        let sr = 22_050.0;
        let stems = StemBuffers {
            sample_rate: sr,
            guitar: vec![0.8_f32; sr as usize * 2],
            bass: Vec::new(),
            drums: Vec::new(),
            vocals_other: Vec::new(),
            source_tag: "TEST".into(),
            duration_sec: 2.0,
        };
        let slice = stems.extract_guitar_slice(0.5, 1.0);
        let expected = (0.5 * sr).round() as usize;
        assert!((slice.len() as i32 - expected as i32).abs() <= 2);
        assert!(slice.first().copied().unwrap_or(1.0).abs() < 1e-4);
        assert!(slice.last().copied().unwrap_or(1.0).abs() < 1e-4);
        assert!((slice[slice.len() / 2] - 0.8).abs() < 1e-4);
    }

    #[test]
    fn replicate_and_custom_demucs_parsers() {
        let payload = build_replicate_demucs_payload("", "data:audio/wav;base64,AAA=");
        let pv: Value = serde_json::from_str(&payload).unwrap();
        assert_eq!(pv["input"]["model_name"], "htdemucs_6s");
        assert_eq!(pv["version"], DEFAULT_REPLICATE_DEMUCS_VERSION);

        let pred_json = r#"{
            "status": "succeeded",
            "urls": { "get": "https://api.replicate.com/v1/predictions/abc123" },
            "output": {
                "guitar": "https://replicate.delivery/guitar.mp3",
                "bass": "https://replicate.delivery/bass.mp3",
                "drums": "https://replicate.delivery/drums.mp3",
                "vocals": "https://replicate.delivery/vocals.mp3",
                "piano": "https://replicate.delivery/piano.mp3",
                "other": "https://replicate.delivery/other.mp3"
            }
        }"#;
        let pred = parse_replicate_prediction(pred_json).unwrap();
        assert_eq!(pred.status, "succeeded");
        assert_eq!(
            pred.poll_url.as_deref(),
            Some("https://api.replicate.com/v1/predictions/abc123")
        );
        let stems = pred.stem_urls.unwrap();
        assert_eq!(
            stems.guitar.as_deref(),
            Some("https://replicate.delivery/guitar.mp3")
        );
        assert_eq!(
            stems.piano.as_deref(),
            Some("https://replicate.delivery/piano.mp3")
        );

        let custom_json = r#"{"stems":{"guitar":"https://example.com/g.wav","drums":"https://example.com/d.wav"}}"#;
        let custom = parse_custom_demucs_response(custom_json).unwrap();
        assert_eq!(custom.guitar.as_deref(), Some("https://example.com/g.wav"));
        assert_eq!(custom.drums.as_deref(), Some("https://example.com/d.wav"));
        assert!(custom.bass.is_none());

        let proxied = replicate_predictions_url("https://w.workers.dev/?url=");
        assert!(proxied.starts_with("https://w.workers.dev/?url=https%3A%2F%2Fapi.replicate.com"));
    }

    #[test]
    fn stem_mix_solo_mute_logic() {
        let mut mix = StemMixState::default();
        assert_eq!(mix.effective_gains(), [1.0, 1.0, 1.0, 1.0]);
        mix.apply_preset(StemPreset::GuitarSolo);
        assert_eq!(mix.effective_gains(), [1.0, 0.0, 0.0, 0.0]);
        mix.apply_preset(StemPreset::MinusGuitar);
        assert_eq!(mix.effective_gains(), [0.0, 1.0, 1.0, 1.0]);
        assert_eq!(StemPreset::FullMix.cycle_quick(), StemPreset::GuitarSolo);
        assert_eq!(StemPreset::GuitarSolo.cycle_quick(), StemPreset::MinusGuitar);
        assert_eq!(StemPreset::MinusGuitar.cycle_quick(), StemPreset::FullMix);
    }

    #[test]
    fn stem_config_defaults_and_select_analysis_pcm() {
        assert!(StemConfig::default().analyze_from_guitar_stem);
        let parsed: StemConfig = serde_json::from_str(r#"{"enabled":true}"#).unwrap();
        assert!(parsed.analyze_from_guitar_stem);

        let full_mono = vec![0.1_f32; 8];
        let full_sr = 48_000.0;
        let local_stems = StemBuffers {
            sample_rate: 22_050.0,
            guitar: vec![0.5_f32; 4],
            bass: Vec::new(),
            drums: Vec::new(),
            vocals_other: Vec::new(),
            source_tag: "LOCAL DSP 4-STEM".into(),
            duration_sec: 1.0,
        };
        let (pcm, sr, tag) =
            select_analysis_pcm(&full_mono, full_sr, Some(&local_stems), true, true);
        assert_eq!(pcm, local_stems.guitar.as_slice());
        assert_eq!(sr, 22_050.0);
        assert_eq!(tag, Some("GUITAR STEM + VITERBI"));

        let mut neural_stems = local_stems.clone();
        neural_stems.source_tag = "NEURAL HTDEMUCS_6S".into();
        let (_, _, tag) =
            select_analysis_pcm(&full_mono, full_sr, Some(&neural_stems), true, true);
        assert_eq!(tag, Some("NEURAL GUITAR STEM + VITERBI"));

        let mut custom_stems = local_stems.clone();
        custom_stems.source_tag = "CUSTOM DEMUCS API".into();
        let (_, _, tag) =
            select_analysis_pcm(&full_mono, full_sr, Some(&custom_stems), true, true);
        assert_eq!(tag, Some("NEURAL GUITAR STEM + VITERBI"));

        // Fallbacks to full mix
        for (stems_opt, enabled, guitar_mode) in [
            (Some(&local_stems), false, true),
            (Some(&local_stems), true, false),
            (None, true, true),
        ] {
            let (p, s, t) =
                select_analysis_pcm(&full_mono, full_sr, stems_opt, enabled, guitar_mode);
            assert_eq!(p, full_mono.as_slice());
            assert_eq!(s, full_sr);
            assert_eq!(t, None);
        }

        let mut empty_guitar = local_stems;
        empty_guitar.guitar.clear();
        let (p, s, t) = select_analysis_pcm(&full_mono, full_sr, Some(&empty_guitar), true, true);
        assert_eq!(p, full_mono.as_slice());
        assert_eq!(s, full_sr);
        assert_eq!(t, None);
    }
}

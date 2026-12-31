use std::collections::VecDeque;
use std::f32::consts::PI;

use crate::chords::ChordQuality;
use crate::theory::{freq_to_midi_cents, midi_to_freq, midi_to_note_label, PitchClass, Tuning, NUM_STRINGS};

pub const FFT_SIZE: usize = 4096;
pub const WAVEFORM_LEN: usize = 256;
pub const SPECTRUM_BINS: usize = 48;
pub const PITCH_HISTORY_LEN: usize = 96;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DspConfig {
    pub sample_rate: f32,
    pub input_gain_db: f32,
    pub noise_gate_db: f32,
    pub a4_hz: f32,
}

impl Default for DspConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            input_gain_db: 6.0,
            noise_gate_db: -48.0,
            a4_hz: 440.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PitchReading {
    pub freq_hz: f32,
    pub midi: u8,
    pub pitch_class: PitchClass,
    pub note_label: String,
    pub cents: f32,
    pub confidence: f32,
    pub nearest_string: usize,
    pub string_cents: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordReading {
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub label: String,
    pub confidence: f32,
    pub pitch_classes: Vec<PitchClass>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StringVibration {
    pub amplitude: f32,
    pub phase: f32,
    pub freq_hz: f32,
    pub active_fret: Option<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioTelemetry {
    pub rms_db: f32,
    pub peak_db: f32,
    pub gate_open: bool,
    pub pitch: Option<PitchReading>,
    pub chord: Option<ChordReading>,
    pub waveform: [f32; WAVEFORM_LEN],
    pub spectrum_bars: [f32; SPECTRUM_BINS],
    pub spectrum_peaks: [f32; SPECTRUM_BINS],
    pub chromagram: [f32; 12],
    pub pitch_history: Vec<f32>,
    pub strings: [StringVibration; NUM_STRINGS],
    pub onset_detected: bool,
}

impl Default for AudioTelemetry {
    fn default() -> Self {
        Self {
            rms_db: -90.0,
            peak_db: -90.0,
            gate_open: false,
            pitch: None,
            chord: None,
            waveform: [0.0; WAVEFORM_LEN],
            spectrum_bars: [0.0; SPECTRUM_BINS],
            spectrum_peaks: [0.0; SPECTRUM_BINS],
            chromagram: [0.0; 12],
            pitch_history: Vec::with_capacity(PITCH_HISTORY_LEN),
            strings: [StringVibration::default(); NUM_STRINGS],
            onset_detected: false,
        }
    }
}

struct ChordTemplate {
    root: PitchClass,
    quality: ChordQuality,
    weights: [f32; 12],
    norm: f32,
}

pub struct DspEngine {
    hann_window: Vec<f32>,
    re: Vec<f32>,
    im: Vec<f32>,
    diff_buf: Vec<f32>,
    cmndf_buf: Vec<f32>,
    cond_buf: Vec<f32>,
    templates: Vec<ChordTemplate>,
    gate_open: bool,
    prev_rms: f32,
    pitch_median_buf: VecDeque<f32>,
    chord_history: VecDeque<[f32; 120]>,
    smoothed_chroma: [f32; 12],
    spectrum_bars: [f32; SPECTRUM_BINS],
    spectrum_peaks: [f32; SPECTRUM_BINS],
    pitch_history: VecDeque<f32>,
    strings: [StringVibration; NUM_STRINGS],
    pub config: DspConfig,
}

impl DspEngine {
    pub fn new(config: DspConfig) -> Self {
        let hann_window: Vec<f32> = (0..FFT_SIZE)
            .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_SIZE as f32 - 1.0)).cos()))
            .collect();

        let mut templates = Vec::with_capacity(120);
        for root in PitchClass::ALL {
            for quality in ChordQuality::DSP_TEMPLATES {
                let mut w = [0.0_f32; 12];
                for &iv in quality.intervals() {
                    let pc = root.transpose(iv as i32).index();
                    w[pc] = if iv == 0 { 1.25 } else { 1.0 };
                }
                let norm = w.iter().map(|v| v * v).sum::<f32>().sqrt();
                templates.push(ChordTemplate {
                    root,
                    quality,
                    weights: w,
                    norm,
                });
            }
        }

        Self {
            hann_window,
            re: vec![0.0; FFT_SIZE],
            im: vec![0.0; FFT_SIZE],
            diff_buf: vec![0.0; FFT_SIZE / 2],
            cmndf_buf: vec![0.0; FFT_SIZE / 2],
            cond_buf: vec![0.0; FFT_SIZE],
            templates,
            gate_open: false,
            prev_rms: 0.0,
            pitch_median_buf: VecDeque::with_capacity(3),
            chord_history: VecDeque::with_capacity(5),
            smoothed_chroma: [0.0; 12],
            spectrum_bars: [0.0; SPECTRUM_BINS],
            spectrum_peaks: [0.0; SPECTRUM_BINS],
            pitch_history: VecDeque::with_capacity(PITCH_HISTORY_LEN),
            strings: [StringVibration::default(); NUM_STRINGS],
            config,
        }
    }

    pub fn reset_smoothing(&mut self) {
        self.pitch_median_buf.clear();
        self.chord_history.clear();
        self.pitch_history.clear();
        self.smoothed_chroma = [0.0; 12];
        self.gate_open = false;
    }

    /// Manually excites a string (e.g., user clicks fretboard or synth plays note/chord).
    pub fn excite_string(&mut self, string_idx: usize, fret: u8, tuning: &Tuning, amplitude: f32) {
        let s = string_idx.min(NUM_STRINGS - 1);
        let midi = tuning.midi_at(s, fret);
        let freq = midi_to_freq(midi as f32, self.config.a4_hz);
        self.strings[s].amplitude = self.strings[s].amplitude.max(amplitude.clamp(0.0, 1.0));
        self.strings[s].freq_hz = freq;
        self.strings[s].active_fret = Some(fret);
    }

    pub fn process_frame(&mut self, raw_samples: &[f32], dt_sec: f32, tuning: &Tuning) -> AudioTelemetry {
        let dt = dt_sec.clamp(0.001, 0.1);
        let gain = 10.0_f32.powf(self.config.input_gain_db / 20.0);

        // Copy latest up to FFT_SIZE samples and remove DC offset
        let copy_len = raw_samples.len().min(FFT_SIZE);
        self.cond_buf.fill(0.0);
        let offset = FFT_SIZE - copy_len;
        let mut mean = 0.0_f32;
        for &s in &raw_samples[raw_samples.len() - copy_len..] {
            mean += s;
        }
        if copy_len > 0 {
            mean /= copy_len as f32;
        }
        let mut sum_sq = 0.0_f32;
        let mut peak = 0.0_f32;
        for (i, &s) in raw_samples[raw_samples.len() - copy_len..].iter().enumerate() {
            let v = ((s - mean) * gain).clamp(-1.5, 1.5);
            self.cond_buf[offset + i] = v;
            sum_sq += v * v;
            let av = v.abs();
            if av > peak {
                peak = av;
            }
        }
        let rms = (sum_sq / FFT_SIZE as f32).sqrt();
        let rms_db = if rms > 1e-6 { 20.0 * rms.log10() } else { -90.0 };
        let peak_db = if peak > 1e-6 { 20.0 * peak.log10() } else { -90.0 };

        // Hysteresis noise gate
        if self.gate_open {
            if rms_db < self.config.noise_gate_db - 4.0 {
                self.gate_open = false;
            }
        } else if rms_db >= self.config.noise_gate_db {
            self.gate_open = true;
        }

        // Onset transient detection (sharp energy jump suppresses pick-scrape glitches)
        let onset_detected = self.gate_open && rms > (self.prev_rms * 1.9 + 0.015);
        self.prev_rms = rms * 0.6 + self.prev_rms * 0.4;

        // Trigger-stabilized waveform capture (rising zero-crossing near center)
        let waveform = self.capture_waveform();

        // Advance physical string vibration decay & phase
        let decay = (-dt * 2.1).exp();
        for sv in &mut self.strings {
            sv.amplitude *= decay;
            if sv.amplitude < 0.004 {
                sv.amplitude = 0.0;
                sv.active_fret = None;
            } else {
                // Visual standing-wave phase scaled to pleasing 60 FPS oscillation
                let vis_hz = (sv.freq_hz / 40.0).clamp(2.5, 14.0);
                sv.phase = (sv.phase + dt * vis_hz * 2.0 * PI) % (2.0 * PI);
            }
        }

        let mut pitch_out = None;
        let mut chord_out = None;

        // Compute FFT spectrum (always run for smooth falloff visualization)
        self.compute_fft_and_spectrum(dt);

        if self.gate_open {
            // Update chromagram & chord detector
            let (raw_chroma, bass_pc) = self.compute_chromagram_and_bass();
            for i in 0..12 {
                self.smoothed_chroma[i] = self.smoothed_chroma[i] * 0.65 + raw_chroma[i] * 0.35;
            }
            chord_out = self.detect_chord(&raw_chroma, bass_pc);

            // Detect single-note pitch via YIN (ignore extreme transient frame for cleaner lock)
            if !onset_detected {
                if let Some((freq_hz, confidence)) = self.detect_pitch_yin() {
                    self.pitch_median_buf.push_back(freq_hz);
                    if self.pitch_median_buf.len() > 3 {
                        self.pitch_median_buf.pop_front();
                    }
                    let stabilized_hz = median_slice(&self.pitch_median_buf);
                    let (midi, cents) = freq_to_midi_cents(stabilized_hz, self.config.a4_hz);
                    let (nearest_string, string_cents) =
                        tuning.nearest_open_string(stabilized_hz, self.config.a4_hz);

                    self.pitch_history.push_back(cents);
                    if self.pitch_history.len() > PITCH_HISTORY_LEN {
                        self.pitch_history.pop_front();
                    }

                    // Drive vibrating string visualization from live detected pitch
                    if let Some((s_idx, fret)) = tuning.preferred_position_for_midi(midi, 24) {
                        let amp = (rms * 4.2).clamp(0.25, 1.0);
                        self.strings[s_idx].amplitude = self.strings[s_idx].amplitude.max(amp);
                        self.strings[s_idx].freq_hz = stabilized_hz;
                        self.strings[s_idx].active_fret = Some(fret);
                    }

                    pitch_out = Some(PitchReading {
                        freq_hz: stabilized_hz,
                        midi,
                        pitch_class: PitchClass::from_midi(midi),
                        note_label: midi_to_note_label(midi),
                        cents,
                        confidence,
                        nearest_string,
                        string_cents,
                    });
                }
            }

            // If polyphonic chord detected cleanly, lightly excite matching chord tones on strings
            if let Some(ref ch) = chord_out {
                if ch.confidence > 0.68 && pitch_out.is_none() {
                    let amp = (rms * 2.8).clamp(0.18, 0.72);
                    for s in 0..NUM_STRINGS {
                        let pc = tuning.pitch_class_at(s, 0);
                        if ch.pitch_classes.contains(&pc) && self.strings[s].amplitude < amp * 0.5 {
                            self.strings[s].amplitude = amp * 0.65;
                            self.strings[s].freq_hz =
                                midi_to_freq(tuning.open_midi[s] as f32, self.config.a4_hz);
                        }
                    }
                }
            }
        } else {
            self.pitch_median_buf.clear();
            self.chord_history.clear();
            for c in &mut self.smoothed_chroma {
                *c *= (-dt * 6.0).exp();
            }
        }

        AudioTelemetry {
            rms_db,
            peak_db,
            gate_open: self.gate_open,
            pitch: pitch_out,
            chord: chord_out,
            waveform,
            spectrum_bars: self.spectrum_bars,
            spectrum_peaks: self.spectrum_peaks,
            chromagram: self.smoothed_chroma,
            pitch_history: self.pitch_history.iter().copied().collect(),
            strings: self.strings,
            onset_detected,
        }
    }

    fn capture_waveform(&self) -> [f32; WAVEFORM_LEN] {
        let mut out = [0.0_f32; WAVEFORM_LEN];
        let search_start = FFT_SIZE / 2 - WAVEFORM_LEN;
        let search_end = FFT_SIZE - WAVEFORM_LEN - 1;
        let mut trigger = search_start;
        for i in search_start..search_end {
            if self.cond_buf[i] <= 0.0 && self.cond_buf[i + 1] > 0.0 {
                trigger = i;
                break;
            }
        }
        for (i, dst) in out.iter_mut().enumerate() {
            *dst = self.cond_buf[trigger + i].clamp(-1.0, 1.0);
        }
        out
    }

    /// YIN pitch detector using Cumulative Mean Normalized Difference Function + parabolic interpolation.
    fn detect_pitch_yin(&mut self) -> Option<(f32, f32)> {
        let sr = self.config.sample_rate;
        let w = FFT_SIZE / 2;
        let min_tau = ((sr / 1400.0).floor() as usize).max(8);
        let max_tau = ((sr / 60.0).floor() as usize).min(w - 2);
        if min_tau >= max_tau {
            return None;
        }

        // Use most recent window aligned at end of cond_buf
        let start = FFT_SIZE - (w + max_tau).min(FFT_SIZE);
        let eff_w = (FFT_SIZE - start).saturating_sub(max_tau).min(w);
        if eff_w < 512 {
            return None;
        }
        let slice = &self.cond_buf[start..];

        self.diff_buf[0] = 0.0;
        self.cmndf_buf[0] = 1.0;

        let mut running_sum = 0.0_f32;
        for tau in 1..=max_tau {
            let mut sum = 0.0_f32;
            // Stride-1 for full precision on guitar fundamentals
            for i in 0..eff_w {
                let d = slice[i] - slice[i + tau];
                sum += d * d;
            }
            self.diff_buf[tau] = sum;
            running_sum += sum;
            self.cmndf_buf[tau] = if running_sum > 1e-12 {
                sum * (tau as f32) / running_sum
            } else {
                1.0
            };
        }

        // Absolute threshold search for first dip < 0.18
        let threshold = 0.18_f32;
        let mut best_tau = None;
        let mut tau = min_tau;
        while tau < max_tau {
            if self.cmndf_buf[tau] < threshold {
                while tau + 1 < max_tau && self.cmndf_buf[tau + 1] < self.cmndf_buf[tau] {
                    tau += 1;
                }
                best_tau = Some(tau);
                break;
            }
            tau += 1;
        }

        // Fallback to global minimum if clear periodicity exists (< 0.35)
        let tau_idx = match best_tau {
            Some(t) => t,
            None => {
                let mut g_tau = min_tau;
                let mut g_val = self.cmndf_buf[min_tau];
                for (t, &val) in self
                    .cmndf_buf
                    .iter()
                    .enumerate()
                    .take(max_tau)
                    .skip(min_tau + 1)
                {
                    if val < g_val {
                        g_val = val;
                        g_tau = t;
                    }
                }
                if g_val < 0.32 {
                    g_tau
                } else {
                    return None;
                }
            }
        };

        let confidence = (1.0 - self.cmndf_buf[tau_idx]).clamp(0.0, 1.0);
        // Parabolic interpolation around tau_idx
        let t0 = tau_idx.saturating_sub(1);
        let t2 = (tau_idx + 1).min(max_tau);
        let y0 = self.cmndf_buf[t0];
        let y1 = self.cmndf_buf[tau_idx];
        let y2 = self.cmndf_buf[t2];
        let denom = 2.0 * (2.0 * y1 - y2 - y0);
        let better_tau = if denom.abs() > 1e-8 {
            (tau_idx as f32 + (y2 - y0) / denom).clamp(min_tau as f32, max_tau as f32)
        } else {
            tau_idx as f32
        };

        let freq_hz = sr / better_tau;
        if !(60.0..=1400.0).contains(&freq_hz) {
            return None;
        }
        Some((freq_hz, confidence))
    }

    fn compute_fft_and_spectrum(&mut self, dt: f32) {
        for i in 0..FFT_SIZE {
            self.re[i] = self.cond_buf[i] * self.hann_window[i];
            self.im[i] = 0.0;
        }
        fft_in_place(&mut self.re, &mut self.im);

        let sr = self.config.sample_rate;
        let bin_hz = sr / FFT_SIZE as f32;
        let f_min = 60.0_f32;
        let f_max = 5000.0_f32;
        let half = FFT_SIZE / 2;

        for bar in 0..SPECTRUM_BINS {
            let t0 = bar as f32 / SPECTRUM_BINS as f32;
            let t1 = (bar + 1) as f32 / SPECTRUM_BINS as f32;
            let lo_hz = f_min * (f_max / f_min).powf(t0);
            let hi_hz = f_min * (f_max / f_min).powf(t1);
            let b0 = ((lo_hz / bin_hz).floor() as usize).clamp(1, half - 1);
            let b1 = ((hi_hz / bin_hz).ceil() as usize).clamp(b0 + 1, half);

            let mut max_mag = 0.0_f32;
            for b in b0..b1 {
                let mag = (self.re[b] * self.re[b] + self.im[b] * self.im[b]).sqrt() / (FFT_SIZE as f32 * 0.25);
                if mag > max_mag {
                    max_mag = mag;
                }
            }
            let db = if max_mag > 1e-6 { 20.0 * max_mag.log10() } else { -80.0 };
            let norm = ((db + 68.0) / 62.0).clamp(0.0, 1.0);

            if norm > self.spectrum_bars[bar] {
                self.spectrum_bars[bar] = self.spectrum_bars[bar] * 0.35 + norm * 0.65;
            } else {
                self.spectrum_bars[bar] = (self.spectrum_bars[bar] - dt * 1.9).max(norm);
            }
            if self.spectrum_bars[bar] >= self.spectrum_peaks[bar] {
                self.spectrum_peaks[bar] = self.spectrum_bars[bar];
            } else {
                self.spectrum_peaks[bar] = (self.spectrum_peaks[bar] - dt * 0.38).max(self.spectrum_bars[bar]);
            }
        }
    }

    fn compute_chromagram_and_bass(&self) -> ([f32; 12], Option<PitchClass>) {
        let mut chroma = [0.0_f32; 12];
        let sr = self.config.sample_rate;
        let bin_hz = sr / FFT_SIZE as f32;
        let half = FFT_SIZE / 2;

        let mut mags = [0.0_f32; FFT_SIZE / 2];
        let min_bin = ((65.0 / bin_hz).floor() as usize).max(1);
        let max_bin = ((1800.0 / bin_hz).ceil() as usize).min(half - 2);
        let mut max_bin_mag = 0.0_f32;
        for b in min_bin..=max_bin {
            let m = self.re[b].hypot(self.im[b]);
            mags[b] = m;
            if m > max_bin_mag {
                max_bin_mag = m;
            }
        }
        // Also populate boundary neighbors for peak comparisons
        if min_bin > 0 {
            mags[min_bin - 1] = self.re[min_bin - 1].hypot(self.im[min_bin - 1]);
        }
        if max_bin + 1 < half {
            mags[max_bin + 1] = self.re[max_bin + 1].hypot(self.im[max_bin + 1]);
        }

        let peak_floor = (max_bin_mag * 0.04).max(0.05);
        // 47 MIDI notes from D2 (38) through C6 (84)
        let mut note_mag = [0.0_f32; 47];

        for b in min_bin.max(1)..max_bin.min(half - 1) {
            let y_curr = mags[b];
            if y_curr > peak_floor && y_curr > mags[b - 1] && y_curr >= mags[b + 1] {
                let y0 = mags[b - 1].max(1e-9).ln();
                let y1 = y_curr.max(1e-9).ln();
                let y2 = mags[b + 1].max(1e-9).ln();
                let denom = y0 - 2.0 * y1 + y2;
                let delta = if denom.abs() > 1e-8 {
                    (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
                } else {
                    0.0
                };
                let freq = (b as f32 + delta) * bin_hz;
                let midi_exact = 69.0 + 12.0 * (freq / self.config.a4_hz).log2();
                let midi_round = midi_exact.round() as i32;
                if (midi_exact - midi_round as f32).abs() <= 0.40 && (38..=84).contains(&midi_round)
                {
                    let idx = (midi_round - 38) as usize;
                    if y_curr > note_mag[idx] {
                        note_mag[idx] = y_curr;
                    }
                }
            }
        }

        // Harmonic overtone suppression in MIDI space
        let mut clean = note_mag;
        // 3rd harmonic (+19 semitones, e.g. E3 -> B4, C3 -> G4, A3 -> E5)
        for m in 57u8..=84u8 {
            let dst = (m - 38) as usize;
            let src = (m - 19 - 38) as usize;
            clean[dst] = (clean[dst] - 0.60 * note_mag[src]).max(0.0);
        }
        // 5th harmonic (+28 semitones, e.g. E2 -> G#4 on power chords)
        for m in 66u8..=84u8 {
            let dst = (m - 38) as usize;
            let src = (m - 28 - 38) as usize;
            clean[dst] = (clean[dst] - 0.30 * note_mag[src]).max(0.0);
        }

        let max_note = clean.iter().copied().fold(0.0_f32, f32::max);
        let bass_pc = if max_note > 1e-5 {
            (38u8..=58u8)
                .find(|&m| clean[(m - 38) as usize] >= max_note * 0.14)
                .map(PitchClass::from_midi)
        } else {
            None
        };

        // Fold core guitar chord fundamental range MIDI 38..=71 into 12 pitch classes
        // (excludes high 3rd-harmonic overtones like E5=76 from A3=57)
        for m in 38u8..=71u8 {
            let weight = if m <= 67 { 1.0 } else { 0.65 };
            chroma[(m as usize) % 12] += clean[(m - 38) as usize].powf(0.85) * weight;
        }

        let max_v = chroma.iter().copied().fold(0.0_f32, f32::max);
        if max_v > 1e-6 {
            for v in &mut chroma {
                *v /= max_v;
            }
        }
        (chroma, bass_pc)
    }

    fn detect_chord(
        &mut self,
        chroma: &[f32; 12],
        bass_pc: Option<PitchClass>,
    ) -> Option<ChordReading> {
        let c_norm = chroma.iter().map(|v| v * v).sum::<f32>().sqrt();
        if c_norm < 1e-4 {
            return None;
        }

        let mut scores = [0.0_f32; 120];
        for (idx, tpl) in self.templates.iter().enumerate() {
            let dot: f32 = tpl
                .weights
                .iter()
                .zip(chroma.iter())
                .map(|(w, c)| w * c)
                .sum();
            let mut score = dot / (tpl.norm * c_norm);

            // Penalize missing chord tones
            for &iv in tpl.quality.intervals() {
                if chroma[tpl.root.transpose(iv as i32).index()] < 0.14 {
                    score *= 0.78;
                }
            }
            // Bass-root bonus
            if bass_pc == Some(tpl.root) {
                score += 0.08;
            }
            scores[idx] = score;
        }

        self.chord_history.push_back(scores);
        if self.chord_history.len() > 5 {
            self.chord_history.pop_front();
        }

        let mut avg = [0.0_f32; 120];
        let count = self.chord_history.len() as f32;
        for frame in &self.chord_history {
            for i in 0..120 {
                avg[i] += frame[i];
            }
        }
        let mut best_idx = 0;
        let mut best_score = -1.0_f32;
        for (i, v) in avg.iter().enumerate() {
            let s = *v / count;
            if s > best_score {
                best_score = s;
                best_idx = i;
            }
        }

        if best_score < 0.70 {
            return None;
        }
        let tpl = &self.templates[best_idx];
        let pcs = tpl
            .quality
            .intervals()
            .iter()
            .map(|&iv| tpl.root.transpose(iv as i32))
            .collect();
        Some(ChordReading {
            root: tpl.root,
            quality: tpl.quality,
            label: tpl.quality.format_chord(tpl.root),
            confidence: best_score.clamp(0.0, 1.0),
            pitch_classes: pcs,
        })
    }
}

fn median_slice(buf: &VecDeque<f32>) -> f32 {
    let mut tmp: Vec<f32> = buf.iter().copied().collect();
    tmp.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    tmp[tmp.len() / 2]
}

/// Iterative in-place Radix-2 Cooley-Tukey FFT (`re.len()` must be a power of 2).
pub fn fft_in_place(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    debug_assert_eq!(n, im.len());
    debug_assert!(n.is_power_of_two());

    // Bit-reversal permutation
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let mut len = 2;
    while len <= n {
        let ang = -2.0 * PI / len as f32;
        let wlen_re = ang.cos();
        let wlen_im = ang.sin();
        let half = len / 2;
        for start in (0..n).step_by(len) {
            let mut w_re = 1.0_f32;
            let mut w_im = 0.0_f32;
            for k in 0..half {
                let u_re = re[start + k];
                let u_im = im[start + k];
                let v_re = re[start + k + half] * w_re - im[start + k + half] * w_im;
                let v_im = re[start + k + half] * w_im + im[start + k + half] * w_re;
                re[start + k] = u_re + v_re;
                im[start + k] = u_im + v_im;
                re[start + k + half] = u_re - v_re;
                im[start + k + half] = u_im - v_im;
                let next_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
            }
        }
        len <<= 1;
    }
}

/// Iterative in-place inverse Radix-2 FFT (`re.len()` must be a power of 2).
pub fn ifft_in_place(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    debug_assert_eq!(n, im.len());
    for v in im.iter_mut() {
        *v = -*v;
    }
    fft_in_place(re, im);
    let inv = 1.0 / n as f32;
    for i in 0..n {
        re[i] *= inv;
        im[i] = -im[i] * inv;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chords::chord_voicings;
    use crate::synth::Synth;
    use crate::theory::TuningId;

    #[test]
    fn yin_accuracy_within_2_cents_on_karplus_strong_strings() {
        let sr = 48_000.0;
        let tuning = TuningId::StandardE.tuning();
        let targets: &[(usize, u8, u8)] = &[
            (0, 0, 40), // E2
            (1, 0, 45), // A2
            (2, 0, 50), // D3
            (3, 0, 55), // G3
            (4, 0, 59), // B3
            (5, 0, 64), // E4
            (5, 12, 76), // E5
        ];

        for &(s, fret, expected_midi) in targets {
            let expected_hz = midi_to_freq(expected_midi as f32, 440.0);
            let pcm = Synth::pluck_note(expected_hz, 0.7, sr, 0.9, 0.65);
            let mut dsp = DspEngine::new(DspConfig {
                sample_rate: sr,
                input_gain_db: 6.0,
                noise_gate_db: -50.0,
                a4_hz: 440.0,
            });

            // Feed steady tail frames past the initial pick transient
            let mut last_pitch = None;
            for offset in [4096usize, 5000, 6000, 7000] {
                let end = (offset + FFT_SIZE).min(pcm.len());
                let frame = &pcm[end - FFT_SIZE..end];
                let tel = dsp.process_frame(frame, 0.016, &tuning);
                if tel.pitch.is_some() {
                    last_pitch = tel.pitch;
                }
            }
            let reading = last_pitch.unwrap_or_else(|| {
                panic!("No pitch detected for string {} fret {} ({:.2}Hz)", s, fret, expected_hz)
            });
            let cent_err = 1200.0 * (reading.freq_hz / expected_hz).log2();
            assert_eq!(
                reading.midi, expected_midi,
                "Wrong MIDI for s{} f{}: got {} ({:.2}Hz) expected {} ({:.2}Hz)",
                s, fret, reading.midi, reading.freq_hz, expected_midi, expected_hz
            );
            assert!(
                cent_err.abs() <= 2.0,
                "Pitch error too high for s{} f{}: {:.2} cents (got {:.2}Hz, expected {:.2}Hz)",
                s, fret, cent_err, reading.freq_hz, expected_hz
            );
        }
    }

    #[test]
    fn chord_detector_recognizes_strummed_chords() {
        let sr = 48_000.0;
        let tuning = TuningId::StandardE.tuning();
        let cases: &[(PitchClass, ChordQuality)] = &[
            (PitchClass::C, ChordQuality::Major),
            (PitchClass::G, ChordQuality::Major),
            (PitchClass::D, ChordQuality::Major),
            (PitchClass::E, ChordQuality::Minor),
            (PitchClass::A, ChordQuality::Minor),
            (PitchClass::E, ChordQuality::Power5),
            (PitchClass::A, ChordQuality::Dom7),
            (PitchClass::D, ChordQuality::Min7),
        ];

        let mut failures = Vec::new();
        for &(root, quality) in cases {
            let voicing = &chord_voicings(root, quality, TuningId::StandardE)[0];
            let pcm = Synth::strum_chord(voicing.frets, &tuning, 440.0, 0.9, sr, 18.0);
            let mut dsp = DspEngine::new(DspConfig {
                sample_rate: sr,
                input_gain_db: 6.0,
                noise_gate_db: -50.0,
                a4_hz: 440.0,
            });
            let mut detected = None;
            let mut last_chroma = [0.0_f32; 12];
            for step in 0..8 {
                let start = 3500 + step * 1024;
                let end = (start + FFT_SIZE).min(pcm.len());
                if end < FFT_SIZE {
                    continue;
                }
                let tel = dsp.process_frame(&pcm[end - FFT_SIZE..end], 0.02, &tuning);
                detected = tel.chord;
                last_chroma = tel.chromagram;
            }
            let got = detected
                .as_ref()
                .map(|c| format!("{}({:.2})", c.label, c.confidence))
                .unwrap_or_else(|| "None".into());
            let ok = detected
                .as_ref()
                .is_some_and(|c| c.root == root && c.quality == quality);
            if !ok {
                let ch_str: Vec<String> = PitchClass::ALL
                    .iter()
                    .enumerate()
                    .filter(|&(i, _)| last_chroma[i] > 0.05)
                    .map(|(i, pc)| format!("{}:{:.2}", pc.name_sharp(), last_chroma[i]))
                    .collect();
                failures.push(format!(
                    "Expected {} got {} | chroma=[{}]",
                    voicing.name,
                    got,
                    ch_str.join(" ")
                ));
            }
        }
        assert!(failures.is_empty(), "Chord failures:\n{}", failures.join("\n"));
    }
}

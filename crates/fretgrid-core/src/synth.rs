use std::f32::consts::PI;

use crate::chords::{chord_voicings, ChordQuality};
use crate::dsp::FFT_SIZE;
use crate::stats::DemoPattern;
use crate::theory::{midi_to_freq, PitchClass, Tuning, NUM_STRINGS};

pub struct Synth;

impl Synth {
    /// Generates a fractional-delay Karplus-Strong plucked electric guitar waveform.
    /// Accounts for the 0.5-sample phase lag of the 2-point damping filter so tuning is < 1 cent accurate.
    pub fn pluck_note(
        freq_hz: f32,
        duration_sec: f32,
        sample_rate: f32,
        velocity: f32,
        brightness: f32,
    ) -> Vec<f32> {
        let len = (duration_sec * sample_rate).max(1.0) as usize;
        if freq_hz <= 20.0 {
            return vec![0.0; len];
        }

        // Exact fractional delay length compensating for the 0.5-sample phase delay of 0.5*(y[n]+y[n-1])
        let exact_delay = (sample_rate / freq_hz) - 0.5;
        let delay_int = exact_delay.floor().max(2.0) as usize;
        let frac = (exact_delay - delay_int as f32).clamp(0.0, 0.999);
        let buf_len = delay_int + 2;

        // Deterministic white noise excitation + soft brightness lowpass + pick-position comb
        let mut ring = vec![0.0_f32; buf_len];
        let mut rng: u32 = (freq_hz * 1000.0) as u32 ^ 0x9E37_79B9;
        let mut lp = 0.0_f32;
        let exc_alpha = 0.18 + brightness.clamp(0.0, 1.0) * 0.62;
        for sample in &mut ring {
            rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
            let white = ((rng >> 8) as f32 / 8_388_608.0) - 1.0;
            lp += exc_alpha * (white - lp);
            *sample = lp;
        }
        // Remove DC from excitation buffer for clean zero-centered oscillation
        let mean: f32 = ring.iter().sum::<f32>() / ring.len() as f32;
        for sample in &mut ring {
            *sample -= mean;
        }

        // Pick position comb filter gives electric-guitar hollow midrange warmth
        let pick_offset = ((delay_int as f32 * 0.22).round() as usize).max(1);
        let orig = ring.clone();
        for i in 0..buf_len {
            let j = (i + buf_len - pick_offset) % buf_len;
            ring[i] = orig[i] - 0.45 * orig[j];
        }

        // Decay factor scaled gently by frequency so bass and treble ring naturally
        let damping = (0.9965 - (freq_hz / 4000.0) * 0.002).clamp(0.991, 0.9975);
        let mut out = Vec::with_capacity(len);
        let mut write_idx = 0usize;
        let mut prev_val = 0.0_f32;

        for n in 0..len {
            // Fractional delay read via linear interpolation between delay_int and delay_int + 1
            let r0 = (write_idx + buf_len - delay_int) % buf_len;
            let r1 = (write_idx + buf_len - delay_int - 1) % buf_len;
            let delayed = ring[r0] * (1.0 - frac) + ring[r1] * frac;
            let filtered = 0.5 * (delayed + prev_val) * damping;
            prev_val = delayed;
            ring[write_idx] = filtered;
            write_idx = (write_idx + 1) % buf_len;

            // Smooth short fade-in (2ms) and fade-out (40ms) to avoid clicks
            let fade_in = ((n as f32) / (sample_rate * 0.002)).min(1.0);
            let rem = len - n;
            let fade_out = ((rem as f32) / (sample_rate * 0.04)).min(1.0);
            out.push((filtered * velocity * fade_in * fade_out * 1.4).clamp(-1.0, 1.0));
        }
        out
    }

    /// Synthesizes a staggered multi-string electric guitar chord strum.
    pub fn strum_chord(
        frets: [Option<u8>; NUM_STRINGS],
        tuning: &Tuning,
        a4_hz: f32,
        duration_sec: f32,
        sample_rate: f32,
        strum_ms: f32,
    ) -> Vec<f32> {
        let total_len = (duration_sec * sample_rate).max(1.0) as usize;
        let stagger_samples = ((strum_ms / 1000.0) * sample_rate).max(0.0) as usize;
        let mut mix = vec![0.0_f32; total_len];
        let active_count = frets.iter().filter(|f| f.is_some()).count().max(1) as f32;
        let gain = 1.0 / active_count.sqrt();

        let mut order = 0usize;
        for (s, fret) in frets.iter().enumerate() {
            if let Some(f) = fret {
                let start = order * stagger_samples;
                if start >= total_len {
                    break;
                }
                let midi = tuning.midi_at(s, *f);
                let hz = midi_to_freq(midi as f32, a4_hz);
                let rem_sec = (total_len - start) as f32 / sample_rate;
                let note = Self::pluck_note(hz, rem_sec, sample_rate, 0.72, 0.62);
                for (i, sample) in note.into_iter().enumerate() {
                    mix[start + i] += sample * gain;
                }
                order += 1;
            }
        }
        // Soft saturation prevents digital clipping on dense 6-string strums
        for s in &mut mix {
            *s = (*s * 0.92).tanh();
        }
        mix
    }

    /// Synthesizes a short sequence of notes (for scale playback or ear-training intervals).
    pub fn play_sequence(freqs: &[f32], note_gap_sec: f32, note_dur_sec: f32, sample_rate: f32) -> Vec<f32> {
        let gap = (note_gap_sec * sample_rate) as usize;
        let note_len = (note_dur_sec * sample_rate) as usize;
        let total = freqs.len() * gap + note_len;
        let mut mix = vec![0.0_f32; total.max(1)];
        for (idx, &hz) in freqs.iter().enumerate() {
            let start = idx * gap;
            let pcm = Self::pluck_note(hz, note_dur_sec, sample_rate, 0.75, 0.65);
            for (i, v) in pcm.into_iter().enumerate() {
                if start + i < mix.len() {
                    mix[start + i] += v * 0.85;
                }
            }
        }
        for s in &mut mix {
            *s = s.tanh();
        }
        mix
    }

    /// Generates a crisp studio metronome click (accented downbeat or regular beat).
    pub fn metronome_click(accent: bool, sample_rate: f32) -> Vec<f32> {
        let len = (sample_rate * 0.032) as usize;
        let freq = if accent { 1320.0 } else { 880.0 };
        let amp = if accent { 0.65 } else { 0.42 };
        (0..len)
            .map(|i| {
                let t = i as f32 / sample_rate;
                let env = (-t * 135.0).exp();
                (2.0 * PI * freq * t).sin() * env * amp
            })
            .collect()
    }
}

/// Continuously streams realistic Karplus-Strong electric guitar audio into the DSP engine
/// so every visualizer, tuner, chord detector, and trainer works live without plugged hardware.
pub struct DemoStreamer {
    pattern: DemoPattern,
    sample_rate: f32,
    a4_hz: f32,
    buf: Vec<f32>,
    write_pos: usize,
    event_timer: f32,
    event_idx: usize,
    current_pcm: Vec<f32>,
    pcm_cursor: usize,
}

impl DemoStreamer {
    pub fn new(pattern: DemoPattern, sample_rate: f32, a4_hz: f32) -> Self {
        Self {
            pattern,
            sample_rate,
            a4_hz,
            buf: vec![0.0; FFT_SIZE],
            write_pos: 0,
            event_timer: 0.0,
            event_idx: 0,
            current_pcm: Vec::new(),
            pcm_cursor: 0,
        }
    }

    pub fn set_pattern(&mut self, pattern: DemoPattern) {
        if self.pattern != pattern {
            self.pattern = pattern;
            self.event_timer = 0.0;
            self.event_idx = 0;
            self.current_pcm.clear();
            self.pcm_cursor = 0;
        }
    }

    pub fn set_a4(&mut self, a4_hz: f32) {
        self.a4_hz = a4_hz;
    }

    /// Advances the virtual guitar stream by `dt_sec` and returns a contiguous `FFT_SIZE` frame.
    pub fn step(&mut self, dt_sec: f32, tuning: &Tuning) -> Vec<f32> {
        let dt = dt_sec.clamp(0.001, 0.05);
        self.event_timer -= dt;
        if self.event_timer <= 0.0 {
            self.trigger_next(tuning);
        }

        let n_samples = (dt * self.sample_rate).round() as usize;
        for _ in 0..n_samples {
            let s = if self.pcm_cursor < self.current_pcm.len() {
                let v = self.current_pcm[self.pcm_cursor];
                self.pcm_cursor += 1;
                v
            } else {
                0.0
            };
            self.buf[self.write_pos] = s;
            self.write_pos = (self.write_pos + 1) % FFT_SIZE;
        }

        let mut frame = Vec::with_capacity(FFT_SIZE);
        for i in 0..FFT_SIZE {
            frame.push(self.buf[(self.write_pos + i) % FFT_SIZE]);
        }
        frame
    }

    fn trigger_next(&mut self, tuning: &Tuning) {
        let sr = self.sample_rate;
        match self.pattern {
            DemoPattern::EmGdcStrum => {
                let prog = [
                    (PitchClass::E, ChordQuality::Minor),
                    (PitchClass::G, ChordQuality::Major),
                    (PitchClass::D, ChordQuality::Major),
                    (PitchClass::C, ChordQuality::Major),
                ];
                let (root, qual) = prog[self.event_idx % prog.len()];
                let voicing = &chord_voicings(root, qual, tuning.id)[0];
                self.current_pcm = Synth::strum_chord(voicing.frets, tuning, self.a4_hz, 1.55, sr, 20.0);
                self.pcm_cursor = 0;
                self.event_timer = 1.6;
            }
            DemoPattern::AmPentatonic => {
                let midi_lick = [57u8, 60, 62, 64, 67, 69, 67, 64, 62, 60];
                let midi = midi_lick[self.event_idx % midi_lick.len()];
                let hz = midi_to_freq(midi as f32, self.a4_hz);
                self.current_pcm = Synth::pluck_note(hz, 0.72, sr, 0.85, 0.68);
                self.pcm_cursor = 0;
                self.event_timer = 0.62;
            }
            DemoPattern::OpenStringSweep => {
                let s_idx = self.event_idx % NUM_STRINGS;
                let midi = tuning.open_midi[s_idx];
                let hz = midi_to_freq(midi as f32, self.a4_hz);
                self.current_pcm = Synth::pluck_note(hz, 1.35, sr, 0.9, 0.6);
                self.pcm_cursor = 0;
                self.event_timer = 1.4;
            }
            DemoPattern::A4Reference => {
                self.current_pcm = Synth::pluck_note(self.a4_hz, 2.0, sr, 0.85, 0.55);
                self.pcm_cursor = 0;
                self.event_timer = 1.9;
            }
        }
        self.event_idx = self.event_idx.wrapping_add(1);
    }
}

use std::collections::VecDeque;
use std::f32::consts::PI;

use serde::{Deserialize, Serialize};

use crate::chords::{chord_voicings, ChordQuality};
use crate::dsp::{fft_in_place, FFT_SIZE};
use crate::synth::Synth;
use crate::tabs::{Difficulty, TabExercise, TabStep};
use crate::theory::{midi_to_freq, PitchClass, Tuning, TuningId, NUM_STRINGS};

pub const HPSS_WINDOW: usize = 7;
pub const SONG_AI_SAMPLE_RATE: usize = 16_000;
const LIVE_RING_MAX_SAMPLES: usize = SONG_AI_SAMPLE_RATE * 12;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChordSegment {
    pub start_sec: f32,
    pub end_sec: f32,
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub label: String,
    pub confidence: f32,
    pub section: Option<String>,
    pub capo_shape_label: Option<String>,
    pub voicing_frets: [Option<u8>; NUM_STRINGS],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CapoSuggestion {
    pub capo_fret: u8,
    pub easy_score: f32,
    pub sample_shapes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SongAnalysis {
    pub title: String,
    pub duration_sec: f32,
    pub bpm: u16,
    pub key_root: PitchClass,
    pub key_is_minor: bool,
    pub key_label: String,
    pub suggested_capo: CapoSuggestion,
    pub segments: Vec<ChordSegment>,
    pub strumming_pattern: Option<String>,
    pub guitar_tips: Option<String>,
    pub source_tag: String,
}

impl SongAnalysis {
    /// Converts the chord timeline into a playable `TabExercise` for `03 TAB PLAYER`.
    pub fn to_tab_exercise(&self, tuning: TuningId) -> TabExercise {
        let bps = (self.bpm.max(40) as f32) / 60.0;
        let steps: Vec<TabStep> = self
            .segments
            .iter()
            .map(|seg| {
                let raw_beats = ((seg.end_sec - seg.start_sec).max(0.25) * bps).round() / 1.0;
                let beats = raw_beats.clamp(1.0, 16.0);
                let mut step = TabStep::chord(seg.voicing_frets, beats, &seg.label);
                step.annotation = seg.section.clone();
                step
            })
            .collect();

        TabExercise {
            id: format!("song-ai-{}", slugify(&self.title)),
            title: format!("{} [SONG AI]", self.title),
            category: "Song AI".into(),
            difficulty: Difficulty::Intermediate,
            bpm: self.bpm.clamp(40, 220),
            tuning,
            steps: if steps.is_empty() {
                vec![TabStep::chord([Some(0), Some(2), Some(2), Some(0), Some(0), Some(0)], 4.0, "Em")]
            } else {
                steps
            },
            is_custom: true,
        }
    }

    /// Returns the index of the active segment at `time_sec`.
    pub fn segment_index_at(&self, time_sec: f32) -> Option<usize> {
        if self.segments.is_empty() {
            return None;
        }
        let t = time_sec.max(0.0);
        if let Some(idx) = self
            .segments
            .iter()
            .position(|s| t >= s.start_sec && t < s.end_sec)
        {
            return Some(idx);
        }
        if t >= self.segments.last()?.start_sec {
            return Some(self.segments.len() - 1);
        }
        Some(0)
    }

    /// Recomputes voice-led guitar shapes and capo labels across all segments for a new capo/tuning.
    pub fn reapply_capo(&mut self, tuning: &Tuning, capo: u8) {
        let mut prev_frets: Option<[Option<u8>; NUM_STRINGS]> = None;
        for seg in &mut self.segments {
            let (frets, shape_lbl) =
                choose_voice_led_voicing(seg.root, seg.quality, tuning, capo, prev_frets);
            seg.voicing_frets = frets;
            seg.capo_shape_label = Some(shape_lbl);
            prev_frets = Some(frets);
        }
    }
}

struct Template {
    root: PitchClass,
    quality: ChordQuality,
    weights: [f32; 12],
    norm: f32,
}

fn build_templates() -> Vec<Template> {
    let mut out = Vec::with_capacity(120);
    for root in PitchClass::ALL {
        for quality in ChordQuality::DSP_TEMPLATES {
            let mut w = [0.0_f32; 12];
            for &iv in quality.intervals() {
                w[root.transpose(iv as i32).index()] = if iv == 0 { 1.25 } else { 1.0 };
            }
            let norm = w.iter().map(|v| v * v).sum::<f32>().sqrt();
            out.push(Template {
                root,
                quality,
                weights: w,
                norm,
            });
        }
    }
    out
}

/// Picks the chord voicing minimizing hand movement from the previous chord,
/// taking an optional capo fret into account.
pub fn choose_voice_led_voicing(
    root: PitchClass,
    quality: ChordQuality,
    tuning: &Tuning,
    capo: u8,
    prev_frets: Option<[Option<u8>; NUM_STRINGS]>,
) -> ([Option<u8>; NUM_STRINGS], String) {
    let shape_root = root.transpose(-(capo as i32));
    let voicings = chord_voicings(shape_root, quality, tuning.id);
    if voicings.is_empty() {
        return ([None; NUM_STRINGS], quality.format_chord(shape_root));
    }

    let prev_avg = prev_frets.and_then(|pf| {
        let vals: Vec<f32> = pf.iter().filter_map(|&f| f.map(|v| v as f32)).collect();
        if vals.is_empty() {
            None
        } else {
            Some(vals.iter().sum::<f32>() / vals.len() as f32)
        }
    });

    let best = voicings
        .iter()
        .min_by(|a, b| {
            let ca = voicing_cost(a.frets, capo, prev_avg);
            let cb = voicing_cost(b.frets, capo, prev_avg);
            ca.partial_cmp(&cb).unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or(&voicings[0]);

    let frets = best.frets.map(|f| f.map(|v| (v + capo).min(24)));
    let shape_name = quality.format_chord(shape_root);
    let label = if capo > 0 {
        format!("{} (Capo {})", shape_name, capo)
    } else {
        shape_name
    };
    (frets, label)
}

fn voicing_cost(frets: [Option<u8>; NUM_STRINGS], capo: u8, prev_avg: Option<f32>) -> f32 {
    let vals: Vec<f32> = frets
        .iter()
        .filter_map(|&f| f.map(|v| (v + capo) as f32))
        .collect();
    if vals.is_empty() {
        return 999.0;
    }
    let avg = vals.iter().sum::<f32>() / vals.len() as f32;
    let base_pref = frets
        .iter()
        .filter_map(|&f| f)
        .filter(|&v| v > 0)
        .max()
        .unwrap_or(0) as f32
        * 0.15;
    // Slight preference for open-position shapes (contain open string)
    let open_bonus = if frets.contains(&Some(0)) { -0.8 } else { 0.0 };
    let move_cost = prev_avg.map(|p| (avg - p).abs()).unwrap_or(avg * 0.4);
    move_cost + base_pref + open_bonus
}

fn is_easy_open_shape(root: PitchClass, quality: ChordQuality) -> bool {
    matches!(
        (root, quality),
        (PitchClass::C, ChordQuality::Major)
            | (PitchClass::G, ChordQuality::Major)
            | (PitchClass::D, ChordQuality::Major)
            | (PitchClass::A, ChordQuality::Major)
            | (PitchClass::E, ChordQuality::Major)
            | (PitchClass::E, ChordQuality::Minor)
            | (PitchClass::A, ChordQuality::Minor)
            | (PitchClass::D, ChordQuality::Minor)
            | (PitchClass::E, ChordQuality::Dom7)
            | (PitchClass::A, ChordQuality::Dom7)
            | (PitchClass::G, ChordQuality::Dom7)
            | (PitchClass::D, ChordQuality::Dom7)
            | (PitchClass::E, ChordQuality::Min7)
            | (PitchClass::A, ChordQuality::Min7)
            | (PitchClass::D, ChordQuality::Min7)
    )
}

/// Evaluates capo positions `0..=7` to maximize easy open-chord shapes.
pub fn suggest_capo(segments: &[ChordSegment]) -> CapoSuggestion {
    if segments.is_empty() {
        return CapoSuggestion {
            capo_fret: 0,
            easy_score: 0.0,
            sample_shapes: Vec::new(),
        };
    }
    let total_dur: f32 = segments
        .iter()
        .map(|s| (s.end_sec - s.start_sec).max(0.1))
        .sum();
    let mut best = CapoSuggestion {
        capo_fret: 0,
        easy_score: -1.0,
        sample_shapes: Vec::new(),
    };
    for capo in 0u8..=7u8 {
        let mut easy_dur = 0.0_f32;
        let mut shapes = Vec::new();
        for seg in segments {
            let sr = seg.root.transpose(-(capo as i32));
            if is_easy_open_shape(sr, seg.quality) {
                easy_dur += (seg.end_sec - seg.start_sec).max(0.1);
            }
            let lbl = seg.quality.format_chord(sr);
            if !shapes.contains(&lbl) && shapes.len() < 5 {
                shapes.push(lbl);
            }
        }
        // Small bias toward lower capo frets so capo 0 wins ties cleanly
        let score = (easy_dur / total_dur.max(0.1)) - (capo as f32) * 0.025;
        if score > best.easy_score {
            best = CapoSuggestion {
                capo_fret: capo,
                easy_score: score.clamp(0.0, 1.0),
                sample_shapes: shapes,
            };
        }
    }
    best
}

/// Krumhansl-Schmuckler major/minor key estimator over weighted chord chromagram.
pub fn estimate_key(chroma_sum: &[f32; 12]) -> (PitchClass, bool, String) {
    const MAJ_PROFILE: [f32; 12] = [
        6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
    ];
    const MIN_PROFILE: [f32; 12] = [
        6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
    ];

    let mut best_root = PitchClass::C;
    let mut best_minor = false;
    let mut best_corr = f32::NEG_INFINITY;

    for root in PitchClass::ALL {
        let mut maj_score = 0.0_f32;
        let mut min_score = 0.0_f32;
        for iv in 0..12 {
            let val = chroma_sum[(root.index() + iv) % 12];
            maj_score += val * MAJ_PROFILE[iv];
            min_score += val * MIN_PROFILE[iv];
        }
        if maj_score > best_corr {
            best_corr = maj_score;
            best_root = root;
            best_minor = false;
        }
        if min_score > best_corr {
            best_corr = min_score;
            best_root = root;
            best_minor = true;
        }
    }

    let label = if best_minor {
        format!("{} Minor", best_root.name_sharp())
    } else {
        format!("{} Major", best_root.name_sharp())
    };
    (best_root, best_minor, label)
}

fn diatonic_major_pcs(key_root: PitchClass) -> [bool; 12] {
    let mut flags = [false; 12];
    for iv in [0, 2, 4, 5, 7, 9, 11] {
        flags[key_root.transpose(iv).index()] = true;
    }
    flags
}

fn median_small(vals: &mut [f32]) -> f32 {
    if vals.is_empty() {
        return 0.0;
    }
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    vals[vals.len() / 2]
}

fn hann_window() -> Vec<f32> {
    (0..FFT_SIZE)
        .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_SIZE as f32 - 1.0)).cos()))
        .collect()
}

/// Computes raw FFT bin magnitudes up to `max_bin` for a single Hann-windowed frame.
fn frame_mags(samples: &[f32], window: &[f32], re: &mut [f32], im: &mut [f32], max_bin: usize) -> Vec<f32> {
    re.fill(0.0);
    im.fill(0.0);
    let copy_len = samples.len().min(FFT_SIZE);
    let mean = if copy_len > 0 {
        samples[..copy_len].iter().sum::<f32>() / copy_len as f32
    } else {
        0.0
    };
    for i in 0..copy_len {
        re[i] = (samples[i] - mean) * window[i];
    }
    fft_in_place(re, im);
    (0..=max_bin).map(|b| re[b].hypot(im[b])).collect()
}

/// Applies Wiener HPSS-lite mask (harmonic median across frames) and extracts
/// parabolic-interpolated peak chromagram + bass pitch class.
fn harmonic_chroma_from_mags(
    mags: &[f32],
    hist: &[Vec<f32>],
    sample_rate: f32,
    a4_hz: f32,
) -> ([f32; 12], Option<PitchClass>) {
    let bin_hz = sample_rate / FFT_SIZE as f32;
    let max_bin = mags.len().saturating_sub(1);
    let min_bin = ((65.0 / bin_hz).floor() as usize).max(1);
    let hi_bin = ((1800.0 / bin_hz).ceil() as usize).min(max_bin.saturating_sub(1));

    // Apply temporal median Wiener harmonic mask to strip drum/percussive transients
    let mut harm = vec![0.0_f32; mags.len()];
    let mut col = Vec::with_capacity(hist.len().max(1));
    for b in min_bin.saturating_sub(1)..=hi_bin.saturating_add(1).min(max_bin) {
        col.clear();
        for h in hist {
            if let Some(&v) = h.get(b) {
                col.push(v);
            }
        }
        let h_med = if col.len() >= 3 {
            median_small(&mut col)
        } else {
            mags[b]
        };
        let p_est = (mags[b] - h_med).max(0.0);
        let h2 = h_med * h_med;
        let mask = h2 / (h2 + p_est * p_est + 1e-6);
        harm[b] = mags[b] * mask;
    }

    let max_bin_mag = harm[min_bin..=hi_bin]
        .iter()
        .copied()
        .fold(0.0_f32, f32::max);
    let peak_floor = (max_bin_mag * 0.045).max(0.05);
    let mut note_mag = [0.0_f32; 47]; // MIDI 38..=84

    for b in min_bin.max(1)..hi_bin {
        let y_curr = harm[b];
        if y_curr > peak_floor && y_curr > harm[b - 1] && y_curr >= harm[b + 1] {
            let y0 = harm[b - 1].max(1e-9).ln();
            let y1 = y_curr.max(1e-9).ln();
            let y2 = harm[b + 1].max(1e-9).ln();
            let denom = y0 - 2.0 * y1 + y2;
            let delta = if denom.abs() > 1e-8 {
                (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            let freq = (b as f32 + delta) * bin_hz;
            let midi_exact = 69.0 + 12.0 * (freq / a4_hz).log2();
            let midi_round = midi_exact.round() as i32;
            if (midi_exact - midi_round as f32).abs() <= 0.42 && (38..=84).contains(&midi_round) {
                let idx = (midi_round - 38) as usize;
                if y_curr > note_mag[idx] {
                    note_mag[idx] = y_curr;
                }
            }
        }
    }

    // Harmonic overtone suppression (3rd & 5th harmonics)
    let mut clean = note_mag;
    for m in 57u8..=84u8 {
        let dst = (m - 38) as usize;
        let src = (m - 19 - 38) as usize;
        clean[dst] = (clean[dst] - 0.58 * note_mag[src]).max(0.0);
    }
    // 5th-harmonic suppression only above core open-chord treble strings
    // so bass roots (e.g. D2) never erase real chord thirds (e.g. F#4 in D major).
    for m in 70u8..=84u8 {
        let dst = (m - 38) as usize;
        let src = (m - 28 - 38) as usize;
        clean[dst] = (clean[dst] - 0.15 * note_mag[src]).max(0.0);
    }

    let max_note = clean.iter().copied().fold(0.0_f32, f32::max);
    let bass_pc = if max_note > 1e-5 {
        (38u8..=58u8)
            .find(|&m| clean[(m - 38) as usize] >= max_note * 0.14)
            .map(PitchClass::from_midi)
    } else {
        None
    };

    let mut chroma = [0.0_f32; 12];
    for m in 38u8..=71u8 {
        let weight = if m <= 67 { 1.0 } else { 0.65 };
        chroma[(m as usize) % 12] += clean[(m - 38) as usize].powf(0.55) * weight;
    }
    let max_v = chroma.iter().copied().fold(0.0_f32, f32::max);
    if max_v > 1e-6 {
        for v in &mut chroma {
            *v /= max_v;
        }
    }
    (chroma, bass_pc)
}

fn score_templates(
    templates: &[Template],
    chroma: &[f32; 12],
    bass_pc: Option<PitchClass>,
    diatonic: Option<&[bool; 12]>,
) -> [f32; 120] {
    let mut scores = [0.0_f32; 120];
    let c_norm = chroma.iter().map(|v| v * v).sum::<f32>().sqrt();
    if c_norm < 1e-4 {
        return scores;
    }
    for (idx, tpl) in templates.iter().enumerate() {
        let dot: f32 = tpl
            .weights
            .iter()
            .zip(chroma.iter())
            .map(|(w, c)| w * c)
            .sum();
        let mut s = dot / (tpl.norm * c_norm);
        for &iv in tpl.quality.intervals() {
            if chroma[tpl.root.transpose(iv as i32).index()] < 0.14 {
                s *= 0.78;
            }
        }
        if bass_pc == Some(tpl.root) {
            s += 0.08;
        }
        // In full-mix songs, favor Major/Minor triads over ambiguous Power5/Sus when the 3rd rings
        if matches!(tpl.quality, ChordQuality::Power5) {
            s -= 0.04;
            let m3 = chroma[tpl.root.transpose(3).index()];
            let maj3 = chroma[tpl.root.transpose(4).index()];
            if m3.max(maj3) >= 0.12 {
                s -= 0.14;
            }
        } else if matches!(tpl.quality, ChordQuality::Major | ChordQuality::Minor) {
            s += 0.05;
        }
        // Subtle diatonic key bonus helps stabilize ambiguous transitions in full mixes
        if let Some(key_pcs) = diatonic {
            let in_key = tpl
                .quality
                .intervals()
                .iter()
                .all(|&iv| key_pcs[tpl.root.transpose(iv as i32).index()]);
            if in_key {
                s += 0.03;
            }
        }
        scores[idx] = s;
    }
    scores
}

fn estimate_bpm_from_flux(flux: &[f32], hop_sec: f32) -> u16 {
    if flux.len() < 12 || hop_sec <= 0.001 {
        return 120;
    }
    let min_lag = (60.0 / (180.0 * hop_sec)).round().max(1.0) as usize;
    let max_lag = ((60.0 / (60.0 * hop_sec)).round() as usize).min(flux.len() / 2);
    if min_lag >= max_lag {
        return 120;
    }
    let mut best_lag = min_lag;
    let mut best_ac = f32::NEG_INFINITY;
    for lag in min_lag..=max_lag {
        let mut sum = 0.0_f32;
        for i in 0..(flux.len() - lag) {
            sum += flux[i] * flux[i + lag];
        }
        if sum > best_ac {
            best_ac = sum;
            best_lag = lag;
        }
    }
    let bpm = (60.0 / (best_lag as f32 * hop_sec)).round().clamp(60.0, 180.0);
    bpm as u16
}

/// Performs full-song offline HPSS-lite + Viterbi HMM chord analysis on mono PCM audio.
pub fn analyze_song_pcm(
    title: &str,
    mono_pcm: &[f32],
    sample_rate: f32,
    a4_hz: f32,
    tuning: &Tuning,
    capo: u8,
) -> SongAnalysis {
    let sr = sample_rate.max(8_000.0);
    let duration_sec = (mono_pcm.len() as f32 / sr).max(0.0);
    let hop_sec = 0.25_f32;
    let hop_samples = (sr * hop_sec).round().max(256.0) as usize;
    let bin_hz = sr / FFT_SIZE as f32;
    let max_bin = ((1900.0 / bin_hz).ceil() as usize).min(FFT_SIZE / 2 - 1);

    let window = hann_window();
    let mut re = vec![0.0_f32; FFT_SIZE];
    let mut im = vec![0.0_f32; FFT_SIZE];

    let mut all_mags: Vec<Vec<f32>> = Vec::new();
    let mut flux: Vec<f32> = Vec::new();
    let mut prev_mag: Option<Vec<f32>> = None;
    let mut rms_flags: Vec<bool> = Vec::new();

    if mono_pcm.len() >= FFT_SIZE {
        let mut pos = 0usize;
        while pos + FFT_SIZE <= mono_pcm.len() {
            let slice = &mono_pcm[pos..pos + FFT_SIZE];
            let rms = (slice.iter().map(|v| v * v).sum::<f32>() / FFT_SIZE as f32).sqrt();
            rms_flags.push(rms > 0.008);
            let mags = frame_mags(slice, &window, &mut re, &mut im, max_bin);
            if let Some(ref pm) = prev_mag {
                let f: f32 = mags
                    .iter()
                    .zip(pm.iter())
                    .map(|(a, b)| (a - b).max(0.0))
                    .sum();
                flux.push(f);
            }
            prev_mag = Some(mags.clone());
            all_mags.push(mags);
            pos += hop_samples;
        }
    }

    let bpm = estimate_bpm_from_flux(&flux, hop_sec);
    let templates = build_templates();

    // Pass 1: HPSS-lite chromagram extraction per frame
    let mut frame_chromas: Vec<[f32; 12]> = Vec::with_capacity(all_mags.len());
    let mut frame_basses: Vec<Option<PitchClass>> = Vec::with_capacity(all_mags.len());
    let mut chroma_sum = [0.0_f32; 12];
    let half_w = HPSS_WINDOW / 2;

    for i in 0..all_mags.len() {
        let lo = i.saturating_sub(half_w);
        let hi = (i + half_w + 1).min(all_mags.len());
        let (ch, bass) = harmonic_chroma_from_mags(&all_mags[i], &all_mags[lo..hi], sr, a4_hz);
        if rms_flags[i] {
            for pc in 0..12 {
                chroma_sum[pc] += ch[pc];
            }
        }
        frame_chromas.push(ch);
        frame_basses.push(bass);
    }

    let (key_root, key_is_minor, key_label) = estimate_key(&chroma_sum);
    let diatonic = diatonic_major_pcs(if key_is_minor {
        key_root.transpose(3)
    } else {
        key_root
    });

    // Pass 2: Viterbi decoding across 120 chord templates with stay bonus
    let n_frames = frame_chromas.len();
    let mut decoded: Vec<(usize, f32)> = Vec::with_capacity(n_frames);
    if n_frames > 0 {
        const STAY_BONUS: f32 = 0.28;
        let mut backptrs: Vec<[u8; 120]> = Vec::with_capacity(n_frames);
        let mut conf_scores: Vec<[f32; 120]> = Vec::with_capacity(n_frames);
        let emit0 = score_templates(&templates, &frame_chromas[0], frame_basses[0], Some(&diatonic));
        let mut dp_prev = emit0;
        conf_scores.push(emit0);
        backptrs.push([0u8; 120]);

        for t in 1..n_frames {
            let emit = score_templates(&templates, &frame_chromas[t], frame_basses[t], Some(&diatonic));
            conf_scores.push(emit);
            let mut dp_curr = [0.0_f32; 120];
            let mut bp = [0u8; 120];
            let mut best_prev_idx = 0usize;
            let mut best_prev_val = f32::NEG_INFINITY;
            for (s, &v) in dp_prev.iter().enumerate() {
                if v > best_prev_val {
                    best_prev_val = v;
                    best_prev_idx = s;
                }
            }
            for s in 0..120 {
                let stay = dp_prev[s] + STAY_BONUS;
                let (prev_score, prev_idx) = if stay >= best_prev_val {
                    (stay, s)
                } else {
                    (best_prev_val, best_prev_idx)
                };
                dp_curr[s] = prev_score + emit[s];
                bp[s] = prev_idx as u8;
            }
            dp_prev = dp_curr;
            backptrs.push(bp);
        }

        let mut best_last = 0usize;
        let mut best_last_val = f32::NEG_INFINITY;
        for (s, &v) in dp_prev.iter().enumerate() {
            if v > best_last_val {
                best_last_val = v;
                best_last = s;
            }
        }
        let mut path = vec![0usize; n_frames];
        path[n_frames - 1] = best_last;
        for t in (1..n_frames).rev() {
            path[t - 1] = backptrs[t][path[t]] as usize;
        }
        for (t, &s) in path.iter().enumerate() {
            decoded.push((s, conf_scores[t][s].clamp(0.0, 1.0)));
        }
    }

    // Merge consecutive identical chords & absorb micro-segments < 0.35s
    let mut raw_segs: Vec<(usize, f32, f32, f32)> = Vec::new();
    for (t, &(state_idx, conf)) in decoded.iter().enumerate() {
        if !rms_flags[t] {
            continue;
        }
        let start = t as f32 * hop_sec;
        let end = (start + hop_sec).min(duration_sec);
        if let Some(last) = raw_segs.last_mut() {
            if last.0 == state_idx {
                let old_dur = (last.2 - last.1).max(0.01);
                last.3 = (last.3 * old_dur + conf * hop_sec) / (old_dur + hop_sec);
                last.2 = end;
                continue;
            }
        }
        raw_segs.push((state_idx, start, end, conf));
    }

    // Absorb blips shorter than 0.45s into their preceding neighbor
    let mut merged: Vec<(usize, f32, f32, f32)> = Vec::new();
    for seg in raw_segs {
        let dur = seg.2 - seg.1;
        if dur < 0.45 {
            if let Some(prev) = merged.last_mut() {
                prev.2 = seg.2;
                continue;
            }
        }
        if let Some(prev) = merged.last_mut() {
            if prev.0 == seg.0 {
                prev.2 = seg.2;
                continue;
            }
        }
        merged.push(seg);
    }

    // Ensure final segment covers up to duration_sec and first starts cleanly at 0.0
    if let Some(first) = merged.first_mut() {
        first.1 = 0.0;
    }
    if let Some(last) = merged.last_mut() {
        last.2 = duration_sec;
    }

    let mut segments: Vec<ChordSegment> = Vec::with_capacity(merged.len());
    let mut prev_frets = None;
    for (state_idx, start_sec, end_sec, confidence) in merged {
        let tpl = &templates[state_idx];
        let (voicing_frets, capo_shape_label) =
            choose_voice_led_voicing(tpl.root, tpl.quality, tuning, capo, prev_frets);
        prev_frets = Some(voicing_frets);
        segments.push(ChordSegment {
            start_sec,
            end_sec,
            root: tpl.root,
            quality: tpl.quality,
            label: tpl.quality.format_chord(tpl.root),
            confidence,
            section: None,
            capo_shape_label: Some(capo_shape_label),
            voicing_frets,
        });
    }

    let suggested_capo = suggest_capo(&segments);
    SongAnalysis {
        title: title.to_string(),
        duration_sec,
        bpm,
        key_root,
        key_is_minor,
        key_label,
        suggested_capo,
        segments,
        strumming_pattern: None,
        guitar_tips: None,
        source_tag: "LOCAL HPSS + VITERBI".into(),
    }
}

/// Real-time streaming song chord detector for Browser Tab Audio (`getDisplayMedia`) or Mic.
pub struct LiveSongAnalyzer {
    window: Vec<f32>,
    re: Vec<f32>,
    im: Vec<f32>,
    templates: Vec<Template>,
    mag_hist: VecDeque<Vec<f32>>,
    score_hist: VecDeque<[f32; 120]>,
    last_state: Option<usize>,
    chroma_ema: [f32; 12],
    prev_frets: Option<[Option<u8>; NUM_STRINGS]>,
    pub current_chord: Option<ChordSegment>,
    pub recent_segments: Vec<ChordSegment>,
    pub elapsed_sec: f32,
    pub pcm_ring_16k: VecDeque<f32>,
    pub bpm_flux_hist: VecDeque<f32>,
    prev_frame_mag: Option<Vec<f32>>,
    frame_timer: f32,
}

impl Default for LiveSongAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl LiveSongAnalyzer {
    pub fn new() -> Self {
        Self {
            window: hann_window(),
            re: vec![0.0; FFT_SIZE],
            im: vec![0.0; FFT_SIZE],
            templates: build_templates(),
            mag_hist: VecDeque::with_capacity(HPSS_WINDOW),
            score_hist: VecDeque::with_capacity(6),
            last_state: None,
            chroma_ema: [0.0; 12],
            prev_frets: None,
            current_chord: None,
            recent_segments: Vec::new(),
            elapsed_sec: 0.0,
            pcm_ring_16k: VecDeque::with_capacity(LIVE_RING_MAX_SAMPLES),
            bpm_flux_hist: VecDeque::with_capacity(80),
            prev_frame_mag: None,
            frame_timer: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.mag_hist.clear();
        self.score_hist.clear();
        self.last_state = None;
        self.chroma_ema = [0.0; 12];
        self.prev_frets = None;
        self.current_chord = None;
        self.recent_segments.clear();
        self.elapsed_sec = 0.0;
        self.pcm_ring_16k.clear();
        self.bpm_flux_hist.clear();
        self.prev_frame_mag = None;
        self.frame_timer = 0.0;
    }

    /// Processes a live 4096-sample time-domain frame from Tab Audio or Mic.
    /// Returns `true` when the active chord changed.
    pub fn process_live(
        &mut self,
        samples: &[f32],
        sample_rate: f32,
        dt_sec: f32,
        a4_hz: f32,
        tuning: &Tuning,
        capo: u8,
    ) -> bool {
        let dt = dt_sec.clamp(0.004, 0.1);
        self.elapsed_sec += dt;

        // Append newly arrived downsampled samples into 12s 16kHz rolling ring buffer
        let step_in = (dt * sample_rate).round().max(1.0) as usize;
        let tail_start = samples.len().saturating_sub(step_in.min(samples.len()));
        let ratio = (sample_rate / SONG_AI_SAMPLE_RATE as f32).max(1.0);
        let mut cursor = tail_start as f32;
        while (cursor as usize) < samples.len() {
            if self.pcm_ring_16k.len() >= LIVE_RING_MAX_SAMPLES {
                self.pcm_ring_16k.pop_front();
            }
            self.pcm_ring_16k.push_back(samples[cursor as usize]);
            cursor += ratio;
        }

        // Throttle spectral analysis to ~8 Hz for crisp, non-jittery live chord tracking
        self.frame_timer += dt;
        if self.frame_timer < 0.12 || samples.len() < FFT_SIZE / 2 {
            return false;
        }
        self.frame_timer = 0.0;

        let rms = (samples.iter().map(|v| v * v).sum::<f32>() / samples.len().max(1) as f32).sqrt();
        if rms < 0.006 {
            return false;
        }

        let sr = sample_rate.max(8_000.0);
        let bin_hz = sr / FFT_SIZE as f32;
        let max_bin = ((1900.0 / bin_hz).ceil() as usize).min(FFT_SIZE / 2 - 1);
        let mags = frame_mags(samples, &self.window, &mut self.re, &mut self.im, max_bin);

        if let Some(ref pm) = self.prev_frame_mag {
            let f: f32 = mags.iter().zip(pm.iter()).map(|(a, b)| (a - b).max(0.0)).sum();
            if self.bpm_flux_hist.len() >= 80 {
                self.bpm_flux_hist.pop_front();
            }
            self.bpm_flux_hist.push_back(f);
        }
        self.prev_frame_mag = Some(mags.clone());

        if self.mag_hist.len() >= HPSS_WINDOW {
            self.mag_hist.pop_front();
        }
        self.mag_hist.push_back(mags.clone());
        let hist_vec: Vec<Vec<f32>> = self.mag_hist.iter().cloned().collect();
        let (chroma, bass_pc) = harmonic_chroma_from_mags(&mags, &hist_vec, sr, a4_hz);
        for i in 0..12 {
            self.chroma_ema[i] = self.chroma_ema[i] * 0.92 + chroma[i] * 0.08;
        }

        let mut scores = score_templates(&self.templates, &chroma, bass_pc, None);
        if let Some(prev_s) = self.last_state {
            scores[prev_s] += 0.14;
        }
        if self.score_hist.len() >= 5 {
            self.score_hist.pop_front();
        }
        self.score_hist.push_back(scores);

        let mut avg = [0.0_f32; 120];
        let count = self.score_hist.len() as f32;
        for row in &self.score_hist {
            for (i, &v) in row.iter().enumerate() {
                avg[i] += v;
            }
        }
        let mut best_idx = 0usize;
        let mut best_score = -1.0_f32;
        for (i, &v) in avg.iter().enumerate() {
            let s = v / count;
            if s > best_score {
                best_score = s;
                best_idx = i;
            }
        }
        if best_score < 0.62 {
            return false;
        }

        let tpl = &self.templates[best_idx];
        let changed = self.last_state != Some(best_idx);
        if changed {
            self.last_state = Some(best_idx);
            let (frets, shape_lbl) =
                choose_voice_led_voicing(tpl.root, tpl.quality, tuning, capo, self.prev_frets);
            self.prev_frets = Some(frets);
            let seg = ChordSegment {
                start_sec: self.elapsed_sec,
                end_sec: self.elapsed_sec + 1.0,
                root: tpl.root,
                quality: tpl.quality,
                label: tpl.quality.format_chord(tpl.root),
                confidence: best_score.clamp(0.0, 1.0),
                section: None,
                capo_shape_label: Some(shape_lbl),
                voicing_frets: frets,
            };
            if let Some(last) = self.recent_segments.last_mut() {
                last.end_sec = self.elapsed_sec;
            }
            self.current_chord = Some(seg.clone());
            self.recent_segments.push(seg);
            if self.recent_segments.len() > 24 {
                self.recent_segments.remove(0);
            }
        } else if let Some(ref mut cur) = self.current_chord {
            cur.end_sec = self.elapsed_sec;
            cur.confidence = best_score.clamp(0.0, 1.0);
            if let Some(last) = self.recent_segments.last_mut() {
                last.end_sec = self.elapsed_sec;
                last.confidence = cur.confidence;
            }
        }
        changed
    }

    pub fn snapshot_analysis(&self, title: &str) -> SongAnalysis {
        let (key_root, key_is_minor, key_label) = estimate_key(&self.chroma_ema);
        let flux_vec: Vec<f32> = self.bpm_flux_hist.iter().copied().collect();
        let bpm = estimate_bpm_from_flux(&flux_vec, 0.12);
        let suggested_capo = suggest_capo(&self.recent_segments);
        SongAnalysis {
            title: title.to_string(),
            duration_sec: self.elapsed_sec.max(1.0),
            bpm,
            key_root,
            key_is_minor,
            key_label,
            suggested_capo,
            segments: self.recent_segments.clone(),
            strumming_pattern: None,
            guitar_tips: None,
            source_tag: "LIVE HPSS STREAM".into(),
        }
    }

    pub fn recent_pcm_16k(&self) -> Vec<f32> {
        self.pcm_ring_16k.iter().copied().collect()
    }
}

/// Generates a 12.8-second full-band backing track at 120 BPM (Em → G → D → C)
/// with Karplus-Strong guitar, bassline, kick drum, and hi-hat/snare bursts.
pub fn generate_demo_song_pcm(sample_rate: f32, a4_hz: f32) -> Vec<f32> {
    let sr = sample_rate;
    let bar_sec = 2.0_f32; // 120 BPM, 4/4 = 2.0s per bar
    let chords: &[(PitchClass, ChordQuality, u8)] = &[
        (PitchClass::E, ChordQuality::Minor, 40), // E2
        (PitchClass::G, ChordQuality::Major, 43), // G2
        (PitchClass::D, ChordQuality::Major, 38), // D2
        (PitchClass::C, ChordQuality::Major, 48), // C3
    ];
    let total_sec = 12.8_f32; // 6.4 bars -> ~3.2s per chord
    let chord_dur = total_sec / chords.len() as f32;
    let total_len = (total_sec * sr) as usize;
    let mut mix = vec![0.0_f32; total_len];
    let tuning = TuningId::StandardE.tuning();

    // Guitar strums (twice per chord block) + bass notes
    for (ci, &(root, qual, bass_midi)) in chords.iter().enumerate() {
        let block_start = ci as f32 * chord_dur;
        let voicing = &chord_voicings(root, qual, TuningId::StandardE)[0];
        for half in 0..2 {
            let t0 = block_start + half as f32 * (chord_dur * 0.5);
            let strum = Synth::strum_chord(voicing.frets, &tuning, a4_hz, chord_dur * 0.52, sr, 18.0);
            let start_idx = (t0 * sr) as usize;
            for (i, &s) in strum.iter().enumerate() {
                if start_idx + i < total_len {
                    mix[start_idx + i] += s * 0.68;
                }
            }
        }
        // Warm bassline anchoring the chord root
        let bass_hz = midi_to_freq(bass_midi as f32, a4_hz);
        let b_start = (block_start * sr) as usize;
        let b_len = (chord_dur * sr) as usize;
        for i in 0..b_len {
            if b_start + i >= total_len {
                break;
            }
            let t = i as f32 / sr;
            let beat_env = (-(t % 0.5) * 4.5).exp();
            let v = (2.0 * PI * bass_hz * t).sin() * 0.24 * beat_env;
            mix[b_start + i] += v;
        }
    }

    // Rhythmic drums (kick on beats 1 & 3, snare/hat on 2 & 4) — tests HPSS drum suppression!
    let mut rng: u32 = 0xCAFE_BABE;
    let beat_len = (bar_sec * 0.25 * sr) as usize; // 0.5s beat
    let mut beat = 0usize;
    while beat * beat_len < total_len {
        let start = beat * beat_len;
        if beat.is_multiple_of(2) {
            // Kick drum pitch drop (115Hz -> 44Hz)
            let k_len = (0.14 * sr) as usize;
            for i in 0..k_len {
                if start + i >= total_len {
                    break;
                }
                let t = i as f32 / sr;
                let f = 44.0 + 71.0 * (-t * 28.0).exp();
                let env = (-t * 22.0).exp();
                mix[start + i] += (2.0 * PI * f * t).sin() * env * 0.30;
            }
        } else {
            // Snare/hat noise burst
            let s_len = (0.09 * sr) as usize;
            for i in 0..s_len {
                if start + i >= total_len {
                    break;
                }
                let t = i as f32 / sr;
                rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                let n = ((rng >> 8) as f32 / 8_388_608.0) - 1.0;
                let env = (-t * 48.0).exp();
                mix[start + i] += n * env * 0.14;
            }
        }
        beat += 1;
    }

    for s in &mut mix {
        *s = (*s * 0.92).tanh();
    }
    mix
}

/// Generates a 12.8-second stereo full-band backing track at 120 BPM (Em → G → D → C)
/// with stereo-panned Karplus-Strong guitar (for crisp Mid/Side + HPSS isolation),
/// dead-center bassline, and dead-center kick/snare bursts.
pub fn generate_demo_song_stereo(sample_rate: f32, a4_hz: f32) -> (Vec<f32>, Vec<f32>) {
    let sr = sample_rate;
    let bar_sec = 2.0_f32;
    let chords: &[(PitchClass, ChordQuality, u8)] = &[
        (PitchClass::E, ChordQuality::Minor, 40), // E2
        (PitchClass::G, ChordQuality::Major, 43), // G2
        (PitchClass::D, ChordQuality::Major, 38), // D2
        (PitchClass::C, ChordQuality::Major, 48), // C3
    ];
    let total_sec = 12.8_f32;
    let chord_dur = total_sec / chords.len() as f32;
    let total_len = (total_sec * sr) as usize;
    let delay_samples = (0.006 * sr).round() as usize; // 6 ms stereo width delay on R
    let mut left = vec![0.0_f32; total_len];
    let mut right = vec![0.0_f32; total_len];
    let tuning = TuningId::StandardE.tuning();

    for (ci, &(root, qual, bass_midi)) in chords.iter().enumerate() {
        let block_start = ci as f32 * chord_dur;
        let voicing = &chord_voicings(root, qual, TuningId::StandardE)[0];
        for half in 0..2 {
            let t0 = block_start + half as f32 * (chord_dur * 0.5);
            let strum = Synth::strum_chord(voicing.frets, &tuning, a4_hz, chord_dur * 0.52, sr, 18.0);
            let start_idx = (t0 * sr) as usize;
            for (i, &s) in strum.iter().enumerate() {
                if start_idx + i < total_len {
                    left[start_idx + i] += s * 0.88;
                }
                let r_idx = start_idx + i + delay_samples;
                if r_idx < total_len {
                    right[r_idx] += s * 0.34;
                }
            }
        }
        // Center-panned bassline
        let bass_hz = midi_to_freq(bass_midi as f32, a4_hz);
        let b_start = (block_start * sr) as usize;
        let b_len = (chord_dur * sr) as usize;
        for i in 0..b_len {
            if b_start + i >= total_len {
                break;
            }
            let t = i as f32 / sr;
            let beat_env = (-(t % 0.5) * 4.5).exp();
            let v = (2.0 * PI * bass_hz * t).sin() * 0.24 * beat_env;
            left[b_start + i] += v;
            right[b_start + i] += v;
        }
    }

    // Center-panned drums (kick on beats 1 & 3, snare/hat on 2 & 4)
    let mut rng: u32 = 0xCAFE_BABE;
    let beat_len = (bar_sec * 0.25 * sr) as usize;
    let mut beat = 0usize;
    while beat * beat_len < total_len {
        let start = beat * beat_len;
        if beat.is_multiple_of(2) {
            let k_len = (0.14 * sr) as usize;
            for i in 0..k_len {
                if start + i >= total_len {
                    break;
                }
                let t = i as f32 / sr;
                let f = 44.0 + 71.0 * (-t * 28.0).exp();
                let env = (-t * 22.0).exp();
                let v = (2.0 * PI * f * t).sin() * env * 0.30;
                left[start + i] += v;
                right[start + i] += v;
            }
        } else {
            let s_len = (0.09 * sr) as usize;
            for i in 0..s_len {
                if start + i >= total_len {
                    break;
                }
                let t = i as f32 / sr;
                rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                let n = ((rng >> 8) as f32 / 8_388_608.0) - 1.0;
                let env = (-t * 48.0).exp();
                let v = n * env * 0.14;
                left[start + i] += v;
                right[start + i] += v;
            }
        }
        beat += 1;
    }

    for s in &mut left {
        *s = (*s * 0.92).tanh();
    }
    for s in &mut right {
        *s = (*s * 0.92).tanh();
    }
    (left, right)
}

/// Encodes mono f32 PCM into raw 16-bit PCM WAV bytes resampled to `16_000 Hz`.
pub fn encode_wav_16k_bytes(samples: &[f32], src_sr: f32, max_sec: f32) -> Vec<u8> {
    let target_sr = SONG_AI_SAMPLE_RATE as u32;
    let src_rate = src_sr.max(8_000.0);
    let max_src = (max_sec.max(0.5) * src_rate) as usize;
    let capped = &samples[..samples.len().min(max_src)];
    let out_len = ((capped.len() as f64) * (target_sr as f64 / src_rate as f64)).round() as usize;
    let data_bytes = (out_len * 2) as u32;

    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // Mono
    buf.extend_from_slice(&target_sr.to_le_bytes());
    buf.extend_from_slice(&(target_sr * 2).to_le_bytes()); // Byte rate
    buf.extend_from_slice(&2u16.to_le_bytes()); // Block align
    buf.extend_from_slice(&16u16.to_le_bytes()); // Bits per sample
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    let ratio = src_rate as f64 / target_sr as f64;
    for i in 0..out_len {
        let pos = i as f64 * ratio;
        let idx = pos.floor() as usize;
        let frac = (pos - idx as f64) as f32;
        let s0 = capped.get(idx).copied().unwrap_or(0.0);
        let s1 = capped.get(idx + 1).copied().unwrap_or(s0);
        let v = (s0 * (1.0 - frac) + s1 * frac).clamp(-1.0, 1.0);
        let pcm16 = (v * 32767.0).round() as i16;
        buf.extend_from_slice(&pcm16.to_le_bytes());
    }
    buf
}

/// Encodes mono f32 PCM into a Base64-encoded 16kHz 16-bit mono WAV string.
pub fn encode_wav_16k_base64(samples: &[f32], src_sr: f32, max_sec: f32) -> String {
    let bytes = encode_wav_16k_bytes(samples, src_sr, max_sec);
    base64_encode(&bytes)
}

pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn slugify(s: &str) -> String {
    let out: String = s
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    out.trim_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_backing_track_hpss_detects_em_g_d_c() {
        let sr = 48_000.0;
        let tuning = TuningId::StandardE.tuning();
        let pcm = generate_demo_song_pcm(sr, 440.0);
        let analysis = analyze_song_pcm("Demo Backing Track", &pcm, sr, 440.0, &tuning, 0);

        let labels: Vec<&str> = analysis.segments.iter().map(|s| s.label.as_str()).collect();
        assert!(
            analysis.segments.len() >= 4,
            "Expected >=4 chord segments, got {:?}",
            labels
        );
        // Verify all 4 progression roots/chords appear cleanly in order
        let expected = ["Em", "G", "D", "C"];
        let mut cursor = 0usize;
        for &exp in &expected {
            let found = labels[cursor..].iter().position(|&l| l == exp);
            assert!(
                found.is_some(),
                "Expected chord '{}' after index {} in detected sequence {:?}",
                exp,
                cursor,
                labels
            );
            cursor += found.unwrap() + 1;
        }
        assert!((60..=180).contains(&analysis.bpm));
        assert!(!analysis.key_label.is_empty());
        let tab = analysis.to_tab_exercise(TuningId::StandardE);
        assert_eq!(tab.steps.len(), analysis.segments.len());
    }

    #[test]
    fn wav_header_and_base64_valid() {
        let pcm = vec![0.0_f32; 4800];
        let wav = encode_wav_16k_bytes(&pcm, 48_000.0, 5.0);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        let sr = u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]);
        assert_eq!(sr, 16_000);
        let b64 = encode_wav_16k_base64(&pcm, 48_000.0, 5.0);
        assert!(b64.starts_with("UklGR")); // "RIFF" in base64
    }
}

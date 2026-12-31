use serde::{Deserialize, Serialize};

use crate::chords::{chord_voicings, ChordQuality};
use crate::dsp::AudioTelemetry;
use crate::scales::{CagedShape, ScaleKind};
use crate::tabs::TabExercise;
use crate::theory::{midi_octave, midi_to_note_label, Interval, PitchClass, Tuning, INTERVALS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TolerancePreset {
    Easy,
    #[default]
    Normal,
    Pro,
}

impl TolerancePreset {
    pub const ALL: [TolerancePreset; 3] = [
        TolerancePreset::Easy,
        TolerancePreset::Normal,
        TolerancePreset::Pro,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TolerancePreset::Easy => "EASY",
            TolerancePreset::Normal => "NORMAL",
            TolerancePreset::Pro => "PRO",
        }
    }

    pub fn cents_window(self) -> f32 {
        match self {
            TolerancePreset::Easy => 50.0,
            TolerancePreset::Normal => 35.0,
            TolerancePreset::Pro => 15.0,
        }
    }

    pub fn hold_ms(self) -> f32 {
        match self {
            TolerancePreset::Easy => 60.0,
            TolerancePreset::Normal => 90.0,
            TolerancePreset::Pro => 120.0,
        }
    }

    pub fn exact_octave(self) -> bool {
        matches!(self, TolerancePreset::Pro)
    }

    pub fn desc(self) -> &'static str {
        match self {
            TolerancePreset::Easy => "±50¢ · 60ms · Any Octave",
            TolerancePreset::Normal => "±35¢ · 90ms · Smart Chord",
            TolerancePreset::Pro => "±15¢ · 120ms · Exact Octave",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FeedbackKind {
    #[default]
    Idle,
    Locked,
    Sharp,
    Flat,
    WrongNote,
    Perfect,
    Good,
    Miss,
    Skipped,
}

impl FeedbackKind {
    pub fn label(self) -> &'static str {
        match self {
            FeedbackKind::Idle => "LISTENING",
            FeedbackKind::Locked => "LOCKED",
            FeedbackKind::Sharp => "TOO SHARP",
            FeedbackKind::Flat => "TOO FLAT",
            FeedbackKind::WrongNote => "TRY AGAIN",
            FeedbackKind::Perfect => "PERFECT",
            FeedbackKind::Good => "GOOD",
            FeedbackKind::Miss => "MISS",
            FeedbackKind::Skipped => "SKIPPED",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PracticeDrillKind {
    #[default]
    ChordFluency,
    ScaleRunner,
    NoteBlitz,
    CagedNavigator,
}

impl PracticeDrillKind {
    pub const ALL: [PracticeDrillKind; 4] = [
        PracticeDrillKind::ChordFluency,
        PracticeDrillKind::ScaleRunner,
        PracticeDrillKind::NoteBlitz,
        PracticeDrillKind::CagedNavigator,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PracticeDrillKind::ChordFluency => "Chord Fluency",
            PracticeDrillKind::ScaleRunner => "Scale Runner",
            PracticeDrillKind::NoteBlitz => "Note Blitz",
            PracticeDrillKind::CagedNavigator => "CAGED Navigator",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PracticeTarget {
    Chord {
        root: PitchClass,
        quality: ChordQuality,
        label: String,
    },
    Note {
        pitch_class: PitchClass,
        midi: u8,
        string_hint: usize,
        fret_hint: u8,
        label: String,
    },
}

#[derive(Debug, Clone)]
pub struct PracticeTrainer {
    pub drill: PracticeDrillKind,
    pub tolerance: TolerancePreset,
    pub active: bool,
    pub target: PracticeTarget,
    pub caged_hint: CagedShape,
    pub scale_root: PitchClass,
    pub scale_kind: ScaleKind,
    pub scale_cursor: usize,
    pub hold_ms: f32,
    pub target_elapsed_ms: f32,
    pub streak: u32,
    pub best_streak: u32,
    pub hits: u32,
    pub attempts: u32,
    pub total_latency_ms: f32,
    pub feedback: FeedbackKind,
    pub feedback_timer: f32,
    pub rng_state: u32,
}

impl Default for PracticeTrainer {
    fn default() -> Self {
        Self::new(0xC0FFEE42)
    }
}

impl PracticeTrainer {
    pub fn new(seed: u32) -> Self {
        let mut t = Self {
            drill: PracticeDrillKind::ChordFluency,
            tolerance: TolerancePreset::Normal,
            active: true,
            target: PracticeTarget::Chord {
                root: PitchClass::E,
                quality: ChordQuality::Minor,
                label: "Em".into(),
            },
            caged_hint: CagedShape::E,
            scale_root: PitchClass::A,
            scale_kind: ScaleKind::MinorPentatonic,
            scale_cursor: 0,
            hold_ms: 0.0,
            target_elapsed_ms: 0.0,
            streak: 0,
            best_streak: 0,
            hits: 0,
            attempts: 0,
            total_latency_ms: 0.0,
            feedback: FeedbackKind::Idle,
            feedback_timer: 0.0,
            rng_state: seed.max(1),
        };
        t.next_target(&crate::theory::TuningId::StandardE.tuning(), false);
        t
    }

    pub fn set_drill(&mut self, drill: PracticeDrillKind, tuning: &Tuning) {
        self.drill = drill;
        self.scale_cursor = 0;
        self.hold_ms = 0.0;
        self.target_elapsed_ms = 0.0;
        self.feedback = FeedbackKind::Idle;
        self.next_target(tuning, false);
    }

    pub fn hold_progress(&self) -> f32 {
        (self.hold_ms / self.tolerance.hold_ms()).clamp(0.0, 1.0)
    }

    pub fn accuracy_pct(&self) -> f32 {
        if self.attempts == 0 {
            0.0
        } else {
            (self.hits as f32 / self.attempts as f32) * 100.0
        }
    }

    pub fn avg_latency_ms(&self) -> f32 {
        if self.hits == 0 {
            0.0
        } else {
            self.total_latency_ms / self.hits as f32
        }
    }

    pub fn skip(&mut self, tuning: &Tuning) {
        self.streak = 0;
        self.attempts += 1;
        self.feedback = FeedbackKind::Skipped;
        self.feedback_timer = 0.8;
        self.next_target(tuning, false);
    }

    pub fn next_target(&mut self, tuning: &Tuning, advance_scale: bool) {
        self.hold_ms = 0.0;
        self.target_elapsed_ms = 0.0;
        match self.drill {
            PracticeDrillKind::ChordFluency => {
                let pool = [
                    (PitchClass::E, ChordQuality::Minor),
                    (PitchClass::G, ChordQuality::Major),
                    (PitchClass::D, ChordQuality::Major),
                    (PitchClass::C, ChordQuality::Major),
                    (PitchClass::A, ChordQuality::Minor),
                    (PitchClass::A, ChordQuality::Major),
                    (PitchClass::E, ChordQuality::Major),
                    (PitchClass::D, ChordQuality::Minor),
                    (PitchClass::A, ChordQuality::Dom7),
                    (PitchClass::E, ChordQuality::Dom7),
                    (PitchClass::D, ChordQuality::Min7),
                    (PitchClass::C, ChordQuality::Maj7),
                ];
                let idx = (self.next_rand() as usize) % pool.len();
                let (root, quality) = pool[idx];
                self.target = PracticeTarget::Chord {
                    root,
                    quality,
                    label: quality.format_chord(root),
                };
            }
            PracticeDrillKind::ScaleRunner => {
                let intervals = self.scale_kind.intervals();
                if advance_scale {
                    self.scale_cursor = (self.scale_cursor + 1) % intervals.len();
                }
                let iv = intervals[self.scale_cursor % intervals.len()];
                let pc = self.scale_root.transpose(iv as i32);
                let midi = 57 + iv; // A3 area playable across center neck
                let (s, f) = tuning.preferred_position_for_midi(midi, 15).unwrap_or((3, 2));
                self.target = PracticeTarget::Note {
                    pitch_class: pc,
                    midi,
                    string_hint: s,
                    fret_hint: f,
                    label: midi_to_note_label(midi),
                };
            }
            PracticeDrillKind::NoteBlitz => {
                let s = (self.next_rand() as usize) % 6;
                let f = (self.next_rand() % 13) as u8;
                let midi = tuning.midi_at(s, f);
                let pc = PitchClass::from_midi(midi);
                self.target = PracticeTarget::Note {
                    pitch_class: pc,
                    midi,
                    string_hint: s,
                    fret_hint: f,
                    label: format!("{} (Str {} · Fr {})", pc.name_sharp(), Tuning::string_number(s), f),
                };
            }
            PracticeDrillKind::CagedNavigator => {
                let shapes = [CagedShape::C, CagedShape::A, CagedShape::G, CagedShape::E, CagedShape::D];
                let roots = [PitchClass::C, PitchClass::D, PitchClass::E, PitchClass::G, PitchClass::A];
                let sh = shapes[(self.next_rand() as usize) % shapes.len()];
                let rt = roots[(self.next_rand() as usize) % roots.len()];
                self.caged_hint = sh;
                self.target = PracticeTarget::Chord {
                    root: rt,
                    quality: ChordQuality::Major,
                    label: format!("{} Major ({}-Shape)", rt.name_sharp(), sh.label()),
                };
            }
        }
    }

    /// Evaluates one frame of telemetry. Returns `true` when the target is cleanly locked & scored.
    pub fn update(&mut self, telemetry: &AudioTelemetry, dt_sec: f32, tuning: &Tuning) -> bool {
        let dt_ms = dt_sec.clamp(0.001, 0.1) * 1000.0;
        if self.feedback_timer > 0.0 {
            self.feedback_timer -= dt_sec;
            if self.feedback_timer <= 0.0 {
                self.feedback = FeedbackKind::Idle;
            }
        }
        if !self.active {
            return false;
        }
        self.target_elapsed_ms += dt_ms;

        if !telemetry.gate_open {
            self.hold_ms = (self.hold_ms - dt_ms * 1.4).max(0.0);
            return false;
        }

        let matched = self.check_match(telemetry);
        match matched {
            MatchState::Hit => {
                self.hold_ms += dt_ms;
                if self.hold_ms >= self.tolerance.hold_ms() {
                    self.hits += 1;
                    self.attempts += 1;
                    self.streak += 1;
                    if self.streak > self.best_streak {
                        self.best_streak = self.streak;
                    }
                    self.total_latency_ms += self.target_elapsed_ms;
                    self.feedback = FeedbackKind::Locked;
                    self.feedback_timer = 0.75;
                    self.next_target(tuning, true);
                    return true;
                }
            }
            MatchState::Sharp => {
                self.hold_ms = (self.hold_ms - dt_ms * 0.6).max(0.0);
                self.feedback = FeedbackKind::Sharp;
                self.feedback_timer = 0.3;
            }
            MatchState::Flat => {
                self.hold_ms = (self.hold_ms - dt_ms * 0.6).max(0.0);
                self.feedback = FeedbackKind::Flat;
                self.feedback_timer = 0.3;
            }
            MatchState::Miss => {
                self.hold_ms = (self.hold_ms - dt_ms * 0.8).max(0.0);
            }
        }
        false
    }

    fn check_match(&self, telemetry: &AudioTelemetry) -> MatchState {
        match &self.target {
            PracticeTarget::Chord { root, quality, .. } => {
                if let Some(ref ch) = telemetry.chord {
                    if ch.root == *root {
                        let req: Vec<PitchClass> = quality
                            .core_intervals()
                            .iter()
                            .map(|&iv| root.transpose(iv as i32))
                            .collect();
                        let matches_core = match self.tolerance {
                            TolerancePreset::Easy => {
                                req.iter().filter(|pc| ch.pitch_classes.contains(pc)).count() >= 2
                            }
                            TolerancePreset::Normal => ch.quality == *quality || req.iter().all(|pc| ch.pitch_classes.contains(pc)),
                            TolerancePreset::Pro => ch.quality == *quality && ch.confidence >= 0.64,
                        };
                        if matches_core {
                            return MatchState::Hit;
                        }
                    }
                }
                MatchState::Miss
            }
            PracticeTarget::Note { pitch_class, midi, .. } => {
                if let Some(ref p) = telemetry.pitch {
                    let note_match = if self.tolerance.exact_octave() {
                        p.midi == *midi
                    } else {
                        p.pitch_class == *pitch_class
                    };
                    if note_match {
                        let win = self.tolerance.cents_window();
                        if p.cents.abs() <= win {
                            return MatchState::Hit;
                        } else if p.cents > win {
                            return MatchState::Sharp;
                        } else {
                            return MatchState::Flat;
                        }
                    }
                }
                MatchState::Miss
            }
        }
    }

    fn next_rand(&mut self) -> u32 {
        self.rng_state = self.rng_state.wrapping_mul(1664525).wrapping_add(1013904223);
        self.rng_state >> 8
    }
}

enum MatchState {
    Hit,
    Sharp,
    Flat,
    Miss,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TabPlaybackMode {
    #[default]
    WaitForNote,
    TempoSync,
}

#[derive(Debug, Clone)]
pub struct TabPlayerState {
    pub exercise: TabExercise,
    pub mode: TabPlaybackMode,
    pub playing: bool,
    pub step_idx: usize,
    pub bpm: u16,
    pub speed_mult: f32,
    pub metronome_on: bool,
    pub loop_range: Option<(usize, usize)>,
    pub beat_accum: f32,
    pub metro_accum: f32,
    pub metro_beat: u32,
    pub hold_ms: f32,
    pub step_matched_in_sync: bool,
    pub last_grade: FeedbackKind,
    pub hits: u32,
    pub misses: u32,
    pub completed: bool,
}

impl TabPlayerState {
    pub fn new(exercise: TabExercise) -> Self {
        let bpm = exercise.bpm;
        Self {
            exercise,
            mode: TabPlaybackMode::WaitForNote,
            playing: false,
            step_idx: 0,
            bpm,
            speed_mult: 1.0,
            metronome_on: true,
            loop_range: None,
            beat_accum: 0.0,
            metro_accum: 0.0,
            metro_beat: 0,
            hold_ms: 0.0,
            step_matched_in_sync: false,
            last_grade: FeedbackKind::Idle,
            hits: 0,
            misses: 0,
            completed: false,
        }
    }

    pub fn load_exercise(&mut self, exercise: TabExercise) {
        self.bpm = exercise.bpm;
        self.exercise = exercise;
        self.loop_range = None;
        self.restart();
    }

    pub fn restart(&mut self) {
        self.step_idx = self.loop_range.map(|(a, _)| a).unwrap_or(0);
        self.beat_accum = 0.0;
        self.metro_accum = 0.0;
        self.metro_beat = 0;
        self.hold_ms = 0.0;
        self.step_matched_in_sync = false;
        self.completed = false;
        self.last_grade = FeedbackKind::Idle;
    }

    pub fn current_step(&self) -> Option<&crate::tabs::TabStep> {
        self.exercise.steps.get(self.step_idx)
    }

    /// Returns `(metronome_click_option, step_changed, completed_now, hit_now, miss_now)`.
    pub fn update(
        &mut self,
        telemetry: &AudioTelemetry,
        dt_sec: f32,
        tuning: &Tuning,
        tolerance: TolerancePreset,
    ) -> (Option<bool>, bool, bool, bool, bool) {
        if !self.playing || self.exercise.steps.is_empty() {
            return (None, false, false, false, false);
        }

        let dt = dt_sec.clamp(0.001, 0.1);
        let eff_bpm = (self.bpm as f32 * self.speed_mult).clamp(25.0, 260.0);
        let beats_per_sec = eff_bpm / 60.0;

        // Metronome beat pulse
        let mut metro_pulse = None;
        if self.metronome_on {
            self.metro_accum += dt * beats_per_sec;
            if self.metro_accum >= 1.0 {
                self.metro_accum -= 1.0;
                metro_pulse = Some(self.metro_beat.is_multiple_of(4));
                self.metro_beat = self.metro_beat.wrapping_add(1);
            }
        }

        let Some(step) = self.exercise.steps.get(self.step_idx).cloned() else {
            self.playing = false;
            return (metro_pulse, false, false, false, false);
        };

        let matched = step_matches_telemetry(&step, telemetry, tuning, tolerance);
        let mut step_changed = false;
        let mut completed_now = false;
        let mut hit_now = false;
        let mut miss_now = false;

        match self.mode {
            TabPlaybackMode::WaitForNote => {
                if matched {
                    self.hold_ms += dt * 1000.0;
                    if self.hold_ms >= tolerance.hold_ms() {
                        self.hold_ms = 0.0;
                        self.hits += 1;
                        self.last_grade = FeedbackKind::Locked;
                        hit_now = true;
                        let (chg, done) = self.advance_step();
                        step_changed = chg;
                        completed_now = done;
                    }
                } else {
                    self.hold_ms = (self.hold_ms - dt * 1200.0).max(0.0);
                }
            }
            TabPlaybackMode::TempoSync => {
                if matched && !self.step_matched_in_sync {
                    self.step_matched_in_sync = true;
                    let ratio = self.beat_accum / step.beats.max(0.25);
                    self.last_grade = if ratio < 0.35 {
                        FeedbackKind::Perfect
                    } else {
                        FeedbackKind::Good
                    };
                    self.hits += 1;
                    hit_now = true;
                }
                self.beat_accum += dt * beats_per_sec;
                if self.beat_accum >= step.beats.max(0.25) {
                    self.beat_accum -= step.beats.max(0.25);
                    if !self.step_matched_in_sync {
                        self.misses += 1;
                        self.last_grade = FeedbackKind::Miss;
                        miss_now = true;
                    }
                    self.step_matched_in_sync = false;
                    let (chg, done) = self.advance_step();
                    step_changed = chg;
                    completed_now = done;
                }
            }
        }

        (metro_pulse, step_changed, completed_now, hit_now, miss_now)
    }

    fn advance_step(&mut self) -> (bool, bool) {
        let end_idx = self
            .loop_range
            .map(|(_, b)| b.min(self.exercise.steps.len().saturating_sub(1)))
            .unwrap_or_else(|| self.exercise.steps.len().saturating_sub(1));
        let start_idx = self.loop_range.map(|(a, _)| a.min(end_idx)).unwrap_or(0);

        if self.step_idx < end_idx {
            self.step_idx += 1;
            (true, false)
        } else if self.loop_range.is_some() {
            self.step_idx = start_idx;
            (true, false)
        } else {
            self.playing = false;
            self.completed = true;
            (true, true)
        }
    }
}

fn step_matches_telemetry(
    step: &crate::tabs::TabStep,
    telemetry: &AudioTelemetry,
    tuning: &Tuning,
    tolerance: TolerancePreset,
) -> bool {
    if !telemetry.gate_open {
        return false;
    }
    let mut target_midis = Vec::new();
    let mut target_pcs = Vec::new();
    for (s, fret) in step.notes.iter().enumerate() {
        if let Some(f) = fret {
            let m = tuning.midi_at(s, *f);
            target_midis.push(m);
            let pc = PitchClass::from_midi(m);
            if !target_pcs.contains(&pc) {
                target_pcs.push(pc);
            }
        }
    }
    if target_midis.is_empty() {
        return false;
    }
    if target_midis.len() == 1 {
        if let Some(ref p) = telemetry.pitch {
            let ok = if tolerance.exact_octave() {
                p.midi == target_midis[0]
            } else {
                p.pitch_class == target_pcs[0]
            };
            return ok && p.cents.abs() <= tolerance.cents_window();
        }
        false
    } else {
        // Multi-note / chord step: match via chord detector or pitch-class chromagram coverage
        if let Some(ref ch) = telemetry.chord {
            if target_pcs.iter().filter(|pc| ch.pitch_classes.contains(pc)).count()
                >= target_pcs.len().min(2)
            {
                return true;
            }
        }
        let strong_hits = target_pcs
            .iter()
            .filter(|pc| telemetry.chromagram[pc.index()] > 0.45)
            .count();
        strong_hits >= target_pcs.len().min(2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum EarDrillKind {
    #[default]
    FindNoteOnString,
    IdentifyInterval,
    IdentifyChordQuality,
}

impl EarDrillKind {
    pub const ALL: [EarDrillKind; 3] = [
        EarDrillKind::FindNoteOnString,
        EarDrillKind::IdentifyInterval,
        EarDrillKind::IdentifyChordQuality,
    ];

    pub fn label(self) -> &'static str {
        match self {
            EarDrillKind::FindNoteOnString => "Find Note on String",
            EarDrillKind::IdentifyInterval => "Interval Recognition",
            EarDrillKind::IdentifyChordQuality => "Chord Quality",
        }
    }
}

#[derive(Debug, Clone)]
pub struct EarDrillState {
    pub kind: EarDrillKind,
    pub prompt_text: String,
    pub target_string: usize,
    pub target_fret: u8,
    pub target_midi: u8,
    pub target_interval: Interval,
    pub target_chord_root: PitchClass,
    pub target_chord_quality: ChordQuality,
    pub options: Vec<String>,
    pub answered: Option<bool>,
    pub explanation: String,
    pub hits: u32,
    pub attempts: u32,
    pub streak: u32,
    pub hold_ms: f32,
    pub rng_state: u32,
}

impl Default for EarDrillState {
    fn default() -> Self {
        Self::new(0xFA57_1234)
    }
}

impl EarDrillState {
    pub fn new(seed: u32) -> Self {
        let mut s = Self {
            kind: EarDrillKind::FindNoteOnString,
            prompt_text: String::new(),
            target_string: 0,
            target_fret: 0,
            target_midi: 40,
            target_interval: INTERVALS[7],
            target_chord_root: PitchClass::C,
            target_chord_quality: ChordQuality::Major,
            options: Vec::new(),
            answered: None,
            explanation: String::new(),
            hits: 0,
            attempts: 0,
            streak: 0,
            hold_ms: 0.0,
            rng_state: seed.max(1),
        };
        s.next_question(&crate::theory::TuningId::StandardE.tuning());
        s
    }

    pub fn set_kind(&mut self, kind: EarDrillKind, tuning: &Tuning) {
        self.kind = kind;
        self.next_question(tuning);
    }

    pub fn next_question(&mut self, tuning: &Tuning) {
        self.answered = None;
        self.explanation.clear();
        self.hold_ms = 0.0;
        self.options.clear();

        match self.kind {
            EarDrillKind::FindNoteOnString => {
                let s = (self.next_rand() as usize) % 6;
                let f = (self.next_rand() % 13) as u8;
                let m = tuning.midi_at(s, f);
                let pc = PitchClass::from_midi(m);
                self.target_string = s;
                self.target_fret = f;
                self.target_midi = m;
                self.prompt_text = format!(
                    "Find {} on String {} ({})",
                    pc.name_sharp(),
                    Tuning::string_number(s),
                    tuning.string_label(s)
                );
            }
            EarDrillKind::IdentifyInterval => {
                let pool = [2u8, 3, 4, 5, 6, 7, 9, 10, 11];
                let iv_semi = pool[(self.next_rand() as usize) % pool.len()];
                let base_midi = 48 + (self.next_rand() % 13) as u8; // C3..C4
                self.target_midi = base_midi;
                self.target_interval = Interval::from_semitones(iv_semi);
                self.prompt_text = "Listen & identify the interval played".into();
                self.options = pool
                    .iter()
                    .map(|&s| Interval::from_semitones(s).name.to_string())
                    .collect();
            }
            EarDrillKind::IdentifyChordQuality => {
                let pool = [
                    ChordQuality::Major,
                    ChordQuality::Minor,
                    ChordQuality::Dom7,
                    ChordQuality::Maj7,
                    ChordQuality::Min7,
                    ChordQuality::Sus4,
                    ChordQuality::Dim,
                    ChordQuality::Power5,
                ];
                let q = pool[(self.next_rand() as usize) % pool.len()];
                let root = PitchClass::ALL[(self.next_rand() as usize) % 12];
                self.target_chord_root = root;
                self.target_chord_quality = q;
                self.prompt_text = "Listen & identify the chord quality".into();
                self.options = pool.iter().map(|c| c.display_name().to_string()).collect();
            }
        }
    }

    pub fn prompt_audio_freqs(&self, tuning: &Tuning, a4_hz: f32) -> Vec<f32> {
        match self.kind {
            EarDrillKind::FindNoteOnString => {
                vec![crate::theory::midi_to_freq(self.target_midi as f32, a4_hz)]
            }
            EarDrillKind::IdentifyInterval => vec![
                crate::theory::midi_to_freq(self.target_midi as f32, a4_hz),
                crate::theory::midi_to_freq(
                    (self.target_midi + self.target_interval.semitones) as f32,
                    a4_hz,
                ),
            ],
            EarDrillKind::IdentifyChordQuality => {
                let vs = chord_voicings(self.target_chord_root, self.target_chord_quality, tuning.id);
                let mut freqs = Vec::new();
                if let Some(v) = vs.first() {
                    for (s, fret) in v.frets.iter().enumerate() {
                        if let Some(f) = fret {
                            freqs.push(crate::theory::midi_to_freq(tuning.midi_at(s, *f) as f32, a4_hz));
                        }
                    }
                }
                freqs
            }
        }
    }

    pub fn answer_fret(&mut self, string_idx: usize, fret: u8, tuning: &Tuning) -> bool {
        if self.answered.is_some() || self.kind != EarDrillKind::FindNoteOnString {
            return false;
        }
        let target_pc = PitchClass::from_midi(self.target_midi);
        let clicked_pc = tuning.pitch_class_at(string_idx, fret);
        let correct = string_idx == self.target_string && clicked_pc == target_pc;
        self.record(
            correct,
            format!(
                "{} on String {} is Fret {} ({}{}).",
                target_pc.name_sharp(),
                Tuning::string_number(self.target_string),
                self.target_fret,
                target_pc.name_sharp(),
                midi_octave(self.target_midi)
            ),
        );
        correct
    }

    pub fn answer_option(&mut self, option: &str) -> bool {
        if self.answered.is_some() {
            return false;
        }
        match self.kind {
            EarDrillKind::IdentifyInterval => {
                let correct = option == self.target_interval.name;
                self.record(
                    correct,
                    format!(
                        "That was a {} ({} semitones).",
                        self.target_interval.name, self.target_interval.semitones
                    ),
                );
                correct
            }
            EarDrillKind::IdentifyChordQuality => {
                let correct = option == self.target_chord_quality.display_name();
                self.record(
                    correct,
                    format!(
                        "That chord was {} ({}).",
                        self.target_chord_quality.format_chord(self.target_chord_root),
                        self.target_chord_quality.display_name()
                    ),
                );
                correct
            }
            EarDrillKind::FindNoteOnString => false,
        }
    }

    /// Optional live guitar audio answering for Ear & Fretboard Drills.
    pub fn check_live_audio(&mut self, telemetry: &AudioTelemetry, dt_sec: f32, tolerance: TolerancePreset) -> Option<bool> {
        if self.answered.is_some() || !telemetry.gate_open {
            self.hold_ms = 0.0;
            return None;
        }
        let target_hit = match self.kind {
            EarDrillKind::FindNoteOnString => telemetry.pitch.as_ref().is_some_and(|p| {
                p.pitch_class == PitchClass::from_midi(self.target_midi)
                    && p.cents.abs() <= tolerance.cents_window()
            }),
            EarDrillKind::IdentifyChordQuality => telemetry
                .chord
                .as_ref()
                .is_some_and(|c| c.quality == self.target_chord_quality),
            EarDrillKind::IdentifyInterval => false,
        };
        if target_hit {
            self.hold_ms += dt_sec * 1000.0;
            if self.hold_ms >= tolerance.hold_ms() {
                let msg = match self.kind {
                    EarDrillKind::FindNoteOnString => format!(
                        "Locked {} via live guitar!",
                        PitchClass::from_midi(self.target_midi).name_sharp()
                    ),
                    _ => format!(
                        "Locked {} via live guitar!",
                        self.target_chord_quality.display_name()
                    ),
                };
                self.record(true, msg);
                return Some(true);
            }
        } else {
            self.hold_ms = (self.hold_ms - dt_sec * 900.0).max(0.0);
        }
        None
    }

    fn record(&mut self, correct: bool, explanation: String) {
        self.answered = Some(correct);
        self.attempts += 1;
        if correct {
            self.hits += 1;
            self.streak += 1;
        } else {
            self.streak = 0;
        }
        self.explanation = explanation;
    }

    fn next_rand(&mut self) -> u32 {
        self.rng_state = self.rng_state.wrapping_mul(1664525).wrapping_add(1013904223);
        self.rng_state >> 8
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::{DspConfig, DspEngine};
    use crate::synth::Synth;
    use crate::tabs::builtin_exercises;
    use crate::theory::{midi_to_freq, TuningId};

    #[test]
    fn trainer_hold_lock_advances_on_matching_note() {
        let tuning = TuningId::StandardE.tuning();
        let mut tr = PracticeTrainer::new(99);
        tr.set_drill(PracticeDrillKind::ScaleRunner, &tuning);
        let midi = match tr.target {
            PracticeTarget::Note { midi, .. } => midi,
            _ => panic!("Expected note target"),
        };
        let hz = midi_to_freq(midi as f32, 440.0);
        let pcm = Synth::pluck_note(hz, 0.7, 48_000.0, 0.9, 0.65);
        let mut dsp = DspEngine::new(DspConfig::default());
        let mut tel = AudioTelemetry::default();
        for off in [4096, 5000, 6000] {
            tel = dsp.process_frame(&pcm[off - 4096..off], 0.016, &tuning);
        }
        let mut locked = false;
        for _ in 0..10 {
            if tr.update(&tel, 0.02, &tuning) {
                locked = true;
                break;
            }
        }
        assert!(locked, "Trainer should lock target after hold duration");
        assert_eq!(tr.hits, 1);
        assert_eq!(tr.streak, 1);
    }

    #[test]
    fn tab_player_wait_for_note_advances() {
        let tuning = TuningId::StandardE.tuning();
        let ex = builtin_exercises().into_iter().next().unwrap();
        let mut player = TabPlayerState::new(ex);
        player.playing = true;
        player.mode = TabPlaybackMode::WaitForNote;

        let e2_pcm = Synth::pluck_note(82.41, 0.7, 48_000.0, 0.9, 0.6);
        let mut dsp = DspEngine::new(DspConfig::default());
        let mut tel = AudioTelemetry::default();
        for off in [4096, 5000, 6000] {
            tel = dsp.process_frame(&e2_pcm[off - 4096..off], 0.016, &tuning);
        }
        let mut advanced = false;
        for _ in 0..10 {
            let (_, chg, _, _, _) = player.update(&tel, 0.02, &tuning, TolerancePreset::Normal);
            if chg {
                advanced = true;
                break;
            }
        }
        assert!(advanced);
        assert_eq!(player.step_idx, 1);
    }

    #[test]
    fn ear_drill_ui_grading() {
        let tuning = TuningId::StandardE.tuning();
        let mut ear = EarDrillState::new(7);
        assert!(ear.answer_fret(ear.target_string, ear.target_fret, &tuning));
        assert_eq!(ear.hits, 1);
        ear.set_kind(EarDrillKind::IdentifyChordQuality, &tuning);
        let ans = ear.target_chord_quality.display_name().to_string();
        assert!(ear.answer_option(&ans));
        assert_eq!(ear.hits, 2);
    }
}

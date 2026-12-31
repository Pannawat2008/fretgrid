pub mod chords;
pub mod dsp;
pub mod scales;
pub mod stats;
pub mod synth;
pub mod tabs;
pub mod theory;
pub mod trainer;

pub use chords::{BarreInfo, ChordQuality, ChordVoicing};
pub use dsp::{AudioTelemetry, ChordReading, DspConfig, DspEngine, PitchReading, StringVibration};
pub use scales::{CagedShape, ScaleKind, TriadPosition, TriadQuality, TriadSet};
pub use stats::{
    AccentPreset, AppSettings, AudioChannelMode, DemoPattern, FretRange, FretboardOrientation,
    ModeStats, ThemeMode, UserProgress, VisualizerDeckMode,
};
pub use synth::{DemoStreamer, Synth};
pub use tabs::{Difficulty, TabExercise, TabStep};
pub use theory::{Interval, PitchClass, Tuning, TuningId, NUM_STRINGS};
pub use trainer::{
    EarDrillKind, EarDrillState, FeedbackKind, PracticeDrillKind, PracticeTarget, PracticeTrainer,
    TabPlaybackMode, TabPlayerState, TolerancePreset,
};

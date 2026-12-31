pub mod ai_provider;
pub mod chords;
pub mod dsp;
pub mod scales;
pub mod song_ai;
pub mod stats;
pub mod stems;
pub mod synth;
pub mod tabs;
pub mod theory;
pub mod trainer;

pub use ai_provider::{AiAnalysisMode, AiConfig, AiProviderPreset, AuthHeaderKind};
pub use chords::{BarreInfo, ChordQuality, ChordVoicing};
pub use dsp::{
    ifft_in_place, AudioTelemetry, ChordReading, DspConfig, DspEngine, PitchReading,
    StringVibration,
};
pub use scales::{CagedShape, ScaleKind, TriadPosition, TriadQuality, TriadSet};
pub use song_ai::{
    analyze_song_pcm, choose_voice_led_voicing, encode_wav_16k_base64, encode_wav_16k_bytes,
    generate_demo_song_pcm, generate_demo_song_stereo, suggest_capo, CapoSuggestion, ChordSegment,
    LiveSongAnalyzer, SongAnalysis,
};
pub use stats::{
    AccentPreset, AppSettings, AudioChannelMode, DemoPattern, FretRange, FretboardOrientation,
    ModeStats, ThemeMode, UserProgress, VisualizerDeckMode,
};
pub use stems::{
    encode_wav_pcm16_bytes, extract_pcm_slice, select_analysis_pcm, separate_stems_dsp,
    ChordAuditionMode, NeuralStemUrls, ReplicatePrediction, StemBackendPreset, StemBuffers,
    StemConfig, StemMixState, StemPreset, STEM_SAMPLE_RATE,
};
pub use synth::{DemoStreamer, Synth};
pub use tabs::{Difficulty, TabExercise, TabStep};
pub use theory::{Interval, PitchClass, Tuning, TuningId, NUM_STRINGS};
pub use trainer::{
    EarDrillKind, EarDrillState, FeedbackKind, PracticeDrillKind, PracticeTarget, PracticeTrainer,
    TabPlaybackMode, TabPlayerState, TolerancePreset,
};

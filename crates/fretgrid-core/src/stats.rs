use serde::{Deserialize, Serialize};

use crate::ai_provider::AiConfig;
use crate::stems::StemConfig;
use crate::tabs::TabExercise;
use crate::theory::TuningId;
use crate::trainer::TolerancePreset;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    Night,
    Day,
}

impl ThemeMode {
    pub fn as_attr(self) -> &'static str {
        match self {
            ThemeMode::Night => "night",
            ThemeMode::Day => "day",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            ThemeMode::Night => ThemeMode::Day,
            ThemeMode::Day => ThemeMode::Night,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AccentPreset {
    #[default]
    Industrial,
    Oscilloscope,
    Crimson,
}

impl AccentPreset {
    pub const ALL: [AccentPreset; 3] = [
        AccentPreset::Industrial,
        AccentPreset::Oscilloscope,
        AccentPreset::Crimson,
    ];

    pub fn as_attr(self) -> &'static str {
        match self {
            AccentPreset::Industrial => "industrial",
            AccentPreset::Oscilloscope => "oscilloscope",
            AccentPreset::Crimson => "crimson",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AccentPreset::Industrial => "Industrial Instrument",
            AccentPreset::Oscilloscope => "Oscilloscope Amp-Rack",
            AccentPreset::Crimson => "Laser Crimson",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            AccentPreset::Industrial => "Acid-Lime / Cyber-Cyan · Vermilion / Cobalt",
            AccentPreset::Oscilloscope => "Phosphor Amber / Electric Cyan · Cobalt / Amber",
            AccentPreset::Crimson => "Laser Crimson / Chalk Silver · Crimson / Graphite",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FretboardOrientation {
    /// High e string at top (matches guitar TAB)
    #[default]
    TabHighTop,
    /// Low E string at top (matches looking down at guitar)
    PovLowTop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FretRange {
    Frets12,
    #[default]
    Frets24,
}

impl FretRange {
    pub fn max_fret(self) -> u8 {
        match self {
            FretRange::Frets12 => 12,
            FretRange::Frets24 => 24,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum VisualizerDeckMode {
    Scope,
    Spectrum,
    Chroma,
    #[default]
    Tuner,
}

impl VisualizerDeckMode {
    pub const ALL: [VisualizerDeckMode; 4] = [
        VisualizerDeckMode::Scope,
        VisualizerDeckMode::Spectrum,
        VisualizerDeckMode::Chroma,
        VisualizerDeckMode::Tuner,
    ];

    pub fn code(self) -> &'static str {
        match self {
            VisualizerDeckMode::Scope => "01 SCOPE",
            VisualizerDeckMode::Spectrum => "02 SPECTRUM",
            VisualizerDeckMode::Chroma => "03 CHROMA",
            VisualizerDeckMode::Tuner => "04 TUNER",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AudioChannelMode {
    Ch1Left,
    Ch2Right,
    #[default]
    MonoMix,
}

impl AudioChannelMode {
    pub const ALL: [AudioChannelMode; 3] = [
        AudioChannelMode::Ch1Left,
        AudioChannelMode::Ch2Right,
        AudioChannelMode::MonoMix,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AudioChannelMode::Ch1Left => "CH 1 (LEFT)",
            AudioChannelMode::Ch2Right => "CH 2 (RIGHT)",
            AudioChannelMode::MonoMix => "MONO MIX",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DemoPattern {
    #[default]
    EmGdcStrum,
    AmPentatonic,
    OpenStringSweep,
    A4Reference,
}

impl DemoPattern {
    pub const ALL: [DemoPattern; 4] = [
        DemoPattern::EmGdcStrum,
        DemoPattern::AmPentatonic,
        DemoPattern::OpenStringSweep,
        DemoPattern::A4Reference,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DemoPattern::EmGdcStrum => "Em–G–D–C Strum",
            DemoPattern::AmPentatonic => "Am Pentatonic Lick",
            DemoPattern::OpenStringSweep => "Open String Sweep",
            DemoPattern::A4Reference => "A4 = 440Hz Ref",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemeMode,
    pub accent: AccentPreset,
    pub tuning: TuningId,
    pub left_handed: bool,
    pub orientation: FretboardOrientation,
    pub fret_range: FretRange,
    pub tolerance: TolerancePreset,
    pub deck_mode: VisualizerDeckMode,
    pub a4_hz: f32,
    pub input_gain_db: f32,
    pub noise_gate_db: f32,
    pub di_monitor: bool,
    pub channel_mode: AudioChannelMode,
    pub device_id: Option<String>,
    pub demo_pattern: DemoPattern,
    pub show_intervals: bool,
    pub ai: AiConfig,
    pub stems: StemConfig,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Night,
            accent: AccentPreset::Industrial,
            tuning: TuningId::StandardE,
            left_handed: false,
            orientation: FretboardOrientation::TabHighTop,
            fret_range: FretRange::Frets24,
            tolerance: TolerancePreset::Normal,
            deck_mode: VisualizerDeckMode::Tuner,
            a4_hz: 440.0,
            input_gain_db: 6.0,
            noise_gate_db: -48.0,
            di_monitor: false,
            channel_mode: AudioChannelMode::MonoMix,
            device_id: None,
            demo_pattern: DemoPattern::EmGdcStrum,
            show_intervals: false,
            ai: AiConfig::default(),
            stems: StemConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ModeStats {
    pub hits: u32,
    pub attempts: u32,
    pub best_streak: u32,
}

impl ModeStats {
    pub fn accuracy_pct(&self) -> f32 {
        if self.attempts == 0 {
            0.0
        } else {
            (self.hits as f32 / self.attempts as f32) * 100.0
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct UserProgress {
    pub total_hits: u32,
    pub total_attempts: u32,
    pub best_streak: u32,
    pub trainer_stats: ModeStats,
    pub tab_stats: ModeStats,
    pub ear_stats: ModeStats,
    pub completed_exercises: Vec<String>,
    pub custom_exercises: Vec<TabExercise>,
}

impl UserProgress {
    pub fn record_hit(&mut self, category: &str, streak: u32) {
        self.total_hits += 1;
        self.total_attempts += 1;
        if streak > self.best_streak {
            self.best_streak = streak;
        }
        let target = match category {
            "trainer" => &mut self.trainer_stats,
            "tab" => &mut self.tab_stats,
            _ => &mut self.ear_stats,
        };
        target.hits += 1;
        target.attempts += 1;
        if streak > target.best_streak {
            target.best_streak = streak;
        }
    }

    pub fn record_miss(&mut self, category: &str) {
        self.total_attempts += 1;
        let target = match category {
            "trainer" => &mut self.trainer_stats,
            "tab" => &mut self.tab_stats,
            _ => &mut self.ear_stats,
        };
        target.attempts += 1;
    }

    pub fn mark_exercise_complete(&mut self, id: &str) {
        if !self.completed_exercises.iter().any(|existing| existing == id) {
            self.completed_exercises.push(id.to_string());
        }
    }

    pub fn overall_accuracy_pct(&self) -> f32 {
        if self.total_attempts == 0 {
            0.0
        } else {
            (self.total_hits as f32 / self.total_attempts as f32) * 100.0
        }
    }
}

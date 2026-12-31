use serde::{Deserialize, Serialize};

use crate::theory::{PitchClass, Tuning, TuningId, NUM_STRINGS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChordQuality {
    Major,
    Minor,
    Power5,
    Dom7,
    Maj7,
    Min7,
    Sus2,
    Sus4,
    Add9,
    Dim,
    Aug,
    Min7b5,
}

impl ChordQuality {
    pub const ALL: [ChordQuality; 12] = [
        ChordQuality::Major,
        ChordQuality::Minor,
        ChordQuality::Power5,
        ChordQuality::Dom7,
        ChordQuality::Maj7,
        ChordQuality::Min7,
        ChordQuality::Sus2,
        ChordQuality::Sus4,
        ChordQuality::Add9,
        ChordQuality::Dim,
        ChordQuality::Aug,
        ChordQuality::Min7b5,
    ];

    /// Chord qualities used for real-time chromagram template matching (10 * 12 = 120 templates).
    pub const DSP_TEMPLATES: [ChordQuality; 10] = [
        ChordQuality::Major,
        ChordQuality::Minor,
        ChordQuality::Power5,
        ChordQuality::Dom7,
        ChordQuality::Maj7,
        ChordQuality::Min7,
        ChordQuality::Sus2,
        ChordQuality::Sus4,
        ChordQuality::Dim,
        ChordQuality::Aug,
    ];

    pub fn suffix(self) -> &'static str {
        match self {
            ChordQuality::Major => "",
            ChordQuality::Minor => "m",
            ChordQuality::Power5 => "5",
            ChordQuality::Dom7 => "7",
            ChordQuality::Maj7 => "maj7",
            ChordQuality::Min7 => "m7",
            ChordQuality::Sus2 => "sus2",
            ChordQuality::Sus4 => "sus4",
            ChordQuality::Add9 => "add9",
            ChordQuality::Dim => "dim",
            ChordQuality::Aug => "aug",
            ChordQuality::Min7b5 => "m7b5",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            ChordQuality::Major => "Major",
            ChordQuality::Minor => "Minor",
            ChordQuality::Power5 => "Power 5th",
            ChordQuality::Dom7 => "Dominant 7",
            ChordQuality::Maj7 => "Major 7",
            ChordQuality::Min7 => "Minor 7",
            ChordQuality::Sus2 => "Suspended 2",
            ChordQuality::Sus4 => "Suspended 4",
            ChordQuality::Add9 => "Add 9",
            ChordQuality::Dim => "Diminished",
            ChordQuality::Aug => "Augmented",
            ChordQuality::Min7b5 => "Half-Dim (m7b5)",
        }
    }

    pub fn intervals(self) -> &'static [u8] {
        match self {
            ChordQuality::Major => &[0, 4, 7],
            ChordQuality::Minor => &[0, 3, 7],
            ChordQuality::Power5 => &[0, 7],
            ChordQuality::Dom7 => &[0, 4, 7, 10],
            ChordQuality::Maj7 => &[0, 4, 7, 11],
            ChordQuality::Min7 => &[0, 3, 7, 10],
            ChordQuality::Sus2 => &[0, 2, 7],
            ChordQuality::Sus4 => &[0, 5, 7],
            ChordQuality::Add9 => &[0, 2, 4, 7],
            ChordQuality::Dim => &[0, 3, 6],
            ChordQuality::Aug => &[0, 4, 8],
            ChordQuality::Min7b5 => &[0, 3, 6, 10],
        }
    }

    /// Core pitch classes required for octave-smart matching (root + defining 3rd/5th/7th).
    pub fn core_intervals(self) -> &'static [u8] {
        match self {
            ChordQuality::Add9 => &[0, 4, 7],
            other => other.intervals(),
        }
    }

    pub fn parse_suffix(raw: &str) -> Option<Self> {
        let s = raw.trim();
        match s {
            "" | "maj" | "M" => Some(ChordQuality::Major),
            "m" | "min" | "-" => Some(ChordQuality::Minor),
            "5" => Some(ChordQuality::Power5),
            "7" | "dom7" => Some(ChordQuality::Dom7),
            "maj7" | "M7" | "Δ7" => Some(ChordQuality::Maj7),
            "m7" | "min7" | "-7" => Some(ChordQuality::Min7),
            "sus2" => Some(ChordQuality::Sus2),
            "sus4" | "sus" => Some(ChordQuality::Sus4),
            "add9" => Some(ChordQuality::Add9),
            "dim" | "o" | "°" => Some(ChordQuality::Dim),
            "aug" | "+" => Some(ChordQuality::Aug),
            "m7b5" | "ø" | "ø7" => Some(ChordQuality::Min7b5),
            _ => None,
        }
    }

    pub fn format_chord(self, root: PitchClass) -> String {
        format!("{}{}", root.name_sharp(), self.suffix())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BarreInfo {
    pub fret: u8,
    pub from_string: usize,
    pub to_string: usize,
    pub finger: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChordVoicing {
    pub name: String,
    pub root: PitchClass,
    pub quality: ChordQuality,
    /// String index 0 = low string (6), index 5 = high string (1).
    pub frets: [Option<u8>; NUM_STRINGS],
    pub fingers: [Option<u8>; NUM_STRINGS],
    pub barre: Option<BarreInfo>,
    pub position_label: String,
}

impl ChordVoicing {
    pub fn pitch_classes(&self, tuning: &Tuning) -> Vec<PitchClass> {
        let mut pcs = Vec::new();
        for (s, fret) in self.frets.iter().enumerate() {
            if let Some(f) = fret {
                let pc = tuning.pitch_class_at(s, *f);
                if !pcs.contains(&pc) {
                    pcs.push(pc);
                }
            }
        }
        pcs
    }

    pub fn min_fretted(&self) -> u8 {
        self.frets
            .iter()
            .filter_map(|&f| f)
            .filter(|&f| f > 0)
            .min()
            .unwrap_or(0)
    }

    pub fn max_fretted(&self) -> u8 {
        self.frets.iter().filter_map(|&f| f).max().unwrap_or(0)
    }
}

pub fn parse_chord_symbol(input: &str) -> Option<(PitchClass, ChordQuality)> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (root, consumed) = PitchClass::parse_root(trimmed)?;
    let rest = trimmed[consumed..].split('/').next().unwrap_or("");
    let quality = ChordQuality::parse_suffix(rest)?;
    Some((root, quality))
}

struct OpenShape {
    root: PitchClass,
    quality: ChordQuality,
    frets: [Option<u8>; 6],
    fingers: [Option<u8>; 6],
    label: &'static str,
}

const OPEN_SHAPES: &[OpenShape] = &[
    // Major open chords
    OpenShape { root: PitchClass::C, quality: ChordQuality::Major, frets: [None, Some(3), Some(2), Some(0), Some(1), Some(0)], fingers: [None, Some(3), Some(2), None, Some(1), None], label: "Open C" },
    OpenShape { root: PitchClass::A, quality: ChordQuality::Major, frets: [None, Some(0), Some(2), Some(2), Some(2), Some(0)], fingers: [None, None, Some(1), Some(2), Some(3), None], label: "Open A" },
    OpenShape { root: PitchClass::G, quality: ChordQuality::Major, frets: [Some(3), Some(2), Some(0), Some(0), Some(0), Some(3)], fingers: [Some(2), Some(1), None, None, None, Some(3)], label: "Open G" },
    OpenShape { root: PitchClass::G, quality: ChordQuality::Major, frets: [Some(3), Some(2), Some(0), Some(0), Some(3), Some(3)], fingers: [Some(2), Some(1), None, None, Some(3), Some(4)], label: "Open G (4-finger)" },
    OpenShape { root: PitchClass::E, quality: ChordQuality::Major, frets: [Some(0), Some(2), Some(2), Some(1), Some(0), Some(0)], fingers: [None, Some(2), Some(3), Some(1), None, None], label: "Open E" },
    OpenShape { root: PitchClass::D, quality: ChordQuality::Major, frets: [None, None, Some(0), Some(2), Some(3), Some(2)], fingers: [None, None, None, Some(1), Some(3), Some(2)], label: "Open D" },
    OpenShape { root: PitchClass::F, quality: ChordQuality::Major, frets: [None, None, Some(3), Some(2), Some(1), Some(1)], fingers: [None, None, Some(3), Some(2), Some(1), Some(1)], label: "Mini Open F" },
    // Minor open chords
    OpenShape { root: PitchClass::A, quality: ChordQuality::Minor, frets: [None, Some(0), Some(2), Some(2), Some(1), Some(0)], fingers: [None, None, Some(2), Some(3), Some(1), None], label: "Open Am" },
    OpenShape { root: PitchClass::E, quality: ChordQuality::Minor, frets: [Some(0), Some(2), Some(2), Some(0), Some(0), Some(0)], fingers: [None, Some(2), Some(3), None, None, None], label: "Open Em" },
    OpenShape { root: PitchClass::D, quality: ChordQuality::Minor, frets: [None, None, Some(0), Some(2), Some(3), Some(1)], fingers: [None, None, None, Some(2), Some(3), Some(1)], label: "Open Dm" },
    // Dominant 7 open chords
    OpenShape { root: PitchClass::C, quality: ChordQuality::Dom7, frets: [None, Some(3), Some(2), Some(3), Some(1), Some(0)], fingers: [None, Some(3), Some(2), Some(4), Some(1), None], label: "Open C7" },
    OpenShape { root: PitchClass::A, quality: ChordQuality::Dom7, frets: [None, Some(0), Some(2), Some(0), Some(2), Some(0)], fingers: [None, None, Some(2), None, Some(3), None], label: "Open A7" },
    OpenShape { root: PitchClass::G, quality: ChordQuality::Dom7, frets: [Some(3), Some(2), Some(0), Some(0), Some(0), Some(1)], fingers: [Some(3), Some(2), None, None, None, Some(1)], label: "Open G7" },
    OpenShape { root: PitchClass::E, quality: ChordQuality::Dom7, frets: [Some(0), Some(2), Some(0), Some(1), Some(0), Some(0)], fingers: [None, Some(2), None, Some(1), None, None], label: "Open E7" },
    OpenShape { root: PitchClass::D, quality: ChordQuality::Dom7, frets: [None, None, Some(0), Some(2), Some(1), Some(2)], fingers: [None, None, None, Some(2), Some(1), Some(3)], label: "Open D7" },
    OpenShape { root: PitchClass::B, quality: ChordQuality::Dom7, frets: [None, Some(2), Some(1), Some(2), Some(0), Some(2)], fingers: [None, Some(2), Some(1), Some(3), None, Some(4)], label: "Open B7" },
    // Major 7 open chords
    OpenShape { root: PitchClass::C, quality: ChordQuality::Maj7, frets: [None, Some(3), Some(2), Some(0), Some(0), Some(0)], fingers: [None, Some(3), Some(2), None, None, None], label: "Open Cmaj7" },
    OpenShape { root: PitchClass::F, quality: ChordQuality::Maj7, frets: [None, None, Some(3), Some(2), Some(1), Some(0)], fingers: [None, None, Some(3), Some(2), Some(1), None], label: "Open Fmaj7" },
    OpenShape { root: PitchClass::G, quality: ChordQuality::Maj7, frets: [Some(3), Some(2), Some(0), Some(0), Some(0), Some(2)], fingers: [Some(2), Some(1), None, None, None, Some(3)], label: "Open Gmaj7" },
    OpenShape { root: PitchClass::D, quality: ChordQuality::Maj7, frets: [None, None, Some(0), Some(2), Some(2), Some(2)], fingers: [None, None, None, Some(1), Some(1), Some(1)], label: "Open Dmaj7" },
    OpenShape { root: PitchClass::A, quality: ChordQuality::Maj7, frets: [None, Some(0), Some(2), Some(1), Some(2), Some(0)], fingers: [None, None, Some(2), Some(1), Some(3), None], label: "Open Amaj7" },
    OpenShape { root: PitchClass::E, quality: ChordQuality::Maj7, frets: [Some(0), Some(2), Some(1), Some(1), Some(0), Some(0)], fingers: [None, Some(3), Some(1), Some(2), None, None], label: "Open Emaj7" },
    // Minor 7 open chords
    OpenShape { root: PitchClass::A, quality: ChordQuality::Min7, frets: [None, Some(0), Some(2), Some(0), Some(1), Some(0)], fingers: [None, None, Some(2), None, Some(1), None], label: "Open Am7" },
    OpenShape { root: PitchClass::E, quality: ChordQuality::Min7, frets: [Some(0), Some(2), Some(0), Some(0), Some(0), Some(0)], fingers: [None, Some(2), None, None, None, None], label: "Open Em7" },
    OpenShape { root: PitchClass::D, quality: ChordQuality::Min7, frets: [None, None, Some(0), Some(2), Some(1), Some(1)], fingers: [None, None, None, Some(2), Some(1), Some(1)], label: "Open Dm7" },
    // Suspended / Add9 open chords
    OpenShape { root: PitchClass::A, quality: ChordQuality::Sus2, frets: [None, Some(0), Some(2), Some(2), Some(0), Some(0)], fingers: [None, None, Some(1), Some(2), None, None], label: "Open Asus2" },
    OpenShape { root: PitchClass::D, quality: ChordQuality::Sus2, frets: [None, None, Some(0), Some(2), Some(3), Some(0)], fingers: [None, None, None, Some(1), Some(3), None], label: "Open Dsus2" },
    OpenShape { root: PitchClass::A, quality: ChordQuality::Sus4, frets: [None, Some(0), Some(2), Some(2), Some(3), Some(0)], fingers: [None, None, Some(1), Some(2), Some(3), None], label: "Open Asus4" },
    OpenShape { root: PitchClass::D, quality: ChordQuality::Sus4, frets: [None, None, Some(0), Some(2), Some(3), Some(3)], fingers: [None, None, None, Some(1), Some(3), Some(4)], label: "Open Dsus4" },
    OpenShape { root: PitchClass::E, quality: ChordQuality::Sus4, frets: [Some(0), Some(2), Some(2), Some(2), Some(0), Some(0)], fingers: [None, Some(2), Some(3), Some(4), None, None], label: "Open Esus4" },
    OpenShape { root: PitchClass::C, quality: ChordQuality::Add9, frets: [None, Some(3), Some(2), Some(0), Some(3), Some(0)], fingers: [None, Some(2), Some(1), None, Some(3), None], label: "Open Cadd9" },
    OpenShape { root: PitchClass::G, quality: ChordQuality::Add9, frets: [Some(3), Some(0), Some(0), Some(0), Some(0), Some(3)], fingers: [Some(2), None, None, None, None, Some(3)], label: "Open Gadd9" },
    OpenShape { root: PitchClass::E, quality: ChordQuality::Power5, frets: [Some(0), Some(2), Some(2), None, None, None], fingers: [None, Some(1), Some(2), None, None, None], label: "Open E5" },
    OpenShape { root: PitchClass::A, quality: ChordQuality::Power5, frets: [None, Some(0), Some(2), Some(2), None, None], fingers: [None, None, Some(1), Some(2), None, None], label: "Open A5" },
    OpenShape { root: PitchClass::D, quality: ChordQuality::Power5, frets: [None, None, Some(0), Some(2), Some(3), None], fingers: [None, None, None, Some(1), Some(3), None], label: "Open D5" },
    // Open diminished / augmented / m7b5 samples
    OpenShape { root: PitchClass::B, quality: ChordQuality::Dim, frets: [None, Some(2), Some(3), Some(4), Some(3), None], fingers: [None, Some(1), Some(2), Some(4), Some(3), None], label: "Root-5 Bdim" },
    OpenShape { root: PitchClass::C, quality: ChordQuality::Aug, frets: [None, Some(3), Some(2), Some(1), Some(1), None], fingers: [None, Some(4), Some(3), Some(1), Some(2), None], label: "Caug Open" },
    OpenShape { root: PitchClass::E, quality: ChordQuality::Min7b5, frets: [Some(0), Some(1), Some(0), Some(0), None, None], fingers: [None, Some(1), None, None, None, None], label: "Open Em7b5" },
];

fn make_barre_e(root: PitchClass, quality: ChordQuality, base_fret: u8) -> Option<ChordVoicing> {
    let (offsets, fingers, barre_to): ([Option<u8>; 6], [Option<u8>; 6], usize) = match quality {
        ChordQuality::Major => ([Some(0), Some(2), Some(2), Some(1), Some(0), Some(0)], [Some(1), Some(3), Some(4), Some(2), Some(1), Some(1)], 5),
        ChordQuality::Minor => ([Some(0), Some(2), Some(2), Some(0), Some(0), Some(0)], [Some(1), Some(3), Some(4), Some(1), Some(1), Some(1)], 5),
        ChordQuality::Dom7 => ([Some(0), Some(2), Some(0), Some(1), Some(0), Some(0)], [Some(1), Some(3), Some(1), Some(2), Some(1), Some(1)], 5),
        ChordQuality::Maj7 => ([Some(0), None, Some(1), Some(1), Some(0), None], [Some(1), None, Some(3), Some(4), Some(2), None], 4),
        ChordQuality::Min7 => ([Some(0), Some(2), Some(0), Some(0), Some(0), Some(0)], [Some(1), Some(3), Some(1), Some(1), Some(1), Some(1)], 5),
        ChordQuality::Power5 => ([Some(0), Some(2), Some(2), None, None, None], [Some(1), Some(3), Some(4), None, None, None], 0),
        ChordQuality::Sus4 => ([Some(0), Some(2), Some(2), Some(2), Some(0), Some(0)], [Some(1), Some(2), Some(3), Some(4), Some(1), Some(1)], 5),
        ChordQuality::Min7b5 => ([Some(0), None, Some(0), Some(0), None, None], [Some(1), None, Some(2), Some(3), None, None], 3),
        ChordQuality::Dim => ([Some(0), Some(1), Some(2), Some(0), None, None], [Some(1), Some(2), Some(4), Some(1), None, None], 3),
        ChordQuality::Aug => ([Some(0), Some(3), Some(2), Some(1), Some(1), None], [Some(1), Some(4), Some(3), Some(1), Some(2), None], 4),
        _ => return None,
    };

    let frets = offsets.map(|o| o.map(|d| base_fret + d));
    let barre = if base_fret > 0 && barre_to > 0 {
        Some(BarreInfo {
            fret: base_fret,
            from_string: 0,
            to_string: barre_to,
            finger: 1,
        })
    } else {
        None
    };

    Some(ChordVoicing {
        name: quality.format_chord(root),
        root,
        quality,
        frets,
        fingers,
        barre,
        position_label: format!("E-Shape · Fr {}", base_fret),
    })
}

fn make_barre_a(root: PitchClass, quality: ChordQuality, base_fret: u8) -> Option<ChordVoicing> {
    let (offsets, fingers, barre_to): ([Option<u8>; 6], [Option<u8>; 6], usize) = match quality {
        ChordQuality::Major => ([None, Some(0), Some(2), Some(2), Some(2), Some(0)], [None, Some(1), Some(3), Some(3), Some(3), Some(1)], 5),
        ChordQuality::Minor => ([None, Some(0), Some(2), Some(2), Some(1), Some(0)], [None, Some(1), Some(3), Some(4), Some(2), Some(1)], 5),
        ChordQuality::Dom7 => ([None, Some(0), Some(2), Some(0), Some(2), Some(0)], [None, Some(1), Some(3), Some(1), Some(4), Some(1)], 5),
        ChordQuality::Maj7 => ([None, Some(0), Some(2), Some(1), Some(2), Some(0)], [None, Some(1), Some(3), Some(2), Some(4), Some(1)], 5),
        ChordQuality::Min7 => ([None, Some(0), Some(2), Some(0), Some(1), Some(0)], [None, Some(1), Some(3), Some(1), Some(2), Some(1)], 5),
        ChordQuality::Power5 => ([None, Some(0), Some(2), Some(2), None, None], [None, Some(1), Some(3), Some(4), None, None], 1),
        ChordQuality::Sus2 => ([None, Some(0), Some(2), Some(2), Some(0), Some(0)], [None, Some(1), Some(3), Some(4), Some(1), Some(1)], 5),
        ChordQuality::Sus4 => ([None, Some(0), Some(2), Some(2), Some(3), Some(0)], [None, Some(1), Some(2), Some(3), Some(4), Some(1)], 5),
        ChordQuality::Add9 => ([None, Some(0), Some(2), Some(4), Some(2), Some(0)], [None, Some(1), Some(2), Some(4), Some(3), Some(1)], 5),
        ChordQuality::Dim => ([None, Some(0), Some(1), Some(2), Some(1), None], [None, Some(1), Some(2), Some(4), Some(3), None], 1),
        ChordQuality::Min7b5 => ([None, Some(0), Some(1), Some(0), Some(1), None], [None, Some(1), Some(3), Some(2), Some(4), None], 1),
        ChordQuality::Aug => ([None, Some(0), Some(3), Some(2), Some(2), None], [None, Some(1), Some(4), Some(2), Some(3), None], 1),
    };

    let frets = offsets.map(|o| o.map(|d| base_fret + d));
    let barre = if base_fret > 0 && barre_to > 1 {
        Some(BarreInfo {
            fret: base_fret,
            from_string: 1,
            to_string: barre_to,
            finger: 1,
        })
    } else {
        None
    };

    Some(ChordVoicing {
        name: quality.format_chord(root),
        root,
        quality,
        frets,
        fingers,
        barre,
        position_label: format!("A-Shape · Fr {}", base_fret),
    })
}

fn make_upper_triad(root: PitchClass, quality: ChordQuality) -> Option<ChordVoicing> {
    // Movable top-3 / top-4 voicing anchored on string 4 (D string, index 2)
    let base_fret = PitchClass::D.interval_to(root);
    let base = if base_fret == 0 { 12 } else { base_fret };
    let offsets = match quality {
        ChordQuality::Major => [None, None, Some(0), Some(2), Some(3), Some(2)],
        ChordQuality::Minor => [None, None, Some(0), Some(2), Some(3), Some(1)],
        ChordQuality::Dom7 => [None, None, Some(0), Some(2), Some(1), Some(2)],
        ChordQuality::Maj7 => [None, None, Some(0), Some(2), Some(2), Some(2)],
        ChordQuality::Min7 => [None, None, Some(0), Some(2), Some(1), Some(1)],
        ChordQuality::Sus2 => [None, None, Some(0), Some(2), Some(3), Some(0)],
        ChordQuality::Sus4 => [None, None, Some(0), Some(2), Some(3), Some(3)],
        ChordQuality::Dim => [None, None, Some(0), Some(1), Some(3), Some(1)],
        ChordQuality::Aug => [None, None, Some(0), Some(2), Some(3), Some(3)],
        _ => return None,
    };
    let frets = offsets.map(|o| o.map(|d| base + d));
    if frets.iter().filter_map(|&f| f).max().unwrap_or(0) > 20 {
        return None;
    }
    Some(ChordVoicing {
        name: quality.format_chord(root),
        root,
        quality,
        frets,
        fingers: [None, None, Some(1), Some(2), Some(4), Some(3)],
        barre: None,
        position_label: format!("D-Shape · Fr {}", base),
    })
}

/// Returns multiple playable voicings for `(root, quality)` adapted for the given tuning.
/// For alternate tunings, Drop D power chords adapt automatically on the low D string.
pub fn chord_voicings(root: PitchClass, quality: ChordQuality, tuning_id: TuningId) -> Vec<ChordVoicing> {
    let mut voicings = Vec::new();

    if tuning_id == TuningId::DropD && quality == ChordQuality::Power5 {
        let fret = PitchClass::D.interval_to(root);
        let fret_disp = if fret > 12 { fret - 12 } else { fret };
        voicings.push(ChordVoicing {
            name: quality.format_chord(root),
            root,
            quality,
            frets: [Some(fret_disp), Some(fret_disp), Some(fret_disp), None, None, None],
            fingers: [Some(1), Some(1), Some(1), None, None, None],
            barre: if fret_disp > 0 {
                Some(BarreInfo { fret: fret_disp, from_string: 0, to_string: 2, finger: 1 })
            } else {
                None
            },
            position_label: format!("Drop-D 1-Finger · Fr {}", fret_disp),
        });
    }

    // Standard-shape open voicings
    for shape in OPEN_SHAPES {
        if shape.root == root && shape.quality == quality {
            voicings.push(ChordVoicing {
                name: quality.format_chord(root),
                root,
                quality,
                frets: shape.frets,
                fingers: shape.fingers,
                barre: None,
                position_label: shape.label.to_string(),
            });
        }
    }

    // Movable E-shape barre
    let e_fret = PitchClass::E.interval_to(root);
    let e_fret_opt = if e_fret == 0 { 12 } else { e_fret };
    if let Some(v) = make_barre_e(root, quality, e_fret_opt) {
        if !voicings.iter().any(|existing| existing.frets == v.frets) {
            voicings.push(v);
        }
    }

    // Movable A-shape barre
    let a_fret = PitchClass::A.interval_to(root);
    let a_fret_opt = if a_fret == 0 { 12 } else { a_fret };
    if let Some(v) = make_barre_a(root, quality, a_fret_opt) {
        if !voicings.iter().any(|existing| existing.frets == v.frets) {
            voicings.push(v);
        }
    }

    // Upper D-shape voicing
    if let Some(v) = make_upper_triad(root, quality) {
        if !voicings.iter().any(|existing| existing.frets == v.frets) {
            voicings.push(v);
        }
    }

    voicings
}

/// Curated progression/trainer chord count check (38 open + movable shapes across all 12 roots).
pub fn open_shape_count() -> usize {
    OPEN_SHAPES.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_library_has_36_plus_shapes() {
        assert!(open_shape_count() >= 36);
    }

    #[test]
    fn all_roots_and_qualities_produce_voicings() {
        for root in PitchClass::ALL {
            for quality in ChordQuality::ALL {
                let vs = chord_voicings(root, quality, TuningId::StandardE);
                assert!(!vs.is_empty(), "Missing voicing for {}{}", root.name_sharp(), quality.suffix());
            }
        }
    }

    #[test]
    fn parse_chord_symbols() {
        assert_eq!(parse_chord_symbol("Em"), Some((PitchClass::E, ChordQuality::Minor)));
        assert_eq!(parse_chord_symbol("Cmaj7"), Some((PitchClass::C, ChordQuality::Maj7)));
        assert_eq!(parse_chord_symbol("F#m7b5"), Some((PitchClass::Fs, ChordQuality::Min7b5)));
        assert_eq!(parse_chord_symbol("Bb7"), Some((PitchClass::As, ChordQuality::Dom7)));
        assert_eq!(parse_chord_symbol("G/B"), Some((PitchClass::G, ChordQuality::Major)));
    }
}

use serde::{Deserialize, Serialize};

use crate::theory::{PitchClass, Tuning};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ScaleKind {
    #[default]
    MinorPentatonic,
    MajorPentatonic,
    Major,
    NaturalMinor,
    Blues,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    HarmonicMinor,
    MelodicMinor,
    PhrygianDominant,
    WholeTone,
    DiminishedHW,
}

impl ScaleKind {
    pub const ALL: [ScaleKind; 14] = [
        ScaleKind::Major,
        ScaleKind::NaturalMinor,
        ScaleKind::MinorPentatonic,
        ScaleKind::MajorPentatonic,
        ScaleKind::Blues,
        ScaleKind::Dorian,
        ScaleKind::Phrygian,
        ScaleKind::Lydian,
        ScaleKind::Mixolydian,
        ScaleKind::HarmonicMinor,
        ScaleKind::MelodicMinor,
        ScaleKind::PhrygianDominant,
        ScaleKind::WholeTone,
        ScaleKind::DiminishedHW,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ScaleKind::Major => "Major (Ionian)",
            ScaleKind::NaturalMinor => "Natural Minor (Aeolian)",
            ScaleKind::MinorPentatonic => "Minor Pentatonic",
            ScaleKind::MajorPentatonic => "Major Pentatonic",
            ScaleKind::Blues => "Blues (Minor)",
            ScaleKind::Dorian => "Dorian",
            ScaleKind::Phrygian => "Phrygian",
            ScaleKind::Lydian => "Lydian",
            ScaleKind::Mixolydian => "Mixolydian",
            ScaleKind::HarmonicMinor => "Harmonic Minor",
            ScaleKind::MelodicMinor => "Melodic Minor",
            ScaleKind::PhrygianDominant => "Phrygian Dominant",
            ScaleKind::WholeTone => "Whole Tone",
            ScaleKind::DiminishedHW => "Diminished (H-W)",
        }
    }

    pub fn formula(self) -> &'static str {
        match self {
            ScaleKind::Major => "R · 2 · 3 · 4 · 5 · 6 · 7",
            ScaleKind::NaturalMinor => "R · 2 · b3 · 4 · 5 · b6 · b7",
            ScaleKind::MinorPentatonic => "R · b3 · 4 · 5 · b7",
            ScaleKind::MajorPentatonic => "R · 2 · 3 · 5 · 6",
            ScaleKind::Blues => "R · b3 · 4 · b5 · 5 · b7",
            ScaleKind::Dorian => "R · 2 · b3 · 4 · 5 · 6 · b7",
            ScaleKind::Phrygian => "R · b2 · b3 · 4 · 5 · b6 · b7",
            ScaleKind::Lydian => "R · 2 · 3 · #4 · 5 · 6 · 7",
            ScaleKind::Mixolydian => "R · 2 · 3 · 4 · 5 · 6 · b7",
            ScaleKind::HarmonicMinor => "R · 2 · b3 · 4 · 5 · b6 · 7",
            ScaleKind::MelodicMinor => "R · 2 · b3 · 4 · 5 · 6 · 7",
            ScaleKind::PhrygianDominant => "R · b2 · 3 · 4 · 5 · b6 · b7",
            ScaleKind::WholeTone => "R · 2 · 3 · #4 · #5 · b7",
            ScaleKind::DiminishedHW => "R · b2 · b3 · 3 · b5 · 5 · 6 · b7",
        }
    }

    pub fn intervals(self) -> &'static [u8] {
        match self {
            ScaleKind::Major => &[0, 2, 4, 5, 7, 9, 11],
            ScaleKind::NaturalMinor => &[0, 2, 3, 5, 7, 8, 10],
            ScaleKind::MinorPentatonic => &[0, 3, 5, 7, 10],
            ScaleKind::MajorPentatonic => &[0, 2, 4, 7, 9],
            ScaleKind::Blues => &[0, 3, 5, 6, 7, 10],
            ScaleKind::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            ScaleKind::Phrygian => &[0, 1, 3, 5, 7, 8, 10],
            ScaleKind::Lydian => &[0, 2, 4, 6, 7, 9, 11],
            ScaleKind::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
            ScaleKind::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            ScaleKind::MelodicMinor => &[0, 2, 3, 5, 7, 9, 11],
            ScaleKind::PhrygianDominant => &[0, 1, 4, 5, 7, 8, 10],
            ScaleKind::WholeTone => &[0, 2, 4, 6, 8, 10],
            ScaleKind::DiminishedHW => &[0, 1, 3, 4, 6, 7, 9, 10],
        }
    }

    pub fn contains_interval(self, semitones: u8) -> bool {
        self.intervals().contains(&(semitones % 12))
    }

    pub fn pitch_classes(self, root: PitchClass) -> Vec<PitchClass> {
        self.intervals()
            .iter()
            .map(|&iv| root.transpose(iv as i32))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum CagedShape {
    #[default]
    All,
    C,
    A,
    G,
    E,
    D,
}

impl CagedShape {
    pub const ALL: [CagedShape; 6] = [
        CagedShape::All,
        CagedShape::C,
        CagedShape::A,
        CagedShape::G,
        CagedShape::E,
        CagedShape::D,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CagedShape::All => "ALL",
            CagedShape::C => "C",
            CagedShape::A => "A",
            CagedShape::G => "G",
            CagedShape::E => "E",
            CagedShape::D => "D",
        }
    }

    /// Computes a playable 4-5 fret window `(min_fret, max_fret)` for a given root pitch class.
    /// Anchored to the standard C-A-G-E-D major chord shapes relative to each root.
    pub fn fret_window(self, root: PitchClass) -> Option<(u8, u8)> {
        if self == CagedShape::All {
            return None;
        }
        let base_c = PitchClass::C.interval_to(root);
        let start = match self {
            CagedShape::C => base_c,
            CagedShape::A => (base_c + 3) % 12,
            CagedShape::G => (base_c + 5) % 12,
            CagedShape::E => (base_c + 8) % 12,
            CagedShape::D => (base_c + 10) % 12,
            CagedShape::All => 0,
        };
        let mut min_fret = start;
        let span = match self {
            CagedShape::G | CagedShape::D => 4,
            _ => 4,
        };
        // Wrap low E/C windows comfortably if near nut, otherwise shift up an octave if clipped
        if min_fret > 19 {
            min_fret -= 12;
        }
        let max_fret = (min_fret + span).min(24);
        Some((min_fret, max_fret))
    }

    /// Returns secondary octave window if it fits within 24 frets.
    pub fn fret_windows(self, root: PitchClass) -> Vec<(u8, u8)> {
        let Some((min_f, max_f)) = self.fret_window(root) else {
            return Vec::new();
        };
        let mut out = vec![(min_f, max_f)];
        if min_f + 12 <= 20 {
            out.push((min_f + 12, (max_f + 12).min(24)));
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum TriadSet {
    #[default]
    Strings321,
    Strings432,
    Strings543,
    Strings654,
}

impl TriadSet {
    pub const ALL: [TriadSet; 4] = [
        TriadSet::Strings654,
        TriadSet::Strings543,
        TriadSet::Strings432,
        TriadSet::Strings321,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TriadSet::Strings654 => "6-5-4 (E-A-D)",
            TriadSet::Strings543 => "5-4-3 (A-D-G)",
            TriadSet::Strings432 => "4-3-2 (D-G-B)",
            TriadSet::Strings321 => "3-2-1 (G-B-e)",
        }
    }

    /// String indices (0 = low E .. 5 = high e)
    pub fn strings(self) -> [usize; 3] {
        match self {
            TriadSet::Strings654 => [0, 1, 2],
            TriadSet::Strings543 => [1, 2, 3],
            TriadSet::Strings432 => [2, 3, 4],
            TriadSet::Strings321 => [3, 4, 5],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum TriadQuality {
    #[default]
    Major,
    Minor,
    Dim,
    Aug,
}

impl TriadQuality {
    pub const ALL: [TriadQuality; 4] = [
        TriadQuality::Major,
        TriadQuality::Minor,
        TriadQuality::Dim,
        TriadQuality::Aug,
    ];

    pub fn name(self) -> &'static str {
        match self {
            TriadQuality::Major => "Major",
            TriadQuality::Minor => "Minor",
            TriadQuality::Dim => "Diminished",
            TriadQuality::Aug => "Augmented",
        }
    }

    pub fn intervals(self) -> [u8; 3] {
        match self {
            TriadQuality::Major => [0, 4, 7],
            TriadQuality::Minor => [0, 3, 7],
            TriadQuality::Dim => [0, 3, 6],
            TriadQuality::Aug => [0, 4, 8],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriadPosition {
    pub string_idx: usize,
    pub fret: u8,
    pub interval: u8,
}

/// Computes all close-voiced triad inversions across the selected 3 adjacent strings.
pub fn triad_positions(
    root: PitchClass,
    quality: TriadQuality,
    set: TriadSet,
    tuning: &Tuning,
    max_fret: u8,
) -> Vec<TriadPosition> {
    let strings = set.strings();
    let intervals = quality.intervals();
    let pcs = intervals.map(|iv| root.transpose(iv as i32));
    let mut out = Vec::new();

    // Generate all 3-string close-voiced combinations with fret span <= 4
    let perms: [[usize; 3]; 3] = [[0, 1, 2], [1, 2, 0], [2, 0, 1]];
    for perm in perms {
        let bass_pc = pcs[perm[0]];
        for f0 in 0..=max_fret {
            if tuning.pitch_class_at(strings[0], f0) != bass_pc {
                continue;
            }
            let mid_pc = pcs[perm[1]];
            let top_pc = pcs[perm[2]];
            let mut best_mid = None;
            let mut best_top = None;
            for f1 in f0.saturating_sub(3)..=(f0 + 3).min(max_fret) {
                if tuning.pitch_class_at(strings[1], f1) == mid_pc {
                    best_mid = Some(f1);
                    break;
                }
            }
            for f2 in f0.saturating_sub(3)..=(f0 + 3).min(max_fret) {
                if tuning.pitch_class_at(strings[2], f2) == top_pc {
                    best_top = Some(f2);
                    break;
                }
            }
            if let (Some(f1), Some(f2)) = (best_mid, best_top) {
                let lo = f0.min(f1).min(f2);
                let hi = f0.max(f1).max(f2);
                if hi - lo <= 4 {
                    let entries = [
                        (strings[0], f0, intervals[perm[0]]),
                        (strings[1], f1, intervals[perm[1]]),
                        (strings[2], f2, intervals[perm[2]]),
                    ];
                    for (s, f, iv) in entries {
                        if !out.iter().any(|p: &TriadPosition| p.string_idx == s && p.fret == f) {
                            out.push(TriadPosition { string_idx: s, fret: f, interval: iv });
                        }
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theory::TuningId;

    #[test]
    fn scale_intervals_valid() {
        assert_eq!(ScaleKind::ALL.len(), 14);
        for scale in ScaleKind::ALL {
            assert_eq!(scale.intervals()[0], 0);
            assert!(scale.intervals().len() >= 5);
        }
    }

    #[test]
    fn caged_windows_valid() {
        for shape in CagedShape::ALL {
            if shape == CagedShape::All {
                assert_eq!(shape.fret_window(PitchClass::C), None);
            } else {
                let (lo, hi) = shape.fret_window(PitchClass::A).unwrap();
                assert!(lo < hi && hi <= 24);
            }
        }
    }

    #[test]
    fn triads_populated() {
        let std_e = TuningId::StandardE.tuning();
        let positions = triad_positions(PitchClass::C, TriadQuality::Major, TriadSet::Strings321, &std_e, 15);
        assert!(positions.len() >= 6);
    }
}

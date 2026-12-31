use serde::{Deserialize, Serialize};

/// Total number of strings on supported guitars.
/// Consistent convention everywhere in FRETGRID:
/// - index 0 = String 6 (lowest pitch / thickest string, e.g. Low E2)
/// - index 5 = String 1 (highest pitch / thinnest string, e.g. High E4)
pub const NUM_STRINGS: usize = 6;
pub const MAX_FRET: u8 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum PitchClass {
    C = 0,
    Cs = 1,
    D = 2,
    Ds = 3,
    E = 4,
    F = 5,
    Fs = 6,
    G = 7,
    Gs = 8,
    A = 9,
    As = 10,
    B = 11,
}

impl PitchClass {
    pub const ALL: [PitchClass; 12] = [
        PitchClass::C,
        PitchClass::Cs,
        PitchClass::D,
        PitchClass::Ds,
        PitchClass::E,
        PitchClass::F,
        PitchClass::Fs,
        PitchClass::G,
        PitchClass::Gs,
        PitchClass::A,
        PitchClass::As,
        PitchClass::B,
    ];

    pub fn from_index(idx: i32) -> Self {
        match idx.rem_euclid(12) {
            0 => PitchClass::C,
            1 => PitchClass::Cs,
            2 => PitchClass::D,
            3 => PitchClass::Ds,
            4 => PitchClass::E,
            5 => PitchClass::F,
            6 => PitchClass::Fs,
            7 => PitchClass::G,
            8 => PitchClass::Gs,
            9 => PitchClass::A,
            10 => PitchClass::As,
            _ => PitchClass::B,
        }
    }

    pub fn from_midi(midi: u8) -> Self {
        Self::from_index(midi as i32)
    }

    pub fn index(self) -> usize {
        self as u8 as usize
    }

    pub fn transpose(self, semitones: i32) -> Self {
        Self::from_index(self as i32 + semitones)
    }

    pub fn interval_to(self, target: PitchClass) -> u8 {
        ((target as i32 - self as i32).rem_euclid(12)) as u8
    }

    pub fn name_sharp(self) -> &'static str {
        match self {
            PitchClass::C => "C",
            PitchClass::Cs => "C#",
            PitchClass::D => "D",
            PitchClass::Ds => "D#",
            PitchClass::E => "E",
            PitchClass::F => "F",
            PitchClass::Fs => "F#",
            PitchClass::G => "G",
            PitchClass::Gs => "G#",
            PitchClass::A => "A",
            PitchClass::As => "A#",
            PitchClass::B => "B",
        }
    }

    pub fn name_flat(self) -> &'static str {
        match self {
            PitchClass::C => "C",
            PitchClass::Cs => "Db",
            PitchClass::D => "D",
            PitchClass::Ds => "Eb",
            PitchClass::E => "E",
            PitchClass::F => "F",
            PitchClass::Fs => "Gb",
            PitchClass::G => "G",
            PitchClass::Gs => "Ab",
            PitchClass::A => "A",
            PitchClass::As => "Bb",
            PitchClass::B => "B",
        }
    }

    pub fn parse_root(input: &str) -> Option<(Self, usize)> {
        let s = input.trim_start();
        let offset = input.len() - s.len();
        let mut chars = s.chars();
        let letter = chars.next()?;
        let base = match letter {
            'C' | 'c' => 0,
            'D' | 'd' => 2,
            'E' | 'e' => 4,
            'F' | 'f' => 5,
            'G' | 'g' => 7,
            'A' | 'a' => 9,
            'B' | 'b' => 11,
            _ => return None,
        };
        let mut consumed = letter.len_utf8();
        let mut alter = 0;
        if let Some(acc) = chars.next() {
            match acc {
                '#' | '♯' => {
                    alter = 1;
                    consumed += acc.len_utf8();
                }
                'b' | '♭' => {
                    alter = -1;
                    consumed += acc.len_utf8();
                }
                _ => {}
            }
        }
        Some((Self::from_index(base + alter), offset + consumed))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Interval {
    pub semitones: u8,
    pub short: &'static str,
    pub name: &'static str,
}

pub const INTERVALS: [Interval; 12] = [
    Interval { semitones: 0, short: "R", name: "Unison / Root" },
    Interval { semitones: 1, short: "b2", name: "Minor 2nd" },
    Interval { semitones: 2, short: "2", name: "Major 2nd" },
    Interval { semitones: 3, short: "b3", name: "Minor 3rd" },
    Interval { semitones: 4, short: "3", name: "Major 3rd" },
    Interval { semitones: 5, short: "4", name: "Perfect 4th" },
    Interval { semitones: 6, short: "b5", name: "Tritone" },
    Interval { semitones: 7, short: "5", name: "Perfect 5th" },
    Interval { semitones: 8, short: "b6", name: "Minor 6th" },
    Interval { semitones: 9, short: "6", name: "Major 6th" },
    Interval { semitones: 10, short: "b7", name: "Minor 7th" },
    Interval { semitones: 11, short: "7", name: "Major 7th" },
];

impl Interval {
    pub fn from_semitones(semitones: u8) -> Self {
        INTERVALS[(semitones as usize) % 12]
    }
}

pub fn midi_to_freq(midi: f32, a4_hz: f32) -> f32 {
    a4_hz * 2.0_f32.powf((midi - 69.0) / 12.0)
}

/// Converts a frequency in Hz to `(nearest_midi_note, signed_cents_in_minus50_to_50)`.
pub fn freq_to_midi_cents(freq_hz: f32, a4_hz: f32) -> (u8, f32) {
    if freq_hz <= 0.0 || a4_hz <= 0.0 {
        return (0, 0.0);
    }
    let exact = 69.0 + 12.0 * (freq_hz / a4_hz).log2();
    let nearest = exact.round().clamp(0.0, 127.0);
    let cents = (exact - nearest) * 100.0;
    (nearest as u8, cents)
}

pub fn midi_to_note_label(midi: u8) -> String {
    let pc = PitchClass::from_midi(midi);
    let octave = (midi as i32 / 12) - 1;
    format!("{}{}", pc.name_sharp(), octave)
}

pub fn midi_octave(midi: u8) -> i32 {
    (midi as i32 / 12) - 1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum TuningId {
    #[default]
    StandardE,
    DropD,
    EbStandard,
    OpenG,
    Dadgad,
}

impl TuningId {
    pub const ALL: [TuningId; 5] = [
        TuningId::StandardE,
        TuningId::DropD,
        TuningId::EbStandard,
        TuningId::OpenG,
        TuningId::Dadgad,
    ];

    pub fn tuning(self) -> Tuning {
        match self {
            TuningId::StandardE => Tuning {
                id: self,
                name: "Standard E",
                short_name: "STD E",
                // E2 A2 D3 G3 B3 E4
                open_midi: [40, 45, 50, 55, 59, 64],
                use_flats: false,
            },
            TuningId::DropD => Tuning {
                id: self,
                name: "Drop D",
                short_name: "DROP D",
                // D2 A2 D3 G3 B3 E4
                open_midi: [38, 45, 50, 55, 59, 64],
                use_flats: false,
            },
            TuningId::EbStandard => Tuning {
                id: self,
                name: "Eb Half-Step",
                short_name: "Eb STD",
                // Eb2 Ab2 Db3 Gb3 Bb3 Eb4
                open_midi: [39, 44, 49, 54, 58, 63],
                use_flats: true,
            },
            TuningId::OpenG => Tuning {
                id: self,
                name: "Open G",
                short_name: "OPEN G",
                // D2 G2 D3 G3 B3 D4
                open_midi: [38, 43, 50, 55, 59, 62],
                use_flats: false,
            },
            TuningId::Dadgad => Tuning {
                id: self,
                name: "DADGAD",
                short_name: "DADGAD",
                // D2 A2 D3 G3 A3 D4
                open_midi: [38, 45, 50, 55, 57, 62],
                use_flats: false,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tuning {
    pub id: TuningId,
    pub name: &'static str,
    pub short_name: &'static str,
    /// Open string MIDI numbers: index 0 = string 6 (low), index 5 = string 1 (high).
    pub open_midi: [u8; NUM_STRINGS],
    pub use_flats: bool,
}

impl Tuning {
    pub fn midi_at(&self, string_idx: usize, fret: u8) -> u8 {
        self.open_midi[string_idx.min(NUM_STRINGS - 1)].saturating_add(fret)
    }

    pub fn pitch_class_at(&self, string_idx: usize, fret: u8) -> PitchClass {
        PitchClass::from_midi(self.midi_at(string_idx, fret))
    }

    pub fn string_label(&self, string_idx: usize) -> String {
        let midi = self.open_midi[string_idx.min(NUM_STRINGS - 1)];
        let pc = PitchClass::from_midi(midi);
        let name = if self.use_flats { pc.name_flat() } else { pc.name_sharp() };
        format!("{}{}", name, midi_octave(midi))
    }

    pub fn string_number(string_idx: usize) -> u8 {
        (NUM_STRINGS - string_idx.min(NUM_STRINGS - 1)) as u8
    }

    /// Returns all `(string_idx, fret)` positions for an exact MIDI note within `0..=max_fret`.
    pub fn positions_for_midi(&self, midi: u8, max_fret: u8) -> Vec<(usize, u8)> {
        let mut out = Vec::new();
        for (s, &open) in self.open_midi.iter().enumerate() {
            if midi >= open {
                let fret = midi - open;
                if fret <= max_fret {
                    out.push((s, fret));
                }
            }
        }
        out
    }

    /// Returns all `(string_idx, fret)` positions for a pitch class within `0..=max_fret`.
    pub fn positions_for_pitch_class(&self, pc: PitchClass, max_fret: u8) -> Vec<(usize, u8)> {
        let mut out = Vec::new();
        for s in 0..NUM_STRINGS {
            for f in 0..=max_fret {
                if self.pitch_class_at(s, f) == pc {
                    out.push((s, f));
                }
            }
        }
        out
    }

    /// Returns `(string_idx, cents_from_open)` for the closest open string to `freq_hz`.
    pub fn nearest_open_string(&self, freq_hz: f32, a4_hz: f32) -> (usize, f32) {
        let mut best_idx = 0;
        let mut best_abs = f32::INFINITY;
        let mut best_cents = 0.0;
        for (i, &open_midi) in self.open_midi.iter().enumerate() {
            let target = midi_to_freq(open_midi as f32, a4_hz);
            let cents = 1200.0 * (freq_hz / target).log2();
            if cents.abs() < best_abs {
                best_abs = cents.abs();
                best_idx = i;
                best_cents = cents;
            }
        }
        (best_idx, best_cents)
    }

    /// Best visual fretboard location for a detected MIDI note (prefers lower playable fret <= 15).
    pub fn preferred_position_for_midi(&self, midi: u8, max_fret: u8) -> Option<(usize, u8)> {
        let positions = self.positions_for_midi(midi, max_fret);
        if positions.is_empty() {
            return None;
        }
        positions.into_iter().min_by_key(|&(s, f)| {
            let fret_penalty = if f <= 12 { f as i32 } else { (f as i32) + 8 };
            (fret_penalty, -(s as i32))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_freq_roundtrip() {
        let a4 = midi_to_freq(69.0, 440.0);
        assert!((a4 - 440.0).abs() < 1e-4);
        let (midi, cents) = freq_to_midi_cents(440.0, 440.0);
        assert_eq!(midi, 69);
        assert!(cents.abs() < 1e-3);

        let e2 = midi_to_freq(40.0, 440.0);
        assert!((e2 - 82.4069).abs() < 0.01);
        let (m, c) = freq_to_midi_cents(e2 * 2.0_f32.powf(12.0 / 1200.0), 440.0);
        assert_eq!(m, 40);
        assert!((c - 12.0).abs() < 0.1);
    }

    #[test]
    fn tuning_coordinates_consistent() {
        let std_e = TuningId::StandardE.tuning();
        assert_eq!(std_e.midi_at(0, 0), 40); // E2
        assert_eq!(std_e.midi_at(0, 5), 45); // A2
        assert_eq!(std_e.midi_at(5, 12), 76); // E5
        assert_eq!(Tuning::string_number(0), 6);
        assert_eq!(Tuning::string_number(5), 1);
        let positions = std_e.positions_for_midi(64, 24); // E4
        assert!(positions.contains(&(5, 0)));
        assert!(positions.contains(&(4, 5)));
        assert!(positions.contains(&(3, 9)));
        assert!(positions.contains(&(2, 14)));
        assert!(positions.contains(&(1, 19)));
        assert!(positions.contains(&(0, 24)));
    }

    #[test]
    fn pitch_class_parsing() {
        assert_eq!(PitchClass::parse_root("C#m7"), Some((PitchClass::Cs, 2)));
        assert_eq!(PitchClass::parse_root("Bb"), Some((PitchClass::As, 2)));
        assert_eq!(PitchClass::parse_root("Em"), Some((PitchClass::E, 1)));
        assert_eq!(PitchClass::parse_root("X"), None);
    }
}

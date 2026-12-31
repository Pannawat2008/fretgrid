use serde::{Deserialize, Serialize};

use crate::chords::{chord_voicings, parse_chord_symbol};
use crate::theory::{TuningId, NUM_STRINGS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Difficulty {
    Beginner,
    Intermediate,
    Advanced,
}

impl Difficulty {
    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Beginner => "BEGINNER",
            Difficulty::Intermediate => "INTERMEDIATE",
            Difficulty::Advanced => "ADVANCED",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TabStep {
    /// String index 0 = Low E (6), index 5 = High e (1).
    pub notes: [Option<u8>; NUM_STRINGS],
    pub beats: f32,
    pub chord_label: Option<String>,
    pub annotation: Option<String>,
}

impl TabStep {
    pub fn single(string_idx: usize, fret: u8, beats: f32, annotation: Option<&str>) -> Self {
        let mut notes = [None; NUM_STRINGS];
        notes[string_idx.min(NUM_STRINGS - 1)] = Some(fret);
        Self {
            notes,
            beats,
            chord_label: None,
            annotation: annotation.map(str::to_string),
        }
    }

    pub fn chord(notes: [Option<u8>; NUM_STRINGS], beats: f32, label: &str) -> Self {
        Self {
            notes,
            beats,
            chord_label: Some(label.to_string()),
            annotation: None,
        }
    }

    pub fn active_count(&self) -> usize {
        self.notes.iter().filter(|n| n.is_some()).count()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TabExercise {
    pub id: String,
    pub title: String,
    pub category: String,
    pub difficulty: Difficulty,
    pub bpm: u16,
    pub tuning: TuningId,
    pub steps: Vec<TabStep>,
    pub is_custom: bool,
}

/// Returns all 14 curated progressive riffs and practice exercises.
pub fn builtin_exercises() -> Vec<TabExercise> {
    vec![
        // 1. Open String Calibration
        TabExercise {
            id: "open-strings".into(),
            title: "Open String Calibration".into(),
            category: "Foundations".into(),
            difficulty: Difficulty::Beginner,
            bpm: 76,
            tuning: TuningId::StandardE,
            is_custom: false,
            steps: vec![
                TabStep::single(0, 0, 1.0, Some("E2")),
                TabStep::single(1, 0, 1.0, Some("A2")),
                TabStep::single(2, 0, 1.0, Some("D3")),
                TabStep::single(3, 0, 1.0, Some("G3")),
                TabStep::single(4, 0, 1.0, Some("B3")),
                TabStep::single(5, 0, 1.0, Some("E4")),
                TabStep::single(4, 0, 1.0, Some("B3")),
                TabStep::single(3, 0, 1.0, Some("G3")),
                TabStep::single(2, 0, 1.0, Some("D3")),
                TabStep::single(1, 0, 1.0, Some("A2")),
                TabStep::single(0, 0, 2.0, Some("E2")),
            ],
        },
        // 2. Em-G-D-C Campfire Strumming
        TabExercise {
            id: "campfire-em-g-d-c".into(),
            title: "Em · G · D · C Strumming".into(),
            category: "Chords".into(),
            difficulty: Difficulty::Beginner,
            bpm: 92,
            tuning: TuningId::StandardE,
            is_custom: false,
            steps: vec![
                TabStep::chord([Some(0), Some(2), Some(2), Some(0), Some(0), Some(0)], 2.0, "Em"),
                TabStep::chord([Some(0), Some(2), Some(2), Some(0), Some(0), Some(0)], 2.0, "Em"),
                TabStep::chord([Some(3), Some(2), Some(0), Some(0), Some(0), Some(3)], 2.0, "G"),
                TabStep::chord([Some(3), Some(2), Some(0), Some(0), Some(0), Some(3)], 2.0, "G"),
                TabStep::chord([None, None, Some(0), Some(2), Some(3), Some(2)], 2.0, "D"),
                TabStep::chord([None, None, Some(0), Some(2), Some(3), Some(2)], 2.0, "D"),
                TabStep::chord([None, Some(3), Some(2), Some(0), Some(1), Some(0)], 2.0, "C"),
                TabStep::chord([None, Some(3), Some(2), Some(0), Some(1), Some(0)], 2.0, "C"),
            ],
        },
        // 3. Spider Chromatic Warm-Up
        TabExercise {
            id: "spider-1234".into(),
            title: "Chromatic Spider 1-2-3-4".into(),
            category: "Technique".into(),
            difficulty: Difficulty::Beginner,
            bpm: 84,
            tuning: TuningId::StandardE,
            is_custom: false,
            steps: {
                let mut v = Vec::new();
                for s in 0..4 {
                    for f in 1..=4 {
                        v.push(TabStep::single(s, f, 0.5, None));
                    }
                }
                v
            },
        },
        // 4. A Minor Pentatonic Box 1
        TabExercise {
            id: "am-pent-box1".into(),
            title: "Am Pentatonic Box 1".into(),
            category: "Scales".into(),
            difficulty: Difficulty::Beginner,
            bpm: 96,
            tuning: TuningId::StandardE,
            is_custom: false,
            steps: vec![
                TabStep::single(0, 5, 0.5, Some("A")),
                TabStep::single(0, 8, 0.5, Some("C")),
                TabStep::single(1, 5, 0.5, Some("D")),
                TabStep::single(1, 7, 0.5, Some("E")),
                TabStep::single(2, 5, 0.5, Some("G")),
                TabStep::single(2, 7, 0.5, Some("A")),
                TabStep::single(3, 5, 0.5, Some("C")),
                TabStep::single(3, 7, 0.5, Some("D")),
                TabStep::single(4, 5, 0.5, Some("E")),
                TabStep::single(4, 8, 0.5, Some("G")),
                TabStep::single(5, 5, 0.5, Some("A")),
                TabStep::single(5, 8, 0.5, Some("C")),
                TabStep::single(5, 5, 0.5, Some("A")),
                TabStep::single(4, 8, 0.5, Some("G")),
                TabStep::single(4, 5, 0.5, Some("E")),
                TabStep::single(3, 7, 1.0, Some("D")),
            ],
        },
        // 5. E5-G5-A5-B5 Power Chord Drive
        TabExercise {
            id: "power-drive".into(),
            title: "Power Chord Drive (E5-G5-A5)".into(),
            category: "Rock".into(),
            difficulty: Difficulty::Beginner,
            bpm: 118,
            tuning: TuningId::StandardE,
            is_custom: false,
            steps: vec![
                TabStep::chord([Some(0), Some(2), Some(2), None, None, None], 1.0, "E5"),
                TabStep::chord([Some(0), Some(2), Some(2), None, None, None], 1.0, "E5"),
                TabStep::chord([Some(3), Some(5), Some(5), None, None, None], 1.0, "G5"),
                TabStep::chord([Some(3), Some(5), Some(5), None, None, None], 1.0, "G5"),
                TabStep::chord([Some(5), Some(7), Some(7), None, None, None], 1.0, "A5"),
                TabStep::chord([Some(5), Some(7), Some(7), None, None, None], 1.0, "A5"),
                TabStep::chord([Some(7), Some(9), Some(9), None, None, None], 2.0, "B5"),
            ],
        },
        // 6. 12-Bar Blues Shuffle in E
        TabExercise {
            id: "blues-shuffle-e".into(),
            title: "Blues Shuffle Groove in E".into(),
            category: "Blues".into(),
            difficulty: Difficulty::Intermediate,
            bpm: 112,
            tuning: TuningId::StandardE,
            is_custom: false,
            steps: vec![
                TabStep::chord([Some(0), Some(2), None, None, None, None], 1.0, "E5"),
                TabStep::chord([Some(0), Some(4), None, None, None, None], 1.0, "E6"),
                TabStep::chord([Some(0), Some(2), None, None, None, None], 1.0, "E5"),
                TabStep::chord([Some(0), Some(4), None, None, None, None], 1.0, "E6"),
                TabStep::chord([None, Some(0), Some(2), None, None, None], 1.0, "A5"),
                TabStep::chord([None, Some(0), Some(4), None, None, None], 1.0, "A6"),
                TabStep::chord([None, Some(0), Some(2), None, None, None], 1.0, "A5"),
                TabStep::chord([None, Some(0), Some(4), None, None, None], 1.0, "A6"),
                TabStep::chord([None, Some(2), Some(4), None, None, None], 1.0, "B5"),
                TabStep::chord([None, Some(2), Some(6), None, None, None], 1.0, "B6"),
                TabStep::chord([None, Some(0), Some(2), None, None, None], 1.0, "A5"),
                TabStep::chord([Some(0), Some(2), None, None, None, None], 2.0, "E5"),
            ],
        },
        // 7. Blues Turnaround in A
        TabExercise {
            id: "blues-turnaround-a".into(),
            title: "Blues Turnaround in A".into(),
            category: "Blues".into(),
            difficulty: Difficulty::Intermediate,
            bpm: 100,
            tuning: TuningId::StandardE,
            is_custom: false,
            steps: vec![
                TabStep::chord([None, None, None, Some(6), None, Some(5)], 1.0, "A"),
                TabStep::chord([None, None, None, Some(5), None, Some(5)], 1.0, "A7"),
                TabStep::chord([None, None, None, Some(4), None, Some(5)], 1.0, "D/F#"),
                TabStep::chord([None, None, None, Some(3), None, Some(5)], 1.0, "Fdim"),
                TabStep::chord([None, Some(0), Some(2), Some(0), Some(2), Some(0)], 1.0, "A7"),
                TabStep::single(1, 0, 0.5, Some("A")),
                TabStep::single(1, 1, 0.5, Some("Bb")),
                TabStep::single(1, 2, 0.5, Some("B")),
                TabStep::chord([Some(0), Some(2), Some(0), Some(1), Some(0), Some(0)], 1.5, "E7"),
            ],
        },
        // 8. C Major 3NPS Run
        TabExercise {
            id: "cmaj-3nps".into(),
            title: "C Major 3-Notes-Per-String".into(),
            category: "Scales".into(),
            difficulty: Difficulty::Intermediate,
            bpm: 104,
            tuning: TuningId::StandardE,
            is_custom: false,
            steps: vec![
                TabStep::single(0, 8, 0.5, Some("C")),
                TabStep::single(0, 10, 0.5, Some("D")),
                TabStep::single(0, 12, 0.5, Some("E")),
                TabStep::single(1, 8, 0.5, Some("F")),
                TabStep::single(1, 10, 0.5, Some("G")),
                TabStep::single(1, 12, 0.5, Some("A")),
                TabStep::single(2, 9, 0.5, Some("B")),
                TabStep::single(2, 10, 0.5, Some("C")),
                TabStep::single(2, 12, 0.5, Some("D")),
                TabStep::single(3, 9, 0.5, Some("E")),
                TabStep::single(3, 10, 0.5, Some("F")),
                TabStep::single(3, 12, 0.5, Some("G")),
            ],
        },
        // 9. D Dorian Funk Groove
        TabExercise {
            id: "d-dorian-funk".into(),
            title: "D Dorian Funk Riff".into(),
            category: "Funk".into(),
            difficulty: Difficulty::Intermediate,
            bpm: 108,
            tuning: TuningId::StandardE,
            is_custom: false,
            steps: vec![
                TabStep::single(2, 0, 0.5, Some("D")),
                TabStep::single(2, 3, 0.5, Some("F")),
                TabStep::single(2, 5, 0.5, Some("G")),
                TabStep::single(3, 2, 0.5, Some("A")),
                TabStep::single(3, 4, 0.5, Some("B")),
                TabStep::single(3, 5, 0.5, Some("C")),
                TabStep::single(4, 3, 0.5, Some("D")),
                TabStep::single(4, 5, 0.5, Some("E")),
                TabStep::single(4, 3, 0.5, Some("D")),
                TabStep::single(3, 4, 0.5, Some("B")),
                TabStep::single(3, 2, 0.5, Some("A")),
                TabStep::single(2, 0, 1.5, Some("D")),
            ],
        },
        // 10. Classic Rock Arpeggios Am-F-C-G
        TabExercise {
            id: "rock-arp-am-f-c-g".into(),
            title: "Arpeggio Cycle Am–F–C–G".into(),
            category: "Arpeggios".into(),
            difficulty: Difficulty::Intermediate,
            bpm: 94,
            tuning: TuningId::StandardE,
            is_custom: false,
            steps: vec![
                TabStep::single(1, 0, 0.5, Some("Am")),
                TabStep::single(2, 2, 0.5, None),
                TabStep::single(3, 2, 0.5, None),
                TabStep::single(4, 1, 0.5, None),
                TabStep::single(2, 3, 0.5, Some("F")),
                TabStep::single(3, 2, 0.5, None),
                TabStep::single(4, 1, 0.5, None),
                TabStep::single(5, 1, 0.5, None),
                TabStep::single(1, 3, 0.5, Some("C")),
                TabStep::single(2, 2, 0.5, None),
                TabStep::single(3, 0, 0.5, None),
                TabStep::single(4, 1, 0.5, None),
                TabStep::single(0, 3, 0.5, Some("G")),
                TabStep::single(1, 2, 0.5, None),
                TabStep::single(2, 0, 0.5, None),
                TabStep::single(5, 3, 1.0, None),
            ],
        },
        // 11. Drop D Heavy Riff
        TabExercise {
            id: "drop-d-heavy".into(),
            title: "Drop D Heavy Riff".into(),
            category: "Rock".into(),
            difficulty: Difficulty::Intermediate,
            bpm: 124,
            tuning: TuningId::DropD,
            is_custom: false,
            steps: vec![
                TabStep::chord([Some(0), Some(0), Some(0), None, None, None], 1.0, "D5"),
                TabStep::single(0, 0, 0.5, None),
                TabStep::chord([Some(3), Some(3), Some(3), None, None, None], 0.5, "F5"),
                TabStep::chord([Some(5), Some(5), Some(5), None, None, None], 1.0, "G5"),
                TabStep::chord([Some(0), Some(0), Some(0), None, None, None], 1.0, "D5"),
                TabStep::chord([Some(6), Some(6), Some(6), None, None, None], 0.5, "Ab5"),
                TabStep::chord([Some(5), Some(5), Some(5), None, None, None], 0.5, "G5"),
                TabStep::chord([Some(3), Some(3), Some(3), None, None, None], 1.0, "F5"),
                TabStep::chord([Some(0), Some(0), Some(0), None, None, None], 2.0, "D5"),
            ],
        },
        // 12. C Major Triad Inversions
        TabExercise {
            id: "c-triads-top3".into(),
            title: "C Major Triad Inversions (3-2-1)".into(),
            category: "Triads".into(),
            difficulty: Difficulty::Intermediate,
            bpm: 84,
            tuning: TuningId::StandardE,
            is_custom: false,
            steps: vec![
                TabStep::chord([None, None, None, Some(0), Some(1), Some(0)], 2.0, "C (2nd)"),
                TabStep::chord([None, None, None, Some(5), Some(5), Some(3)], 2.0, "C (Root)"),
                TabStep::chord([None, None, None, Some(9), Some(8), Some(8)], 2.0, "C (1st)"),
                TabStep::chord([None, None, None, Some(12), Some(13), Some(12)], 2.0, "C (2nd)"),
            ],
        },
        // 13. Jazz ii-V-I Voicings
        TabExercise {
            id: "jazz-ii-v-i".into(),
            title: "Jazz ii–V–I (Dm7–G7–Cmaj7)".into(),
            category: "Jazz".into(),
            difficulty: Difficulty::Advanced,
            bpm: 112,
            tuning: TuningId::StandardE,
            is_custom: false,
            steps: vec![
                TabStep::chord([None, Some(5), Some(7), Some(5), Some(6), Some(5)], 2.0, "Dm7"),
                TabStep::chord([None, Some(5), Some(7), Some(5), Some(6), Some(5)], 2.0, "Dm7"),
                TabStep::chord([Some(3), None, Some(3), Some(4), Some(3), None], 2.0, "G7"),
                TabStep::chord([Some(3), None, Some(3), Some(4), Some(3), None], 2.0, "G7"),
                TabStep::chord([None, Some(3), Some(5), Some(4), Some(5), Some(3)], 2.0, "Cmaj7"),
                TabStep::chord([None, Some(3), Some(5), Some(4), Some(5), Some(3)], 2.0, "Cmaj7"),
            ],
        },
        // 14. Am Arpeggio Etude
        TabExercise {
            id: "am-sweep-etude".into(),
            title: "Am Sweep / Alt Picking Etude".into(),
            category: "Lead".into(),
            difficulty: Difficulty::Advanced,
            bpm: 116,
            tuning: TuningId::StandardE,
            is_custom: false,
            steps: vec![
                TabStep::single(0, 5, 0.5, Some("A")),
                TabStep::single(0, 8, 0.5, Some("C")),
                TabStep::single(1, 7, 0.5, Some("E")),
                TabStep::single(2, 7, 0.5, Some("A")),
                TabStep::single(3, 5, 0.5, Some("C")),
                TabStep::single(4, 5, 0.5, Some("E")),
                TabStep::single(5, 5, 0.5, Some("A")),
                TabStep::single(5, 8, 0.5, Some("C")),
                TabStep::single(5, 5, 0.5, Some("A")),
                TabStep::single(4, 5, 0.5, Some("E")),
                TabStep::single(3, 5, 0.5, Some("C")),
                TabStep::single(2, 7, 0.5, Some("A")),
                TabStep::single(1, 7, 0.5, Some("E")),
                TabStep::single(0, 8, 0.5, Some("C")),
                TabStep::single(0, 5, 1.0, Some("A")),
            ],
        },
    ]
}

/// Parses a standard 6-line ASCII guitar tab (`e|...|` down to `E|...|`).
pub fn parse_ascii_tab(title: &str, bpm: u16, raw: &str) -> Result<TabExercise, String> {
    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    if lines.len() != 6 {
        return Err(format!(
            "ASCII tab must contain exactly 6 non-empty lines (high e down to low E); found {}.",
            lines.len()
        ));
    }

    // Strip optional string prefix (e.g. `e|`, `B|`, `G|`, `D|`, `A|`, `E|`)
    let mut rows: Vec<Vec<char>> = Vec::with_capacity(6);
    for (idx, line) in lines.iter().enumerate() {
        let stripped = if let Some(pos) = line.find('|') {
            if pos <= 2 {
                &line[pos + 1..]
            } else {
                line
            }
        } else {
            line
        };
        let chars: Vec<char> = stripped.chars().collect();
        if chars.is_empty() {
            return Err(format!("Line {} is empty after string label.", idx + 1));
        }
        rows.push(chars);
    }

    let max_len = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut steps = Vec::new();
    let mut col = 0usize;
    while col < max_len {
        let mut notes = [None; NUM_STRINGS];
        let mut advance = 1usize;
        let mut has_note = false;

        for (line_idx, row) in rows.iter().enumerate() {
            // Line 0 is high e (string_idx 5), line 5 is low E (string_idx 0)
            let string_idx = 5 - line_idx;
            let Some(&ch) = row.get(col) else {
                continue;
            };
            if ch.is_ascii_digit() {
                let mut val = (ch as u8) - b'0';
                if let Some(&next_ch) = row.get(col + 1) {
                    if next_ch.is_ascii_digit() {
                        val = val * 10 + ((next_ch as u8) - b'0');
                        advance = advance.max(2);
                    }
                }
                if val > 24 {
                    return Err(format!(
                        "Fret number {} on line {} col {} exceeds 24.",
                        val,
                        line_idx + 1,
                        col + 1
                    ));
                }
                notes[string_idx] = Some(val);
                has_note = true;
            } else if ch != '-' && ch != '|' && ch != ' ' && ch != 'x' && ch != 'X' {
                // Allow gentle technique chars like h, p, /, \, ~, b without aborting
                if !matches!(ch, 'h' | 'p' | '/' | '\\' | '~' | 'b' | 's' | 'v' | '.') {
                    return Err(format!(
                        "Unsupported character '{}' on line {} col {}.",
                        ch,
                        line_idx + 1,
                        col + 1
                    ));
                }
            }
        }

        if has_note {
            steps.push(TabStep {
                notes,
                beats: 1.0,
                chord_label: None,
                annotation: None,
            });
        }
        col += advance;
    }

    if steps.is_empty() {
        return Err("No fret numbers found in the ASCII tab.".into());
    }

    let clean_title = if title.trim().is_empty() {
        "Custom Tab"
    } else {
        title.trim()
    };

    Ok(TabExercise {
        id: format!("custom-tab-{}", slugify(clean_title)),
        title: clean_title.to_string(),
        category: "Custom".into(),
        difficulty: Difficulty::Intermediate,
        bpm: bpm.clamp(40, 220),
        tuning: TuningId::StandardE,
        steps,
        is_custom: true,
    })
}

/// Parses a bar/space separated chord progression like `Am | F | C | G` or `Em7 A7 Dm7 G7`.
pub fn parse_chord_progression(
    title: &str,
    bpm: u16,
    tuning: TuningId,
    raw: &str,
) -> Result<TabExercise, String> {
    let tokens: Vec<&str> = raw
        .split(['|', ',', '\n'])
        .flat_map(|chunk| chunk.split_whitespace())
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .collect();

    if tokens.is_empty() {
        return Err("Enter at least one chord symbol, e.g. Am | F | C | G.".into());
    }

    let mut steps = Vec::new();
    for tok in tokens {
        let Some((root, quality)) = parse_chord_symbol(tok) else {
            return Err(format!(
                "Could not recognize chord '{}'. Try symbols like C, Am, G7, Dm7, Cmaj7, E5.",
                tok
            ));
        };
        let voicings = chord_voicings(root, quality, tuning);
        let voicing = voicings
            .first()
            .ok_or_else(|| format!("No voicing available for '{}'.", tok))?;
        steps.push(TabStep::chord(voicing.frets, 2.0, &voicing.name));
    }

    let clean_title = if title.trim().is_empty() {
        "Custom Progression"
    } else {
        title.trim()
    };

    Ok(TabExercise {
        id: format!("custom-prog-{}", slugify(clean_title)),
        title: clean_title.to_string(),
        category: "Custom".into(),
        difficulty: Difficulty::Beginner,
        bpm: bpm.clamp(40, 220),
        tuning,
        steps,
        is_custom: true,
    })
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
    fn all_14_builtin_exercises_valid() {
        let exs = builtin_exercises();
        assert_eq!(exs.len(), 14);
        for ex in exs {
            assert!(!ex.steps.is_empty(), "Empty steps in {}", ex.title);
            for step in &ex.steps {
                assert!(step.active_count() > 0, "Silent step in {}", ex.title);
                for &f in step.notes.iter().flatten() {
                    assert!(f <= 24);
                }
            }
        }
    }

    #[test]
    fn ascii_tab_parser_handles_two_digit_frets_and_chords() {
        let raw = r#"
e|---0--12--|
B|---1--12--|
G|---0--12--|
D|---2------|
A|---3------|
E|----------|
"#;
        let ex = parse_ascii_tab("Test Riff", 100, raw).expect("parse should succeed");
        assert_eq!(ex.steps.len(), 2);
        // First step is C chord
        assert_eq!(ex.steps[0].notes, [None, Some(3), Some(2), Some(0), Some(1), Some(0)]);
        // Second step is 12th fret top-3 chord
        assert_eq!(ex.steps[1].notes, [None, None, None, Some(12), Some(12), Some(12)]);
    }

    #[test]
    fn chord_progression_parser_works_and_rejects_bad_input() {
        let ex = parse_chord_progression("Pop", 96, TuningId::StandardE, "Am | F | C | G").unwrap();
        assert_eq!(ex.steps.len(), 4);
        assert_eq!(ex.steps[0].chord_label.as_deref(), Some("Am"));
        assert!(parse_chord_progression("Bad", 90, TuningId::StandardE, "Am | Zz99").is_err());
        assert!(parse_ascii_tab("Short", 90, "e|--0--\nB|--1--").is_err());
    }
}

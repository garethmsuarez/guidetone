//! Keys: parsing what a chart's `key:` says, and estimating a key from chords.

use std::fmt;
use std::str::FromStr;

use thiserror::Error;

use super::family::Family;
use crate::chord::ChordSymbol;
use crate::pitch::{Letter, NoteName, PitchClass};

/// Major or minor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Mode {
    Major,
    Minor,
}

/// A key: a tonic and a mode. Displays as `G minor`, `Bb major`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    pub tonic: NoteName,
    pub mode: Mode,
}

/// A key that could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum KeyParseError {
    #[error("no key given")]
    Empty,
    #[error("a key starts with a note A–G")]
    ExpectedTonic,
    #[error("{0:?} is not major or minor")]
    UnknownMode(String),
}

/// Semitones above the tonic of the scale degrees chords are measured against.
const MAJOR_SCALE: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
/// Natural minor plus the raised 7th of harmonic minor (the leading tone of V7).
const MINOR_SCALE: [u8; 8] = [0, 2, 3, 5, 7, 8, 10, 11];

impl Key {
    pub const fn new(tonic: NoteName, mode: Mode) -> Self {
        Self { tonic, mode }
    }

    /// Reads a key as charts write it: `G minor`, `Bb major`, `Bb`, `Gm`, `G-`, `F# min`,
    /// `E♭ Major`, `g minor`. A bare note is major.
    pub fn parse(input: &str) -> Result<Key, KeyParseError> {
        let s = input.trim();
        if s.is_empty() {
            return Err(KeyParseError::Empty);
        }
        let mut chars = s.chars().peekable();
        let first = chars.next().ok_or(KeyParseError::Empty)?;
        let letter =
            Letter::from_char(first.to_ascii_uppercase()).ok_or(KeyParseError::ExpectedTonic)?;
        let mut accidental: i8 = 0;
        while let Some(&c) = chars.peek() {
            let step: i8 = match c {
                '#' | '♯' => 1,
                'b' | '♭' => -1,
                '𝄪' => 2,
                '𝄫' => -2,
                _ => break,
            };
            if (accidental != 0 && step.signum() != accidental.signum())
                || (accidental + step).abs() > 2
            {
                break;
            }
            accidental += step;
            chars.next();
        }
        let rest: String = chars.collect();
        let mode = match rest.trim().to_lowercase().as_str() {
            "" | "major" | "maj" | "ma" | "dur" => Mode::Major,
            "m" | "-" | "−" | "min" | "mi" | "minor" | "moll" => Mode::Minor,
            other => return Err(KeyParseError::UnknownMode(other.to_owned())),
        };
        Ok(Key::new(NoteName::new(letter, accidental), mode))
    }

    /// Whether the pitch class is in the key's scale (natural minor plus its leading
    /// tone, for minor keys).
    pub fn contains(self, pc: PitchClass) -> bool {
        let s = semitones_above(self.tonic, pc);
        match self.mode {
            Mode::Major => MAJOR_SCALE.contains(&s),
            Mode::Minor => MINOR_SCALE.contains(&s),
        }
    }
}

impl FromStr for Key {
    type Err = KeyParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mode = match self.mode {
            Mode::Major => "major",
            Mode::Minor => "minor",
        };
        write!(f, "{} {mode}", self.tonic)
    }
}

/// Semitones from `from` up to `to`, in `0..12`.
pub(crate) fn semitones_above(from: NoteName, to: PitchClass) -> u8 {
    PitchClass::new(to.value() as i32 - from.pitch_class().value() as i32).value()
}

/// The best key for a passage, and how clearly it beat the runner-up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyEstimate {
    pub key: Key,
    /// 0 (a tie with another key) to 1 (well ahead of every other key).
    pub confidence: f32,
}

/// Weights of the key score; see [`estimate_key`].
const TONIC_WEIGHT: f32 = 0.5;
const CADENCE_BONUS: f32 = 0.1;
const MAX_CADENCES: usize = 3;
const FIRST_BONUS: f32 = 0.1;
const LAST_BONUS: f32 = 0.15;
const PRIOR_BONUS: f32 = 0.25;
/// A lead this large (or more) over the runner-up is full confidence.
const CLEAR_LEAD: f32 = 0.25;

/// Estimates the key of a passage of `(chord, beats)`.
///
/// Every major and minor key gets a score; the highest wins:
/// - **fit**: the share of beats whose chord tones (root, 3rd, 5th, 7th) are in the
///   scale, from 0 to 1;
/// - **tonic**: half the share of beats on the key's tonic chord (see below);
/// - **cadences**: 0.1 for each V–I or subV–I into the tonic chord, at most three;
/// - 0.1 if the passage starts on the tonic chord, 0.15 if it ends on it;
/// - 0.25 for `prior` (the key the chart is written in): a passage leaves it only when
///   another key is clearly better.
///
/// The tonic chord is a major triad, 6th or maj7 in a major key, and a minor triad, 6th or
/// mMaj7 in a minor key; a minor 7th counts half, being more often a ii. In a blues (a
/// major key, starting on I7, with a IV7 too) those two count as diatonic and the I7 as
/// the tonic chord. Bonuses for the tonic chord scale with how much it counts.
///
/// With no chords, the prior (or C major) with no confidence.
pub fn estimate_key(chords: &[(ChordSymbol, u32)], prior: Option<Key>) -> KeyEstimate {
    let total: u32 = chords.iter().map(|(_, beats)| beats).sum();
    let fallback = prior.unwrap_or(Key::new(NoteName::new(Letter::C, 0), Mode::Major));
    if chords.is_empty() || total == 0 {
        return KeyEstimate {
            key: fallback,
            confidence: 0.0,
        };
    }
    let families: Vec<Family> = chords.iter().map(|(c, _)| Family::of(c)).collect();
    let total = total as f32;

    let mut scored: Vec<(Key, f32)> = candidate_keys(prior)
        .into_iter()
        .map(|key| {
            let degree = |i: usize| semitones_above(key.tonic, chords[i].0.root.pitch_class());
            let dominant_on =
                |s: u8| (0..chords.len()).any(|i| families[i].is_dominant() && degree(i) == s);
            let blues = key.mode == Mode::Major
                && families[0].is_dominant()
                && degree(0) == 0
                && dominant_on(5);
            let blues_chord =
                |i: usize| blues && families[i].is_dominant() && matches!(degree(i), 0 | 5);
            let tonic = |i: usize| -> f32 {
                if degree(i) != 0 {
                    return 0.0;
                }
                match (key.mode, families[i]) {
                    (Mode::Major, f) if f.is_stable_major() => 1.0,
                    (Mode::Major, _) if blues_chord(i) => 1.0,
                    (Mode::Minor, Family::Minor7) => 0.5,
                    (Mode::Minor, f) if f.is_stable_minor() => 1.0,
                    _ => 0.0,
                }
            };
            let mut fit = 0.0;
            let mut on_tonic = 0.0;
            for (i, (chord, beats)) in chords.iter().enumerate() {
                let beats = *beats as f32;
                fit += if blues_chord(i) {
                    beats
                } else {
                    let core = core_tones(chord);
                    let inside = core.iter().filter(|&&pc| key.contains(pc)).count();
                    beats * inside as f32 / core.len().max(1) as f32
                };
                on_tonic += beats * tonic(i);
            }
            let mut cadences: Vec<f32> = (1..chords.len())
                .filter(|&i| {
                    let step =
                        semitones_above(chords[i - 1].0.root, chords[i].0.root.pitch_class());
                    families[i - 1].is_dominant() && (step == 5 || step == 11)
                })
                .map(tonic)
                .filter(|&w| w > 0.0)
                .collect();
            cadences.sort_by(|a, b| b.total_cmp(a));
            let cadences: f32 = cadences.iter().take(MAX_CADENCES).sum();

            let mut score = fit / total
                + TONIC_WEIGHT * on_tonic / total
                + CADENCE_BONUS * cadences
                + FIRST_BONUS * tonic(0)
                + LAST_BONUS * tonic(chords.len() - 1);
            if Some(key) == prior {
                score += PRIOR_BONUS;
            }
            (key, score)
        })
        .collect();
    // Stable sort: on an exact tie the earlier candidate (the prior first) wins.
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (key, best) = scored[0];
    let runner_up = scored.get(1).map_or(0.0, |s| s.1);
    KeyEstimate {
        key,
        confidence: ((best - runner_up) / CLEAR_LEAD).clamp(0.0, 1.0),
    }
}

/// The 24 keys, the prior first, then tonics spelled the usual way (flats for Db, Eb,
/// Ab, Bb; F# rather than Gb for major and minor alike).
fn candidate_keys(prior: Option<Key>) -> Vec<Key> {
    use Letter::*;
    const TONICS: [(Letter, i8); 12] = [
        (C, 0),
        (D, -1),
        (D, 0),
        (E, -1),
        (E, 0),
        (F, 0),
        (F, 1),
        (G, 0),
        (A, -1),
        (A, 0),
        (B, -1),
        (B, 0),
    ];
    let mut keys: Vec<Key> = prior.into_iter().collect();
    for mode in [Mode::Major, Mode::Minor] {
        for (letter, accidental) in TONICS {
            let key = Key::new(NoteName::new(letter, accidental), mode);
            let same_as_prior = prior.is_some_and(|p| {
                p.mode == mode && p.tonic.pitch_class() == key.tonic.pitch_class()
            });
            if !same_as_prior {
                keys.push(key);
            }
        }
    }
    keys
}

/// Root, 3rd (or sus tone), 5th and 7th: the tones that place a chord in a key. Sixths
/// and tensions are left out (`Gm6`'s E belongs to melodic minor, not the key signature).
fn core_tones(chord: &ChordSymbol) -> Vec<PitchClass> {
    chord
        .tones()
        .into_iter()
        .filter(|t| matches!(t.number(), 1 | 2 | 3 | 4 | 5 | 7))
        .map(|t| chord.root.transpose(t).pitch_class())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(s: &str) -> Key {
        Key::parse(s).unwrap()
    }

    fn chords(s: &str) -> Vec<(ChordSymbol, u32)> {
        s.split_whitespace()
            .map(|c| (ChordSymbol::parse(c).unwrap(), 4))
            .collect()
    }

    #[test]
    fn parses_common_spellings() {
        let cases = [
            ("G minor", "G minor"),
            ("Bb major", "Bb major"),
            ("Bb", "Bb major"),
            ("Gm", "G minor"),
            ("G-", "G minor"),
            ("F# min", "F# minor"),
            ("E♭ Major", "Eb major"),
            ("g minor", "G minor"),
            ("  C  ", "C major"),
            ("Ebmaj", "Eb major"),
        ];
        for (input, expected) in cases {
            assert_eq!(key(input).to_string(), expected, "{input}");
        }
    }

    #[test]
    fn rejects_what_is_not_a_key() {
        assert_eq!(Key::parse(""), Err(KeyParseError::Empty));
        assert_eq!(Key::parse("H"), Err(KeyParseError::ExpectedTonic));
        assert_eq!(
            Key::parse("C dorian"),
            Err(KeyParseError::UnknownMode("dorian".into()))
        );
    }

    #[test]
    fn minor_scale_includes_the_leading_tone() {
        let g = key("G minor");
        for name in ["G", "A", "Bb", "C", "D", "Eb", "F", "F#"] {
            let note = ChordSymbol::parse(name).unwrap().root;
            assert!(g.contains(note.pitch_class()), "{name}");
        }
        assert!(!g.contains(ChordSymbol::parse("E").unwrap().root.pitch_class()));
    }

    #[test]
    fn estimates_a_major_key() {
        let e = estimate_key(&chords("Cmaj7 Am7 Dm7 G7 Cmaj7"), None);
        assert_eq!(e.key, key("C major"));
        assert!(e.confidence > 0.5, "{e:?}");
    }

    #[test]
    fn estimates_a_minor_key() {
        let e = estimate_key(&chords("Gm6 Am7b5 D7b9 Gm6 Cm7 D7 Gm6"), None);
        assert_eq!(e.key, key("G minor"));
    }

    #[test]
    fn ii_v_heavy_passages_land_on_their_tonic() {
        let e = estimate_key(&chords("Em7b5 A7b9 Dm7 G7 Cmaj7 Fmaj7 Dm7 G7 Cmaj7"), None);
        assert_eq!(e.key, key("C major"));
    }

    #[test]
    fn the_prior_wins_a_near_tie() {
        // Relative major and minor fit these equally.
        let passage = chords("Cm7 F7 Bbmaj7 Ebmaj7 Am7b5 D7b9 Gm6 Gm6");
        let e = estimate_key(&passage, Some(key("G minor")));
        assert_eq!(e.key, key("G minor"));
        // A dominant-only passage: the prior decides.
        let bridge = chords("D7 D7 G7 G7 C7 C7 F7 F7");
        assert_eq!(
            estimate_key(&bridge, Some(key("Bb major"))).key,
            key("Bb major")
        );
    }

    #[test]
    fn a_clear_modulation_beats_the_prior() {
        let e = estimate_key(
            &chords("Am7 D7 Gmaj7 Gmaj7 Am7 D7 Gmaj7"),
            Some(key("F major")),
        );
        assert_eq!(e.key, key("G major"));
    }

    #[test]
    fn a_blues_is_in_the_key_of_its_i7() {
        let blues = chords("F7 Bb7 F7 F7 Bb7 Bdim7 F7 D7b9 Gm7 C7 F7 D7 Gm7 C7");
        assert_eq!(estimate_key(&blues, None).key, key("F major"));
    }

    #[test]
    fn a_ii_v_is_not_a_minor_key() {
        let intro = chords("Dm9 G13");
        assert_eq!(
            estimate_key(&intro, Some(key("C major"))).key,
            key("C major")
        );
    }

    #[test]
    fn nothing_to_go_on_gives_the_prior() {
        let e = estimate_key(&[], Some(key("Eb major")));
        assert_eq!(e.key, key("Eb major"));
        assert_eq!(e.confidence, 0.0);
    }
}

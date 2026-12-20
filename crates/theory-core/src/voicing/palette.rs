//! What a chord may contain when voiced: its own tones, plus the tensions its function
//! allows, following standard lead-sheet practice:
//!
//! - **Dominant** (major or sus with a minor 7th): 9, #11 and 13 (with their altered
//!   forms b9 #9 and b13) wherever the symbol doesn't already say which. A plain `C7`
//!   allows all six; `C7b9` allows b9 but not 9 or #9; `C7#5` takes b13 as its #5;
//!   `C7alt` keeps exactly b9 #9 #11 b13.
//! - **Major 7th**: 9, #11 and 13. **Major 6th**: 9 and #11 (its 6th is the 13).
//! - **Minor 7th / minor 6th / minor-major 7th**: 9 and 11.
//! - **Half-diminished** (`ø7`, and `m7b5`, which lead sheets use for the same chord):
//!   11 (a natural 9 only when written).
//! - Triads, diminished, augmented and power chords: nothing beyond what's written.
//!
//! Tensions are never added next to the written tone they would contradict.

use crate::chord::{ChordSymbol, Extension, Quality, Sus};
use crate::interval::Interval;
use crate::pitch::{Letter, NoteName};

const fn i(number: u8, alteration: i8) -> Interval {
    Interval::new(number, alteration)
}

/// A chord's tones sorted by role, and the tensions it allows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub root: NoteName,
    /// The 3rd; or the suspended 4th or 2nd; or, in a chord with no 3rd, a natural 11
    /// (`C11` sounds as `C9sus4`).
    pub third: Option<Interval>,
    /// The 5th as written (altered or not), if the chord has one.
    pub fifth: Option<Interval>,
    /// The 7th, or the 6th of a 6 chord.
    pub seventh: Option<Interval>,
    /// Every tone in the symbol ([`ChordSymbol::tones`]).
    pub tones: Vec<Interval>,
    /// Tones the chord allows beyond `tones`.
    pub tensions: Vec<Interval>,
    /// The tones the symbol spells out beyond its basic chord, which give it its name:
    /// written alterations, the 9 of a `9` or `6/9`, the 13 of a `13`, `add` tones.
    pub colour: Vec<Interval>,
    /// `alt`: any one of its altered tensions colours it (four notes can't hold all).
    pub alt: bool,
    /// The slash bass, as an interval above the root.
    pub bass: Option<Interval>,
    pub dominant: bool,
}

impl Palette {
    pub fn new(chord: &ChordSymbol) -> Self {
        let tones = chord.tones();
        let has = |x: Interval| tones.contains(&x);
        let any = |n: u8| tones.iter().any(|t| t.number() == n);

        let third = tones
            .iter()
            .copied()
            .find(|t| t.number() == 3)
            .or_else(|| match chord.sus {
                Some(Sus::Four) => Some(i(4, 0)),
                Some(Sus::Two) => Some(i(2, 0)),
                None => None,
            })
            .or_else(|| has(i(11, 0)).then_some(i(11, 0)));
        let fifth = tones.iter().copied().find(|t| t.number() == 5);
        let seventh = tones
            .iter()
            .copied()
            .find(|t| t.number() == 7)
            .or_else(|| tones.iter().copied().find(|t| t.number() == 6));

        let major_third = has(i(3, 0)) || chord.sus.is_some();
        let dominant = major_third
            && has(i(7, -1))
            && matches!(chord.quality, Quality::Major | Quality::Augmented);
        let half_diminished = chord.quality == Quality::HalfDiminished
            || (chord.quality == Quality::Minor && has(i(5, -1)) && has(i(7, -1)));
        let minor = chord.quality == Quality::Minor && !half_diminished;

        let mut tensions = Vec::new();
        let allow = |t: Interval, tensions: &mut Vec<Interval>| {
            if !tones.contains(&t) && !tensions.contains(&t) {
                tensions.push(t);
            }
        };
        if dominant && !chord.alt {
            if !any(9) {
                for t in [i(9, 0), i(9, -1), i(9, 1)] {
                    allow(t, &mut tensions);
                }
            }
            let flat_five = has(i(5, -1));
            if !any(11) && !flat_five && chord.sus.is_none() && !any(4) {
                allow(i(11, 1), &mut tensions);
            }
            let sharp_five = has(i(5, 1));
            if !any(13) && !sharp_five && !any(6) {
                for t in [i(13, 0), i(13, -1)] {
                    allow(t, &mut tensions);
                }
            }
        } else if chord.quality == Quality::Major && seventh.is_some() && has(i(3, 0)) {
            if !any(9) {
                allow(i(9, 0), &mut tensions);
            }
            if !any(11) && !has(i(5, -1)) {
                allow(i(11, 1), &mut tensions);
            }
            if !any(13) && !any(6) && !has(i(5, 1)) {
                allow(i(13, 0), &mut tensions);
            }
        } else if minor && seventh.is_some() {
            if !any(9) {
                allow(i(9, 0), &mut tensions);
            }
            if !any(11) && !any(4) {
                allow(i(11, 0), &mut tensions);
            }
        } else if half_diminished && !any(11) && !any(4) {
            allow(i(11, 0), &mut tensions);
        }

        let mut colour: Vec<Interval> = chord
            .alterations
            .iter()
            .map(|a| a.interval())
            .chain(chord.added.iter().copied())
            .filter(|t| tones.contains(t))
            .collect();
        let named = match chord.extension {
            Some(Extension::Nine | Extension::SixNine) => Some(i(9, 0)),
            Some(Extension::Thirteen) => Some(i(13, 0)),
            _ => None,
        };
        if let Some(t) =
            named.filter(|t| tones.contains(t) && !colour.iter().any(|c| c.number() == t.number()))
        {
            colour.push(t);
        }

        Self {
            root: chord.root,
            third,
            fifth,
            seventh,
            colour,
            alt: chord.alt,
            tones,
            tensions,
            bass: chord.bass.map(|b| interval_between(chord.root, b)),
            dominant,
        }
    }

    /// Chord tones and allowed tensions.
    pub fn allowed(&self) -> impl Iterator<Item = Interval> + '_ {
        self.tones.iter().chain(&self.tensions).copied()
    }

    pub fn allows(&self, tone: Interval) -> bool {
        self.allowed().any(|t| same_pitch(t, tone))
    }

    /// Allowed tones of the given number (`9` → b9, 9, #9 as allowed), chord tones first.
    pub fn of_number(&self, number: u8) -> Vec<Interval> {
        self.allowed().filter(|t| t.number() == number).collect()
    }

    /// Pitch class (0-11) of `tone` in this chord.
    pub fn pitch_class(&self, tone: Interval) -> u8 {
        pitch_class(self.root, tone)
    }

    /// The note name of `tone`, spelled from the root (`b7` of C is Bb).
    pub fn name(&self, tone: Interval) -> NoteName {
        self.root.transpose(tone)
    }
}

/// True if two tones sound the same pitch class (`#5` and `b13`).
pub fn same_pitch(a: Interval, b: Interval) -> bool {
    a.semitones().rem_euclid(12) == b.semitones().rem_euclid(12)
}

pub(crate) fn pitch_class(root: NoteName, tone: Interval) -> u8 {
    let pc = i32::from(root.pitch_class().value()) + tone.semitones();
    u8::try_from(pc.rem_euclid(12)).expect("0..12")
}

/// The interval from `root` up to `note`, named by letter distance (`C`→`E` is a 3rd,
/// `C`→`Bb` a b7).
pub(crate) fn interval_between(root: NoteName, note: NoteName) -> Interval {
    let steps = (letter_index(note.letter) + 7 - letter_index(root.letter)) % 7;
    let number = u8::try_from(steps + 1).expect("1..=7");
    let semis = (i32::from(note.pitch_class().value()) - i32::from(root.pitch_class().value()))
        .rem_euclid(12);
    let natural = Interval::new(number, 0).semitones();
    let mut alteration = semis - natural;
    if alteration > 6 {
        alteration -= 12;
    } else if alteration < -6 {
        alteration += 12;
    }
    Interval::new(number, i8::try_from(alteration).expect("small"))
}

fn letter_index(letter: Letter) -> usize {
    Letter::ALL
        .iter()
        .position(|&l| l == letter)
        .expect("every letter is in ALL")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette(symbol: &str) -> Palette {
        Palette::new(&symbol.parse().unwrap())
    }

    fn names(tones: &[Interval]) -> Vec<String> {
        tones.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn dominants_allow_tensions_the_symbol_leaves_open() {
        let p = palette("C7");
        assert!(p.dominant);
        assert_eq!(names(&p.tensions), ["9", "b9", "#9", "#11", "13", "b13"]);
        assert_eq!(names(&palette("C7b9").tensions), ["#11", "13", "b13"]);
        assert_eq!(names(&palette("C9").tensions), ["#11", "13", "b13"]);
        assert_eq!(names(&palette("C7#5").tensions), ["9", "b9", "#9", "#11"]);
        assert_eq!(palette("C7alt").tensions, []);
        assert_eq!(
            names(&palette("C7sus4").tensions),
            ["9", "b9", "#9", "13", "b13"]
        );
        assert!(!palette("C7b9").allows(i(9, 0)));
    }

    #[test]
    fn other_functions() {
        assert_eq!(names(&palette("Cmaj7").tensions), ["9", "#11", "13"]);
        assert_eq!(names(&palette("C6").tensions), ["9", "#11"]);
        assert_eq!(names(&palette("Cm7").tensions), ["9", "11"]);
        assert_eq!(names(&palette("Cm6").tensions), ["9", "11"]);
        assert_eq!(names(&palette("Cø7").tensions), ["11"]);
        assert_eq!(names(&palette("Cm7b5").tensions), ["11"]);
        assert_eq!(names(&palette("Bb13").colour), ["13"]);
        assert_eq!(names(&palette("C9").colour), ["9"]);
        assert_eq!(names(&palette("C7b9#11").colour), ["b9", "#11"]);
        assert_eq!(names(&palette("C13b9").colour), ["b9", "13"]);
        assert_eq!(names(&palette("Cadd9").colour), ["9"]);
        assert!(palette("C7").colour.is_empty() && palette("C7alt").alt);
        assert_eq!(palette("C").tensions, []);
        assert_eq!(palette("Cdim7").tensions, []);
        assert!(!palette("Cm7").dominant);
    }

    #[test]
    fn roles() {
        let p = palette("C6");
        assert_eq!(p.seventh, Some(i(6, 0)));
        let p = palette("C7sus4");
        assert_eq!((p.third, p.seventh), (Some(i(4, 0)), Some(i(7, -1))));
        assert_eq!(palette("C11").third, Some(i(11, 0)));
        assert_eq!(palette("C7/E").bass, Some(i(3, 0)));
        assert_eq!(palette("C/Bb").bass, Some(i(7, -1)));
        assert_eq!(palette("Am7/G").bass, Some(i(7, -1)));
        assert_eq!(palette("F/C").bass, Some(i(5, 0)));
        assert_eq!(palette("Bb6").pitch_class(i(6, 0)), 7);
    }
}

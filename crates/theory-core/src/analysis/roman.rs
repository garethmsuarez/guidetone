//! Roman numerals, and what is diatonic in a key.

use std::fmt;

use super::family::Family;
use super::key::{Key, Mode, semitones_above};
use crate::pitch::NoteName;

/// A chord's degree in a key, as lead-sheet analysis writes it: `ii7`, `V7`, `Imaj7`,
/// `iiø7`, `bVII7`, `#iv°7`.
///
/// Degrees are measured against the major scale of the tonic, in minor keys too (`bIII`,
/// `bVI`, `bVII`). Chromatic roots take the usual names whatever the chord's spelling:
/// `bII`, `bIII`, `bVI`, `bVII`; the tritone is `#IV`, or `bV` when the root is spelled on
/// the 5th's letter. Upper case for a major (or no) 3rd, lower case for a minor one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RomanNumeral {
    /// 1 to 7.
    pub degree: u8,
    /// -1 flat, 0, +1 sharp.
    pub accidental: i8,
    pub upper: bool,
    /// `7`, `maj7`, `ø7`, … or empty for a triad (and for targets like the `ii` of `V7/ii`).
    pub suffix: String,
}

impl RomanNumeral {
    /// The numeral of `chord_root` (with `family`) in `key`.
    pub(crate) fn of(key: Key, chord_root: NoteName, family: Family) -> Self {
        let (degree, accidental) = degree_of(key, chord_root);
        Self {
            degree,
            accidental,
            upper: !family.is_minor(),
            suffix: family.suffix().to_owned(),
        }
    }

    /// A bare numeral for the target of a secondary chord (`ii` in `V7/ii`). The case is
    /// the key's own chord on that degree when it has one (so `D7` to `G7` in Bb is
    /// `V7/vi`); otherwise the case of `family`, the chord the target actually is, if
    /// known; otherwise upper.
    pub(crate) fn target(key: Key, root: NoteName, family: Option<Family>) -> Self {
        let (degree, accidental) = degree_of(key, root);
        let s = semitones_above(key.tonic, root.pitch_class());
        let upper = match diatonic_root_case(key.mode, s) {
            Some(upper) => upper,
            None => family.is_none_or(|f| !f.is_minor()),
        };
        Self {
            degree,
            accidental,
            upper,
            suffix: String::new(),
        }
    }

    /// Without the suffix: `bVII`, `ii`.
    pub fn bare(&self) -> String {
        let sign = match self.accidental {
            a if a < 0 => "b",
            a if a > 0 => "#",
            _ => "",
        };
        const UPPER: [&str; 7] = ["I", "II", "III", "IV", "V", "VI", "VII"];
        let numeral = UPPER[usize::from(self.degree - 1)];
        if self.upper {
            format!("{sign}{numeral}")
        } else {
            format!("{sign}{}", numeral.to_lowercase())
        }
    }

    /// Whether this is the key's tonic degree (`I` or `i`).
    pub fn is_tonic(&self) -> bool {
        self.degree == 1 && self.accidental == 0
    }
}

impl fmt::Display for RomanNumeral {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.bare(), self.suffix)
    }
}

/// `(degree, accidental)` of a root in a key, by semitones above the tonic.
fn degree_of(key: Key, root: NoteName) -> (u8, i8) {
    match semitones_above(key.tonic, root.pitch_class()) {
        0 => (1, 0),
        1 => (2, -1),
        2 => (2, 0),
        3 => (3, -1),
        4 => (3, 0),
        5 => (4, 0),
        6 => {
            let letter_steps = (7 + root.letter.index() - key.tonic.letter.index()) % 7;
            if letter_steps == 4 { (5, -1) } else { (4, 1) }
        }
        7 => (5, 0),
        8 => (6, -1),
        9 => (6, 0),
        10 => (7, -1),
        _ => (7, 0),
    }
}

/// Diatonic chord roots a secondary chord can point at (not the diminished degree), with
/// the case of the key's chord there.
fn diatonic_root_case(mode: Mode, semitones: u8) -> Option<bool> {
    let table: &[(u8, bool)] = match mode {
        Mode::Major => &[
            (0, true),
            (2, false),
            (4, false),
            (5, true),
            (7, true),
            (9, false),
        ],
        Mode::Minor => &[
            (0, false),
            (3, true),
            (5, false),
            (7, true),
            (8, true),
            (10, true),
        ],
    };
    table
        .iter()
        .find(|(s, _)| *s == semitones)
        .map(|&(_, upper)| upper)
}

/// Whether a secondary chord can target this root: a diatonic root other than the
/// diminished degree.
pub(crate) fn is_target_root(key: Key, root: NoteName) -> bool {
    diatonic_root_case(key.mode, semitones_above(key.tonic, root.pitch_class())).is_some()
}

/// What a diatonic chord does: rest, move away, or pull back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Diatonic {
    Tonic,
    Predominant,
    Dominant,
}

/// The diatonic function of `family` on the root `semitones` above the tonic, if the key
/// has that chord. Minor keys take the jazz minor reading: i (m, m6, m7, mMaj7), iiø,
/// bIIImaj7, iv, V7 (and v), bVImaj7, viø (melodic minor), bVII7 and the vii°7 leading-tone
/// chord.
pub(crate) fn diatonic(mode: Mode, semitones: u8, family: Family) -> Option<Diatonic> {
    use Diatonic::{Dominant as D, Predominant as P, Tonic as T};
    use Family::*;
    let entries: &[(u8, &[Family], Diatonic)] = match mode {
        Mode::Major => &[
            (0, &[Major, Major6, Maj7], T),
            (2, &[Minor, Minor6, Minor7], P),
            (4, &[Minor, Minor7], T),
            (5, &[Major, Major6, Maj7], P),
            (7, &[Major, Sus, Dominant, DominantSus], D),
            (9, &[Minor, Minor7], T),
            (11, &[Dim, HalfDim], D),
        ],
        Mode::Minor => &[
            (0, &[Minor, Minor6, Minor7, MinorMaj7], T),
            (2, &[Dim, HalfDim], P),
            (3, &[Major, Major6, Maj7, AugMaj7], T),
            (5, &[Minor, Minor6, Minor7], P),
            (7, &[Major, Sus, Dominant, DominantSus, Minor, Minor7], D),
            (8, &[Major, Major6, Maj7], P),
            (9, &[HalfDim], P),
            (10, &[Major, Dominant, DominantSus], D),
            (11, &[Dim, Dim7], D),
        ],
    };
    entries
        .iter()
        .find(|(s, families, _)| *s == semitones && families.contains(&family))
        .map(|&(_, _, function)| function)
}

/// The function a degree has in the key, whatever chord sits on it (for dominant 7ths on
/// diatonic roots that go nowhere in particular: the blues `IV7` is predominant).
pub(crate) fn degree_function(mode: Mode, semitones: u8) -> Option<Diatonic> {
    use Diatonic::*;
    match (mode, semitones) {
        (_, 0) => Some(Tonic),
        (_, 7) | (_, 11) => Some(Dominant),
        (Mode::Major, 4 | 9) | (Mode::Minor, 3) => Some(Tonic),
        (Mode::Major, 2 | 5) | (Mode::Minor, 2 | 5 | 8 | 9) => Some(Predominant),
        (Mode::Minor, 10) => Some(Dominant),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chord::ChordSymbol;

    fn numeral(key: &str, chord: &str) -> String {
        let key = Key::parse(key).unwrap();
        let chord = ChordSymbol::parse(chord).unwrap();
        RomanNumeral::of(key, chord.root, Family::of(&chord)).to_string()
    }

    #[test]
    fn major_key_numerals() {
        let cases = [
            ("Cmaj7", "Imaj7"),
            ("Dm7", "ii7"),
            ("Em7", "iii7"),
            ("F6", "IV6"),
            ("G13", "V7"),
            ("Am", "vi"),
            ("Bm7b5", "viiø7"),
            ("Db7", "bII7"),
            ("Eb7", "bIII7"),
            ("F#ø7", "#ivø7"),
            ("Gb7", "bV7"),
            ("Ab7", "bVI7"),
            ("Bb7", "bVII7"),
            ("Fm6", "iv6"),
            ("G7sus4", "V7sus"),
            ("C/E", "I"),
        ];
        for (chord, expected) in cases {
            assert_eq!(numeral("C major", chord), expected, "{chord}");
        }
    }

    #[test]
    fn flat_and_sharp_keys() {
        assert_eq!(numeral("Eb major", "Fm9"), "ii7");
        assert_eq!(numeral("Eb major", "E7#11"), "bII7");
        assert_eq!(numeral("Eb major", "Abm6"), "iv6");
        assert_eq!(numeral("F major", "Bdim7"), "#iv°7");
        assert_eq!(numeral("E major", "C#m7"), "vi7");
        assert_eq!(numeral("E major", "D7"), "bVII7");
        assert_eq!(numeral("F# major", "B#7"), "#IV7");
        assert_eq!(numeral("F# major", "C7"), "bV7");
    }

    #[test]
    fn minor_key_numerals_use_the_jazz_reading() {
        let cases = [
            ("Gm6", "i6"),
            ("Am7b5", "iiø7"),
            ("Bbmaj7", "bIIImaj7"),
            ("Cm7", "iv7"),
            ("D7b9", "V7"),
            ("Ebmaj7", "bVImaj7"),
            ("F7", "bVII7"),
            ("F#°7", "vii°7"),
            ("GmMaj7", "imaj7"),
        ];
        for (chord, expected) in cases {
            assert_eq!(numeral("G minor", chord), expected, "{chord}");
        }
    }

    #[test]
    fn target_case_follows_the_key_first() {
        let bb = Key::parse("Bb major").unwrap();
        let g = ChordSymbol::parse("G7").unwrap();
        assert_eq!(
            RomanNumeral::target(bb, g.root, Some(Family::of(&g))).to_string(),
            "vi"
        );
        let c = Key::parse("C major").unwrap();
        let eb = ChordSymbol::parse("Ebm7").unwrap();
        assert_eq!(
            RomanNumeral::target(c, eb.root, Some(Family::of(&eb))).to_string(),
            "biii"
        );
    }
}

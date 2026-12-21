//! Chord families: what a chord is for analysis, ignoring tensions and the bass.

use crate::chord::{Alteration, ChordSymbol, Quality};
use crate::interval::Interval;

/// The basic chord a symbol stands for: `C13#11` is a dominant 7th, `Cm9` a minor 7th,
/// `C6/9` a major 6th.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    Major,
    Major6,
    Maj7,
    /// Major 3rd and minor 7th, whatever the 5th or tensions (`C7`, `C13`, `C7alt`, `C7#5`).
    Dominant,
    /// A dominant 7th with no 3rd (`C7sus4`, `C13sus4`, `C11`).
    DominantSus,
    /// A sus triad (no 7th).
    Sus,
    Minor,
    Minor6,
    Minor7,
    MinorMaj7,
    /// `ø7` and `m7b5` alike.
    HalfDim,
    /// A diminished triad.
    Dim,
    Dim7,
    Aug,
    AugMaj7,
    Power,
}

impl Family {
    pub fn of(chord: &ChordSymbol) -> Family {
        let tones = chord.tones();
        let has = |n: u8, a: i8| tones.contains(&Interval::new(n, a));
        let minor_seventh = has(7, -1);
        let major_seventh = has(7, 0);
        match chord.quality {
            Quality::Power => Family::Power,
            Quality::HalfDiminished => Family::HalfDim,
            Quality::Diminished if has(7, -2) || major_seventh => Family::Dim7,
            Quality::Diminished if minor_seventh => Family::HalfDim,
            Quality::Diminished => Family::Dim,
            Quality::Minor if chord.alterations.contains(&Alteration::Flat5) => {
                if minor_seventh {
                    Family::HalfDim
                } else {
                    Family::Dim
                }
            }
            Quality::Minor if major_seventh => Family::MinorMaj7,
            Quality::Minor if minor_seventh => Family::Minor7,
            Quality::Minor if has(6, 0) => Family::Minor6,
            Quality::Minor => Family::Minor,
            Quality::Major | Quality::Augmented => {
                let third = has(3, 0);
                if minor_seventh {
                    if third {
                        Family::Dominant
                    } else {
                        Family::DominantSus
                    }
                } else if major_seventh {
                    if chord.quality == Quality::Augmented {
                        Family::AugMaj7
                    } else {
                        Family::Maj7
                    }
                } else if chord.quality == Quality::Augmented {
                    Family::Aug
                } else if !third {
                    Family::Sus
                } else if has(6, 0) {
                    Family::Major6
                } else {
                    Family::Major
                }
            }
        }
    }

    /// A dominant 7th, sus or not.
    pub fn is_dominant(self) -> bool {
        matches!(self, Family::Dominant | Family::DominantSus)
    }

    /// Has a minor 3rd: numerals for it are lower case.
    pub fn is_minor(self) -> bool {
        matches!(
            self,
            Family::Minor
                | Family::Minor6
                | Family::Minor7
                | Family::MinorMaj7
                | Family::HalfDim
                | Family::Dim
                | Family::Dim7
        )
    }

    /// A chord that can be a ii: minor triad, 6th or 7th, or half-diminished.
    pub fn is_ii(self) -> bool {
        matches!(
            self,
            Family::Minor | Family::Minor6 | Family::Minor7 | Family::HalfDim
        )
    }

    /// A resting major chord: triad, 6th or maj7.
    pub fn is_stable_major(self) -> bool {
        matches!(self, Family::Major | Family::Major6 | Family::Maj7)
    }

    /// A resting minor chord: triad, 6th, 7th or minor-major 7th.
    pub fn is_stable_minor(self) -> bool {
        matches!(
            self,
            Family::Minor | Family::Minor6 | Family::Minor7 | Family::MinorMaj7
        )
    }

    pub fn is_diminished(self) -> bool {
        matches!(self, Family::Dim | Family::Dim7)
    }

    /// What follows the numeral: `7`, `maj7`, `ø7`, `°7`, `6`, or nothing for a triad.
    pub fn suffix(self) -> &'static str {
        match self {
            Family::Major | Family::Minor => "",
            Family::Major6 | Family::Minor6 => "6",
            Family::Maj7 | Family::MinorMaj7 => "maj7",
            Family::Dominant | Family::Minor7 => "7",
            Family::DominantSus => "7sus",
            Family::Sus => "sus",
            Family::HalfDim => "ø7",
            Family::Dim => "°",
            Family::Dim7 => "°7",
            Family::Aug => "+",
            Family::AugMaj7 => "+maj7",
            Family::Power => "5",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families() {
        use Family::*;
        let cases = [
            ("C", Major),
            ("C6/9", Major6),
            ("CΔ9#11", Maj7),
            ("C13", Dominant),
            ("C7alt", Dominant),
            ("C7#5", Dominant),
            ("C13sus4", DominantSus),
            ("C11", DominantSus),
            ("Csus4", Sus),
            ("Cm", Minor),
            ("Cm6", Minor6),
            ("Cm11", Minor7),
            ("CmMaj7", MinorMaj7),
            ("Cm7b5", HalfDim),
            ("Cø", HalfDim),
            ("Cdim", Dim),
            ("C°7", Dim7),
            ("C+", Aug),
            ("C+maj7", AugMaj7),
            ("C5", Power),
            ("C7/E", Dominant),
        ];
        for (symbol, family) in cases {
            assert_eq!(
                Family::of(&ChordSymbol::parse(symbol).unwrap()),
                family,
                "{symbol}"
            );
        }
    }
}

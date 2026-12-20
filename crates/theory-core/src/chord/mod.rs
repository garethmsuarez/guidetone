//! Chord symbols: the typed form of what a lead sheet says (`Cm7`, `F7b9#11`, `BbΔ/D`).
//!
//! Parse with [`ChordSymbol::parse`] (or `str::parse`); print the canonical form with
//! `Display`. For any `c` returned by the parser, `parse(&c.to_string()) == Ok(c)`. The
//! parser normalizes spelling variants: `CΔ`, `CM7`, `Cmaj7` and `Cma7` all parse to
//! the same value. It keeps choices that a musician makes on purpose: `Cm7b5` and `Cø7`
//! have the same pitches but stay distinct. Documents store the symbol text as written;
//! this type is derived from it.
//!
//! [`ChordSymbol::tones`] gives the chord tones as intervals above the root, and
//! [`ChordSymbol::notes`] spells them. Conventions (see `tones` for the full list):
//! `C11` omits the 3rd (reads as `C9sus4`), `C13` omits the 11th, `C7alt` is
//! 1 3 b7 b9 #9 #11 b13.
//!
//! Written with kord (MIT, github.com/twitchax/kord) as a reference; see
//! `docs/kord-evaluation.md`.

mod display;
mod parse;
mod parts;

use std::collections::BTreeSet;
use std::str::FromStr;

pub use parse::{ParseError, ParseErrorKind};
pub use parts::ChordParts;

use crate::interval::Interval;
use crate::pitch::{NoteName, PitchClassSet};

/// The chord's basic sound, as written straight after the root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Quality {
    /// No quality mark: `C`, `C7`, `Cmaj7`.
    Major,
    /// `m`, `mi`, `min`, `-`.
    Minor,
    /// `dim`, `o`, `°`. With a 7, the seventh is diminished (`Cdim7` = C Eb Gb Bbb).
    Diminished,
    /// `aug`, `+`.
    Augmented,
    /// `ø`. Always has a minor 7th (`Cø` = `Cø7` = C Eb Gb Bb).
    HalfDiminished,
    /// `5`: root and fifth only.
    Power,
}

/// The chord-size number written after the quality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Extension {
    /// `6`: added major sixth, no seventh.
    Six,
    /// `6/9` or `69`.
    SixNine,
    Seven,
    /// 7 + 9.
    Nine,
    /// 7 + 9 + 11.
    Eleven,
    /// 7 + 9 + 11 + 13.
    Thirteen,
}

/// A suspension, which replaces the third.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Sus {
    Two,
    /// `sus` or `sus4`.
    Four,
}

/// An altered fifth or tension. Declaration order is canonical print order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Alteration {
    Flat5,
    Sharp5,
    Flat9,
    Sharp9,
    Sharp11,
    Flat13,
}

impl Alteration {
    pub const ALL: [Alteration; 6] = [
        Alteration::Flat5,
        Alteration::Sharp5,
        Alteration::Flat9,
        Alteration::Sharp9,
        Alteration::Sharp11,
        Alteration::Flat13,
    ];

    pub const fn interval(self) -> Interval {
        match self {
            Alteration::Flat5 => Interval::new(5, -1),
            Alteration::Sharp5 => Interval::new(5, 1),
            Alteration::Flat9 => Interval::new(9, -1),
            Alteration::Sharp9 => Interval::new(9, 1),
            Alteration::Sharp11 => Interval::new(11, 1),
            Alteration::Flat13 => Interval::new(13, -1),
        }
    }

    /// The alteration with this interval, if it is one of the supported six.
    pub fn from_interval(interval: Interval) -> Option<Alteration> {
        Self::ALL.into_iter().find(|a| a.interval() == interval)
    }
}

/// A chord tone removed with `no3` / `no5` (or `omit3` / `omit5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Omission {
    Third,
    Fifth,
}

impl Omission {
    pub const fn number(self) -> u8 {
        match self {
            Omission::Third => 3,
            Omission::Fifth => 5,
        }
    }
}

/// A parsed chord symbol. See the [module docs](self).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChordSymbol {
    pub root: NoteName,
    pub quality: Quality,
    /// Major seventh instead of the default (minor, or diminished for `dim`): `maj7`,
    /// `Δ`, `mMaj7`. Only meaningful with an extension of 7 or more.
    pub major_seventh: bool,
    pub extension: Option<Extension>,
    pub sus: Option<Sus>,
    pub alterations: BTreeSet<Alteration>,
    /// `add` tones: number 2, 4, 6, 9, 11 or 13, possibly altered (`addb9`).
    pub added: BTreeSet<Interval>,
    pub omitted: BTreeSet<Omission>,
    /// `alt`: a dominant 7th with b9, #9, #11 and b13 (no 5th).
    pub alt: bool,
    /// Slash bass: `C/E`.
    pub bass: Option<NoteName>,
}

impl ChordSymbol {
    /// A plain triad (or power chord) with no other modifiers.
    pub fn new(root: NoteName, quality: Quality) -> Self {
        Self {
            root,
            quality,
            major_seventh: false,
            extension: None,
            sus: None,
            alterations: BTreeSet::new(),
            added: BTreeSet::new(),
            omitted: BTreeSet::new(),
            alt: false,
            bass: None,
        }
    }

    /// Parses a chord symbol such as `Bbmaj7#11/D`.
    pub fn parse(input: &str) -> Result<Self, ParseError> {
        parse::parse(input)
    }

    /// Checks the combination rules the parser enforces, e.g. `alt` only on a plain
    /// dominant 7th and `sus` only on a major-quality chord.
    pub fn validate(&self) -> Result<(), &'static str> {
        use Extension::*;
        if self.quality == Quality::Power
            && (self.major_seventh
                || self.extension.is_some()
                || self.sus.is_some()
                || !self.alterations.is_empty()
                || !self.added.is_empty()
                || !self.omitted.is_empty()
                || self.alt)
        {
            return Err("a power chord (5) takes no other modifiers");
        }
        if self.quality == Quality::HalfDiminished {
            if self.major_seventh {
                return Err("ø already has a minor 7th, so it can't take maj7");
            }
            if matches!(self.extension, Some(Six | SixNine)) {
                return Err("ø can't take a 6");
            }
        }
        if self.major_seventh && !matches!(self.extension, Some(Seven | Nine | Eleven | Thirteen)) {
            return Err("maj7 needs a 7, 9, 11 or 13");
        }
        if self.sus.is_some() && self.quality != Quality::Major {
            return Err("sus replaces the third, so it can't combine with m, dim, + or ø");
        }
        if self.alt {
            if self.quality != Quality::Major
                || self.major_seventh
                || self.extension != Some(Seven)
                || self.sus.is_some()
            {
                return Err("alt applies only to a plain dominant 7th (C7alt)");
            }
            if !self.alterations.is_empty() {
                return Err("alt already means b9, #9, #11 and b13; drop the extra alterations");
            }
        }
        Ok(())
    }

    /// Chord tones as intervals above the root, ascending, without the slash bass.
    ///
    /// Built in this order:
    /// 1. Triad from the quality (power chord: 1 5).
    /// 2. Seventh for 7/9/11/13: major if `major_seventh`, diminished for `dim`, else minor.
    /// 3. 6 for `6` and `6/9`; then 9, 11, 13 stacked as the extension implies.
    /// 4. `sus2`/`sus4` replace the third.
    /// 5. A natural 11 and a major 3rd clash: `11` chords drop the 3rd (`C11` ≈ `C9sus4`),
    ///    `13` chords drop the 11th. `sus4` also drops a stacked natural 11 (same pitch).
    /// 6. Alterations replace the natural tone of the same number (`b5` replaces the 5th).
    /// 7. `alt` replaces the 5th, 9th, 11th and 13th with b9 #9 #11 b13.
    /// 8. `add` tones are added; `no3`/`no5` remove every tone of that number.
    pub fn tones(&self) -> Vec<Interval> {
        use Extension::*;
        let i = Interval::new;
        let mut t = BTreeSet::from([Interval::ROOT]);

        let (third, fifth) = match self.quality {
            Quality::Major => (Some(i(3, 0)), i(5, 0)),
            Quality::Minor => (Some(i(3, -1)), i(5, 0)),
            Quality::Diminished | Quality::HalfDiminished => (Some(i(3, -1)), i(5, -1)),
            Quality::Augmented => (Some(i(3, 0)), i(5, 1)),
            Quality::Power => (None, i(5, 0)),
        };
        t.extend(third);
        t.insert(fifth);

        let ext = self.extension;
        let has_seventh = matches!(ext, Some(Seven | Nine | Eleven | Thirteen))
            || self.quality == Quality::HalfDiminished;
        if has_seventh {
            t.insert(if self.major_seventh {
                i(7, 0)
            } else if self.quality == Quality::Diminished {
                i(7, -2)
            } else {
                i(7, -1)
            });
        }
        if matches!(ext, Some(Six | SixNine)) {
            t.insert(i(6, 0));
        }
        if matches!(ext, Some(SixNine | Nine | Eleven | Thirteen)) {
            t.insert(i(9, 0));
        }
        if matches!(ext, Some(Eleven | Thirteen)) {
            t.insert(i(11, 0));
        }
        if ext == Some(Thirteen) {
            t.insert(i(13, 0));
        }

        if let Some(sus) = self.sus {
            t.retain(|x| x.number() != 3);
            match sus {
                Sus::Two => t.insert(i(2, 0)),
                Sus::Four => t.remove(&i(11, 0)) | t.insert(i(4, 0)),
            };
        }
        if t.contains(&i(3, 0)) && t.contains(&i(11, 0)) {
            if ext == Some(Eleven) {
                t.remove(&i(3, 0));
            } else {
                t.remove(&i(11, 0));
            }
        }

        for alteration in &self.alterations {
            let altered = alteration.interval();
            if altered.number() == 5 {
                t.retain(|x| x.number() != 5);
            } else {
                t.remove(&i(altered.number(), 0));
            }
            t.insert(altered);
        }

        if self.alt {
            t.retain(|x| !matches!(x.number(), 5 | 9 | 11 | 13));
            t.extend([i(9, -1), i(9, 1), i(11, 1), i(13, -1)]);
        }

        t.extend(self.added.iter().copied());
        for omission in &self.omitted {
            t.retain(|x| x.number() != omission.number());
        }

        t.into_iter().collect()
    }

    /// Chord tones spelled from the root, in the same order as [`tones`](Self::tones).
    /// Spelling is by interval (`C7#9` has `D#`, not `Eb`); the slash bass is in
    /// [`bass`](Self::bass).
    pub fn notes(&self) -> Vec<NoteName> {
        self.tones()
            .into_iter()
            .map(|t| self.root.transpose(t))
            .collect()
    }

    /// Every pitch class sounding in the chord, including the slash bass.
    pub fn pitch_classes(&self) -> PitchClassSet {
        self.notes()
            .into_iter()
            .chain(self.bass)
            .map(NoteName::pitch_class)
            .collect()
    }
}

impl FromStr for ChordSymbol {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

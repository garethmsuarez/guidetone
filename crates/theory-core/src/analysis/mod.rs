//! Harmonic analysis: keys, roman numerals, functions, and ii–V(–I) units.
//!
//! Lead-sheet conventions win over theory-textbook ones:
//! - Numerals are measured against the tonic's major scale, in minor keys too (`bIII`,
//!   `bVI`, `bVII`), with the usual chromatic names (`bII`, `#IV`).
//! - Minor keys take the jazz minor reading (i, iiø7, bIIImaj7, iv7, V7, bVImaj7, bVII7).
//! - A dominant 7th is named by where it goes: `V7/ii`, `subV7/I`, or a backdoor `bVII7`.
//!   One that goes nowhere in particular is named by the chord a 5th below, if the key
//!   has it, else by its degree (the blues `IV7` is predominant).
//! - A ii–V into another chord of the key labels the ii against it (`ii7/IV`) when the
//!   key doesn't have the ii itself; diatonic chords keep their own numeral.
//!
//! [`estimate_key`] picks a key for a passage; [`analyze`] labels chords in their keys.

pub(crate) mod family;
mod function;
pub(crate) mod key;
pub(crate) mod roman;
pub(crate) mod units;

pub use function::Function;
pub use key::{Key, KeyEstimate, KeyParseError, Mode, estimate_key};
pub use roman::RomanNumeral;
pub use units::{IiVUnit, UnitKind};

use crate::chord::ChordSymbol;
use family::Family;

/// One chord of a passage, in playing order, with the key it is heard in.
#[derive(Debug, Clone, PartialEq)]
pub struct AnalysisChord {
    pub symbol: ChordSymbol,
    pub beats: u32,
    pub key: Key,
}

/// What [`analyze`] says about one chord.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordAnalysis {
    /// The chord's numeral in its key: `bVII7`.
    pub roman: RomanNumeral,
    pub function: Function,
    /// The key the chord points into: the target of its ii–V or V–I, else the chord's own
    /// key.
    pub local_key: Key,
}

impl ChordAnalysis {
    /// The label a chart shows: `V7/ii`, `subV7/I`, `ii7/IV`, else the numeral (`iv6`).
    pub fn label(&self) -> String {
        let suffix = &self.roman.suffix;
        match &self.function {
            Function::SecondaryDominant { target } => format!("V{suffix}/{}", target.bare()),
            Function::TritoneSub { target } => format!("subV{suffix}/{}", target.bare()),
            Function::RelatedII { target } => {
                let ii = if self.roman.upper { "II" } else { "ii" };
                format!("{ii}{suffix}/{}", target.bare())
            }
            _ => self.roman.to_string(),
        }
    }
}

/// The analysis of a passage: one entry per chord, and the ii–V units found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analysis {
    pub chords: Vec<ChordAnalysis>,
    pub units: Vec<IiVUnit>,
}

/// Labels each chord of `chords` in its key and finds ii–V(–I) units, across bar lines
/// and key changes. With `looped`, the last chord leads back to the first (a tune's form
/// repeats).
pub fn analyze(chords: &[AnalysisChord], looped: bool) -> Analysis {
    let families: Vec<Family> = chords.iter().map(|c| Family::of(&c.symbol)).collect();
    let runs = units::dominant_runs(chords, &families, looped);
    let found = units::find_units(chords, &families, &runs);
    let functions = function::functions(chords, &families, &runs, &found, looped);

    let analysed = chords
        .iter()
        .zip(&families)
        .zip(functions)
        .enumerate()
        .map(|(i, ((chord, &family), function))| {
            let in_unit = |pick: fn(&IiVUnit, usize) -> bool| {
                found.iter().find(|u| pick(u, i)).map(|u| u.target)
            };
            let local_key = in_unit(|u, i| u.ii == Some(i) || u.v.contains(&i))
                .or_else(|| in_unit(|u, i| u.i == Some(i)))
                .unwrap_or(chord.key);
            ChordAnalysis {
                roman: RomanNumeral::of(chord.key, chord.symbol.root, family),
                function,
                local_key,
            }
        })
        .collect();
    Analysis {
        chords: analysed,
        units: found,
    }
}

#[cfg(test)]
mod tests;

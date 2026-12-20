//! Canonical printing of chord symbols.
//!
//! Canonical form: ASCII accidentals, `m` for minor, `dim`, `+`, `ø`, `maj` / `Maj` (after
//! `m`) for the major seventh, `sus4` spelled out, alterations inline after a number
//! (`C7b9#11`) and parenthesized otherwise (`C(b5)`, where `Cb5` would read as C-flat 5).

use std::fmt;

use super::ChordSymbol;

impl fmt::Display for ChordSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.parts().canonical())
    }
}

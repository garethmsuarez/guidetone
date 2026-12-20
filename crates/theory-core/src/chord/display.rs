//! Canonical printing of chord symbols.
//!
//! Canonical form: ASCII accidentals, `m` for minor, `dim`, `+`, `ø`, `maj` / `Maj` (after
//! `m`) for the major seventh, `sus4` spelled out, alterations inline after a number
//! (`C7b9#11`) and parenthesized otherwise (`C(b5)`, where `Cb5` would read as C-flat 5).

use std::fmt::{self, Write as _};

use super::{ChordSymbol, Extension, Omission, Quality, Sus};

impl fmt::Display for ChordSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = self.root.to_string();

        s.push_str(match self.quality {
            Quality::Major => "",
            Quality::Minor => "m",
            Quality::Diminished => "dim",
            Quality::Augmented => "+",
            Quality::HalfDiminished => "ø",
            Quality::Power => "5",
        });

        if self.major_seventh {
            s.push_str(if self.quality == Quality::Minor {
                "Maj"
            } else {
                "maj"
            });
        }
        match self.extension {
            Some(Extension::Six) => s.push('6'),
            Some(Extension::SixNine) => s.push_str("6/9"),
            Some(Extension::Seven) => s.push('7'),
            Some(Extension::Nine) => s.push('9'),
            Some(Extension::Eleven) => s.push_str("11"),
            Some(Extension::Thirteen) => s.push_str("13"),
            // Only reachable for hand-built values the parser would normalize.
            None if self.major_seventh => s.push('7'),
            None => {}
        }

        match self.sus {
            Some(Sus::Two) => s.push_str("sus2"),
            Some(Sus::Four) => s.push_str("sus4"),
            None => {}
        }
        if self.alt {
            s.push_str("alt");
        }

        if !self.alterations.is_empty() {
            let list: Vec<String> = self
                .alterations
                .iter()
                .map(|a| a.interval().to_string())
                .collect();
            if s.ends_with(|c: char| c.is_ascii_digit()) {
                s.push_str(&list.concat());
            } else {
                write!(s, "({})", list.join(","))?;
            }
        }
        for added in &self.added {
            write!(s, "add{added}")?;
        }
        for omission in &self.omitted {
            s.push_str(match omission {
                Omission::Third => "no3",
                Omission::Fifth => "no5",
            });
        }

        if let Some(bass) = self.bass {
            write!(s, "/{bass}")?;
        }

        f.write_str(&s)
    }
}

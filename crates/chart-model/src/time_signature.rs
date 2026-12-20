//! Time signatures (`4/4`, `3/4`, `6/8`, `5/4`, …).

use std::fmt;
use std::str::FromStr;

use thiserror::Error;

/// A parsed time signature. The document stores the text; this is derived from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimeSignature {
    /// Beats per bar (the top number). Chord `beats` in a bar add up to this.
    pub beats: u32,
    /// Note value of one beat (the bottom number): 1, 2, 4, 8, 16 or 32.
    pub unit: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{0:?} is not a time signature like 4/4, 3/4 or 6/8")]
pub struct TimeSignatureError(pub String);

impl FromStr for TimeSignature {
    type Err = TimeSignatureError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = || TimeSignatureError(s.to_owned());
        let (top, bottom) = s.trim().split_once('/').ok_or_else(err)?;
        let beats: u32 = top.trim().parse().map_err(|_| err())?;
        let unit: u32 = bottom.trim().parse().map_err(|_| err())?;
        if beats == 0 || !matches!(unit, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(err());
        }
        Ok(Self { beats, unit })
    }
}

impl fmt::Display for TimeSignature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.beats, self.unit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_signatures() {
        for (s, beats, unit) in [
            ("4/4", 4, 4),
            ("3/4", 3, 4),
            ("6/8", 6, 8),
            (" 5 / 4 ", 5, 4),
            ("12/8", 12, 8),
        ] {
            assert_eq!(s.parse(), Ok(TimeSignature { beats, unit }), "{s}");
        }
        assert_eq!("6/8".parse::<TimeSignature>().unwrap().to_string(), "6/8");
    }

    #[test]
    fn rejects_nonsense() {
        for s in [
            "", "4", "4/", "/4", "0/4", "4/3", "4/0", "four/4", "-4/4", "C",
        ] {
            assert!(s.parse::<TimeSignature>().is_err(), "{s:?}");
        }
    }
}

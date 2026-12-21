//! iReal Pro chord spellings to ours.
//!
//! iReal writes qualities in a short code: `^` major 7th, `-` minor, `h` half-diminished,
//! `o` diminished, `69` six-nine, `2` add 9. We write the lead-sheet spelling our parser
//! reads (`Cmaj7`, `Cm7`, `Cm7b5`, `Cdim7`, `C6/9`, `Cadd9`); everything else (`7b9`,
//! `13#11`, `7alt`, `sus`, `+`) is already the same.

/// One chord as iReal wrote it: `Bb`, `-7`, `D` for `Bb-7/D`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IRealChord {
    /// `C`, `Bb`, `F#`, or `W` for "same chord, new bass".
    pub root: String,
    pub quality: String,
    pub bass: Option<String>,
}

impl IRealChord {
    /// Our symbol for it: `Bbm7/D`.
    pub fn symbol(&self) -> String {
        let mut s = format!("{}{}", self.root, quality(&self.quality));
        if let Some(bass) = &self.bass {
            s.push('/');
            s.push_str(bass);
        }
        s
    }
}

/// Our spelling of an iReal quality.
pub fn quality(q: &str) -> String {
    if let Some(rest) = q.strip_prefix("-^") {
        return format!("mMaj{}", or_seven(rest));
    }
    if let Some(rest) = q.strip_prefix('^') {
        return format!("maj{}", or_seven(rest));
    }
    if q == "-b6" {
        return "m(b13)".to_owned();
    }
    if let Some(rest) = q.strip_prefix('-') {
        return format!("m{}", six_nine(rest));
    }
    if let Some(rest) = q.strip_prefix('h') {
        return format!("m{}b5", or_seven(rest));
    }
    if let Some(rest) = q.strip_prefix('o') {
        return format!("dim{rest}");
    }
    if q == "2" {
        return "add9".to_owned();
    }
    six_nine(q)
}

fn or_seven(rest: &str) -> &str {
    if rest.is_empty() { "7" } else { rest }
}

fn six_nine(q: &str) -> String {
    match q.strip_prefix("69") {
        Some(rest) => format!("6/9{rest}"),
        None => q.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guidetone_theory_core::ChordSymbol;

    #[test]
    fn spellings() {
        let cases = [
            ("", ""),
            ("^", "maj7"),
            ("^7", "maj7"),
            ("^9#11", "maj9#11"),
            ("-", "m"),
            ("-7", "m7"),
            ("-69", "m6/9"),
            ("-^7", "mMaj7"),
            ("-^", "mMaj7"),
            ("-b6", "m(b13)"),
            ("h", "m7b5"),
            ("h7", "m7b5"),
            ("h9", "m9b5"),
            ("o", "dim"),
            ("o7", "dim7"),
            ("69", "6/9"),
            ("2", "add9"),
            ("7b9", "7b9"),
            ("7sus", "7sus"),
            ("+", "+"),
        ];
        for (ireal, ours) in cases {
            assert_eq!(quality(ireal), ours, "{ireal:?}");
        }
        let chord = IRealChord {
            root: "Bb".into(),
            quality: "-7".into(),
            bass: Some("D".into()),
        };
        assert_eq!(chord.symbol(), "Bbm7/D");
    }

    /// Every quality iReal Pro offers comes out as a symbol we can read, except
    /// `7susadd3` (a sus chord with its 3rd too), which is reported.
    #[test]
    fn every_ireal_quality_parses() {
        let qualities = [
            "5", "2", "add9", "+", "o", "h", "sus", "^", "-", "^7", "-7", "7", "7sus", "h7", "o7",
            "^9", "^13", "6", "69", "^7#11", "^9#11", "^7#5", "-6", "-69", "-^7", "-^9", "-9",
            "-11", "-7b5", "h9", "-b6", "-#5", "9", "7b9", "7#9", "7#11", "7b5", "7#5", "9#11",
            "9b5", "9#5", "7b13", "7#9#5", "7#9b5", "7#9#11", "7b9#11", "7b9b5", "7b9#5", "7b9#9",
            "7b9b13", "7alt", "13", "13#11", "13b9", "13#9", "7b9sus", "9sus", "13sus", "7b13sus",
            "11",
        ];
        for q in qualities {
            let symbol = format!("C{}", quality(q));
            assert!(ChordSymbol::parse(&symbol).is_ok(), "{q:?} → {symbol:?}");
        }
        assert!(ChordSymbol::parse(&format!("C{}", quality("7susadd3"))).is_err());
    }
}

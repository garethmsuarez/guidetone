//! A chord symbol broken into the pieces a lead sheet sets differently: the root at full
//! size, the quality beside it, and the extension and its modifiers raised. Renderers use
//! this instead of re-parsing symbols; [`Display`](std::fmt::Display) builds the
//! canonical text from it, so the two always agree.

use std::fmt::Write as _;

use super::{ChordSymbol, Extension, Omission, Quality, Sus};

/// The parts of a chord symbol, in canonical ASCII spelling (`b`/`#`, `m`, `dim`, `+`,
/// `ø`). Concatenated in field order (see [`ChordParts::canonical`]) they give the
/// canonical symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "specta", derive(serde::Serialize, specta::Type))]
pub struct ChordParts {
    /// `"C"`, `"Bb"`, `"F#"`.
    pub root: String,
    /// `""` (major), `"m"`, `"dim"`, `"+"`, `"ø"` or `"5"` (power chord).
    pub quality: String,
    /// `""`, `"maj"`, or `"Maj"` after a minor quality (`CmMaj7`).
    pub major_seventh: String,
    /// `""`, `"6"`, `"6/9"`, `"7"`, `"9"`, `"11"` or `"13"`.
    pub extension: String,
    /// `"sus2"` or `"sus4"`, if suspended.
    pub sus: Option<String>,
    /// `C7alt`.
    pub alt: bool,
    /// Altered tones in canonical order: `"b5"`, `"#5"`, `"b9"`, `"#9"`, `"#11"`, `"b13"`.
    pub alterations: Vec<String>,
    /// Added tones without the `add`: `"9"`, `"11"`.
    pub added: Vec<String>,
    /// Omitted chord tones: `"3"`, `"5"`.
    pub omitted: Vec<String>,
    /// Slash bass note: `"G"` in `C/G`.
    pub bass: Option<String>,
    /// The chord's notes spelled from the root, e.g. `["C", "E", "G", "Bb"]`.
    pub notes: Vec<String>,
}

impl ChordSymbol {
    /// This chord as [`ChordParts`].
    pub fn parts(&self) -> ChordParts {
        ChordParts {
            root: self.root.to_string(),
            quality: match self.quality {
                Quality::Major => "",
                Quality::Minor => "m",
                Quality::Diminished => "dim",
                Quality::Augmented => "+",
                Quality::HalfDiminished => "ø",
                Quality::Power => "5",
            }
            .to_owned(),
            major_seventh: match (self.major_seventh, self.quality) {
                (false, _) => "",
                (true, Quality::Minor) => "Maj",
                (true, _) => "maj",
            }
            .to_owned(),
            extension: match self.extension {
                Some(Extension::Six) => "6",
                Some(Extension::SixNine) => "6/9",
                Some(Extension::Seven) => "7",
                Some(Extension::Nine) => "9",
                Some(Extension::Eleven) => "11",
                Some(Extension::Thirteen) => "13",
                // Only reachable for hand-built values the parser would normalize.
                None if self.major_seventh => "7",
                None => "",
            }
            .to_owned(),
            sus: self.sus.map(|s| {
                match s {
                    Sus::Two => "sus2",
                    Sus::Four => "sus4",
                }
                .to_owned()
            }),
            alt: self.alt,
            alterations: self
                .alterations
                .iter()
                .map(|a| a.interval().to_string())
                .collect(),
            added: self.added.iter().map(ToString::to_string).collect(),
            omitted: self
                .omitted
                .iter()
                .map(|o| {
                    match o {
                        Omission::Third => "3",
                        Omission::Fifth => "5",
                    }
                    .to_owned()
                })
                .collect(),
            bass: self.bass.map(|b| b.to_string()),
            notes: self.notes().iter().map(ToString::to_string).collect(),
        }
    }
}

impl ChordParts {
    /// The canonical symbol: alterations inline after a number (`C7b9#11`), in
    /// parentheses otherwise (`C(b5)`, since `Cb5` would read as C-flat 5).
    pub fn canonical(&self) -> String {
        let mut s = String::new();
        s.push_str(&self.root);
        s.push_str(&self.quality);
        s.push_str(&self.major_seventh);
        s.push_str(&self.extension);
        if let Some(sus) = &self.sus {
            s.push_str(sus);
        }
        if self.alt {
            s.push_str("alt");
        }
        if !self.alterations.is_empty() {
            if s.ends_with(|c: char| c.is_ascii_digit()) {
                s.push_str(&self.alterations.concat());
            } else {
                let _ = write!(s, "({})", self.alterations.join(","));
            }
        }
        for added in &self.added {
            let _ = write!(s, "add{added}");
        }
        for omitted in &self.omitted {
            let _ = write!(s, "no{omitted}");
        }
        if let Some(bass) = &self.bass {
            let _ = write!(s, "/{bass}");
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(symbol: &str) -> ChordParts {
        ChordSymbol::parse(symbol).unwrap().parts()
    }

    #[test]
    fn splits_into_parts() {
        let p = parts("Bbø7");
        assert_eq!((p.root.as_str(), p.quality.as_str()), ("Bb", "ø"));
        assert_eq!(p.extension, "7");
        assert!(p.alterations.is_empty());

        // m7b5 stays as written: minor, 7, b5.
        let p = parts("Bbm7b5");
        assert_eq!((p.quality.as_str(), p.extension.as_str()), ("m", "7"));
        assert_eq!(p.alterations, ["b5"]);

        let p = parts("Ebm(maj7)");
        assert_eq!((p.quality.as_str(), p.major_seventh.as_str()), ("m", "Maj"));
        assert_eq!(p.extension, "7");

        let p = parts("D7(b9,b13)/F#");
        assert_eq!(p.alterations, ["b9", "b13"]);
        assert_eq!(p.bass.as_deref(), Some("F#"));

        let p = parts("G13sus");
        assert_eq!(p.sus.as_deref(), Some("sus4"));

        let p = parts("F7alt");
        assert!(p.alt);
        assert_eq!(p.notes[0], "F");

        let p = parts("Cadd9no3");
        assert_eq!(
            (p.added.clone(), p.omitted.clone()),
            (vec!["9".to_owned()], vec!["3".to_owned()])
        );
    }

    #[test]
    fn canonical_matches_display() {
        for symbol in [
            "C",
            "Cm7",
            "Cmaj7#11",
            "C°7",
            "Bø7",
            "C+7",
            "C5",
            "C6/9",
            "EbmMaj7",
            "C(b5)",
            "C7b9#11",
            "C7alt",
            "G13sus4",
            "Cadd9",
            "Cno3",
            "D7b9b13/F#",
            "Cm11",
            "C9sus4",
        ] {
            let chord = ChordSymbol::parse(symbol).unwrap();
            assert_eq!(chord.parts().canonical(), chord.to_string(), "{symbol}");
        }
    }
}

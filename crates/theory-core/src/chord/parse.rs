//! Hand-written recursive-descent parser for chord symbols.
//!
//! ```text
//! symbol     := root quality? marker? number? modifier* ('/' note)?
//! root, note := A–G ('#' | '♯' | '𝄪' | 'b' | '♭' | '𝄫'){0,2}     (one direction, at most double)
//! quality    := '-' | '−' | 'm' | 'mi' | 'min' | 'dim' | 'o' | '°' | 'º' | 'aug' | '+' | 'ø' | 'Ø'
//! marker     := 'maj' (any case) | 'ma' before a digit | 'M' | 'Δ' | '∆'     (major seventh)
//! number     := '5' | '6' | '69' | '6/9' | '7' | '9' | '11' | '13'
//! modifier   := alteration | 'add' sign? degree | 'sus' ('2' | '4')? | 'alt'
//!             | ('no' | 'omit') ('3' | '5') | '(' item ((',' | ' ') item)* ')'
//! item       := modifier | marker '7'?                (e.g. `Cm(maj7)`)
//! alteration := sign ('5' | '9' | '11' | '13')       (b5 #5 b9 #9 #11 b13 only)
//! sign       := 'b' | '♭' | '-' | '−' | '#' | '♯' | '+'
//! ```
//!
//! The marker without a number means maj7 when it is `Δ` or follows a minor quality
//! (`CΔ`, `C-Δ`, `CmMaj`), and plain major otherwise (`CM`, `Cmaj` = C triad). With 6 it
//! only means "major" (`CM6` = `C6`). Positions in errors count Unicode scalar values
//! (chars) from the start of the input.

use thiserror::Error;

use super::{Alteration, ChordSymbol, Extension, Omission, Quality, Sus};
use crate::interval::Interval;
use crate::pitch::{Letter, NoteName};

/// A chord symbol that could not be parsed, and where.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{kind} (at position {position})")]
pub struct ParseError {
    pub kind: ParseErrorKind,
    /// Index of the offending char in the input (0-based, in chars, not bytes).
    pub position: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ParseErrorKind {
    #[error("empty chord symbol")]
    Empty,
    #[error("expected a root note A–G")]
    ExpectedRoot,
    #[error("expected a bass note A–G after '/'")]
    ExpectedBass,
    #[error("unexpected {0:?}")]
    Unexpected(char),
    #[error("unexpected end of chord symbol")]
    UnexpectedEnd,
    #[error("expected 5, 9, 11 or 13 after the accidental")]
    ExpectedDegree,
    #[error("{0} is not a supported alteration (use b5, #5, b9, #9, #11 or b13)")]
    UnsupportedAlteration(String),
    #[error("'add' must be followed by 2, 4, 6, 9, 11 or 13")]
    BadAdd,
    #[error("'no' or 'omit' must be followed by 3 or 5")]
    BadOmit,
    #[error("'(' is never closed")]
    UnclosedParen,
    #[error("empty '()'")]
    EmptyParens,
    #[error("{0} appears more than once")]
    Duplicate(String),
    #[error("{0}")]
    Invalid(&'static str),
}

pub(super) fn parse(input: &str) -> Result<ChordSymbol, ParseError> {
    let offset = input.chars().take_while(|c| c.is_whitespace()).count();
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ParseError {
            kind: ParseErrorKind::Empty,
            position: 0,
        });
    }
    Parser {
        chars: trimmed.chars().collect(),
        pos: 0,
        offset,
    }
    .symbol()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Marker {
    Word,
    Delta,
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
    /// Leading whitespace trimmed off, added back to error positions.
    offset: usize,
}

impl Parser {
    fn symbol(mut self) -> Result<ChordSymbol, ParseError> {
        let root = self
            .note()
            .ok_or_else(|| self.err(ParseErrorKind::ExpectedRoot))?;
        let quality = self.quality();
        let mut chord = ChordSymbol::new(root, quality);

        let marker_pos = self.pos;
        let marker = self.marker();
        if marker.is_some() && quality == Quality::HalfDiminished {
            return Err(self.err_at(
                ParseErrorKind::Invalid("ø already has a minor 7th, so it can't take maj7"),
                marker_pos,
            ));
        }
        self.number(&mut chord, marker)?;

        while let Some(c) = self.peek() {
            match c {
                '/' => {
                    self.pos += 1;
                    chord.bass = Some(
                        self.note()
                            .ok_or_else(|| self.err(ParseErrorKind::ExpectedBass))?,
                    );
                    if !self.at_end() {
                        return Err(self.unexpected());
                    }
                }
                '(' => self.paren_list(&mut chord)?,
                _ => self.modifier(&mut chord, false)?,
            }
        }

        normalize(&mut chord);
        chord
            .validate()
            .map_err(|msg| self.err_at(ParseErrorKind::Invalid(msg), 0))?;
        Ok(chord)
    }

    fn note(&mut self) -> Option<NoteName> {
        let letter = Letter::from_char(self.peek()?)?;
        self.pos += 1;
        let mut accidental: i8 = 0;
        while let Some(c) = self.peek() {
            let step: i8 = match c {
                '#' | '♯' => 1,
                'b' | '♭' => -1,
                '𝄪' => 2,
                '𝄫' => -2,
                _ => break,
            };
            let mixed = accidental != 0 && step.signum() != accidental.signum();
            if mixed || (accidental + step).abs() > 2 {
                break;
            }
            accidental += step;
            self.pos += 1;
        }
        Some(NoteName::new(letter, accidental))
    }

    fn quality(&mut self) -> Quality {
        match self.peek() {
            Some('-' | '−') => {
                self.pos += 1;
                Quality::Minor
            }
            // `maj7` and `ma7` start with m but are the major-seventh marker.
            Some('m') if !self.at_maj_word() => {
                self.pos += 1;
                if !self.eat("in") {
                    self.eat("i");
                }
                Quality::Minor
            }
            Some('o' | '°' | 'º') => {
                self.pos += 1;
                Quality::Diminished
            }
            Some('+') => {
                self.pos += 1;
                Quality::Augmented
            }
            Some('ø' | 'Ø') => {
                self.pos += 1;
                Quality::HalfDiminished
            }
            _ if self.eat("dim") => Quality::Diminished,
            _ if self.eat("aug") => Quality::Augmented,
            _ => Quality::Major,
        }
    }

    fn at_maj_word(&self) -> bool {
        let is = |n: usize, lower: char| {
            self.peek_at(n)
                .is_some_and(|c| c.to_ascii_lowercase() == lower)
        };
        is(0, 'm')
            && is(1, 'a')
            && (is(2, 'j') || self.peek_at(2).is_some_and(|c| c.is_ascii_digit()))
    }

    fn marker(&mut self) -> Option<Marker> {
        if self.eat_ignore_case("maj") {
            return Some(Marker::Word);
        }
        if self.at_maj_word() {
            self.pos += 2; // `ma` before a digit
            return Some(Marker::Word);
        }
        match self.peek()? {
            'M' => {
                self.pos += 1;
                Some(Marker::Word)
            }
            'Δ' | '∆' => {
                self.pos += 1;
                Some(Marker::Delta)
            }
            _ => None,
        }
    }

    fn number(
        &mut self,
        chord: &mut ChordSymbol,
        marker: Option<Marker>,
    ) -> Result<(), ParseError> {
        let start = self.pos;
        let extension = if self.eat("6/9") || self.eat("69") {
            Some(Extension::SixNine)
        } else if self.eat("6") {
            Some(Extension::Six)
        } else if self.eat("7") {
            Some(Extension::Seven)
        } else if self.eat("9") {
            Some(Extension::Nine)
        } else if self.eat("11") {
            Some(Extension::Eleven)
        } else if self.eat("13") {
            Some(Extension::Thirteen)
        } else if self.eat("5") {
            if chord.quality != Quality::Major || marker.is_some() {
                return Err(self.err_at(
                    ParseErrorKind::Invalid("a power chord (5) takes no quality"),
                    start,
                ));
            }
            chord.quality = Quality::Power;
            return Ok(());
        } else if let Some(d) = self.peek().filter(char::is_ascii_digit) {
            return Err(self.err(ParseErrorKind::Unexpected(d)));
        } else {
            None
        };

        chord.extension = extension;
        match (marker, extension) {
            (None, _) | (Some(_), Some(Extension::Six | Extension::SixNine)) => {}
            (Some(_), Some(_)) => chord.major_seventh = true,
            (Some(Marker::Delta), None) => {
                chord.major_seventh = true;
                chord.extension = Some(Extension::Seven);
            }
            (Some(Marker::Word), None) => {
                if chord.quality == Quality::Minor {
                    chord.major_seventh = true;
                    chord.extension = Some(Extension::Seven);
                }
            }
        }
        Ok(())
    }

    fn paren_list(&mut self, chord: &mut ChordSymbol) -> Result<(), ParseError> {
        let open = self.pos;
        self.pos += 1;
        let mut items = 0;
        loop {
            match self.peek() {
                None => return Err(self.err_at(ParseErrorKind::UnclosedParen, open)),
                Some(')') => {
                    self.pos += 1;
                    return if items == 0 {
                        Err(self.err_at(ParseErrorKind::EmptyParens, open))
                    } else {
                        Ok(())
                    };
                }
                Some(',' | ' ') if items > 0 => self.pos += 1,
                Some(_) => {
                    self.modifier(chord, true)?;
                    items += 1;
                }
            }
        }
    }

    fn modifier(&mut self, chord: &mut ChordSymbol, in_parens: bool) -> Result<(), ParseError> {
        let start = self.pos;

        if self.eat("sus") {
            let sus = if self.eat("2") {
                Sus::Two
            } else {
                self.eat("4");
                Sus::Four
            };
            if chord.sus.replace(sus).is_some() {
                return Err(self.duplicate(start));
            }
        } else if self.eat("add") {
            let sign = self.sign().unwrap_or(0);
            let interval = self
                .degree()
                .filter(|n| matches!(n, 2 | 4 | 6 | 9 | 11 | 13))
                .map(|n| Interval::new(n, sign))
                .ok_or_else(|| self.err_at(ParseErrorKind::BadAdd, start))?;
            if !chord.added.insert(interval) {
                return Err(self.duplicate(start));
            }
        } else if self.eat("no") || self.eat("omit") {
            let omission = if self.eat("3") {
                Omission::Third
            } else if self.eat("5") {
                Omission::Fifth
            } else {
                return Err(self.err_at(ParseErrorKind::BadOmit, start));
            };
            if !chord.omitted.insert(omission) {
                return Err(self.duplicate(start));
            }
        } else if self.eat("alt") {
            if std::mem::replace(&mut chord.alt, true) {
                return Err(self.duplicate(start));
            }
        } else if let Some(sign) = self.sign() {
            let number = self
                .degree()
                .ok_or_else(|| self.err(ParseErrorKind::ExpectedDegree))?;
            let alteration =
                Alteration::from_interval(Interval::new(number, sign)).ok_or_else(|| {
                    self.err_at(
                        ParseErrorKind::UnsupportedAlteration(self.text(start)),
                        start,
                    )
                })?;
            if !chord.alterations.insert(alteration) {
                return Err(self.duplicate(start));
            }
        } else if in_parens && self.marker().is_some() {
            // `Cm(maj7)`: the 7 is optional, the marker always means major seventh here.
            self.eat("7");
            chord.major_seventh = true;
            chord.extension.get_or_insert(Extension::Seven);
        } else {
            return Err(self.unexpected());
        }
        Ok(())
    }

    fn sign(&mut self) -> Option<i8> {
        let sign = match self.peek()? {
            'b' | '♭' | '-' | '−' => -1,
            '#' | '♯' | '+' => 1,
            _ => return None,
        };
        self.pos += 1;
        Some(sign)
    }

    fn degree(&mut self) -> Option<u8> {
        if self.eat("11") {
            return Some(11);
        }
        if self.eat("13") {
            return Some(13);
        }
        let digit = self.peek()?.to_digit(10).filter(|&d| d > 0)?;
        self.pos += 1;
        Some(digit as u8)
    }

    // --- cursor helpers -------------------------------------------------------------

    fn peek(&self) -> Option<char> {
        self.peek_at(0)
    }

    fn peek_at(&self, n: usize) -> Option<char> {
        self.chars.get(self.pos + n).copied()
    }

    fn at_end(&self) -> bool {
        self.pos >= self.chars.len()
    }

    fn eat(&mut self, s: &str) -> bool {
        self.eat_by(s, |a, b| a == b)
    }

    fn eat_ignore_case(&mut self, s: &str) -> bool {
        self.eat_by(s, |a, b| a.eq_ignore_ascii_case(&b))
    }

    fn eat_by(&mut self, s: &str, eq: impl Fn(char, char) -> bool) -> bool {
        let rest = &self.chars[self.pos..];
        let n = s.chars().count();
        if rest.len() >= n && s.chars().zip(rest).all(|(a, &b)| eq(a, b)) {
            self.pos += n;
            true
        } else {
            false
        }
    }

    fn text(&self, start: usize) -> String {
        self.chars[start..self.pos].iter().collect()
    }

    fn err(&self, kind: ParseErrorKind) -> ParseError {
        self.err_at(kind, self.pos)
    }

    fn err_at(&self, kind: ParseErrorKind, pos: usize) -> ParseError {
        ParseError {
            kind,
            position: self.offset + pos,
        }
    }

    fn unexpected(&self) -> ParseError {
        self.err(match self.peek() {
            Some(c) => ParseErrorKind::Unexpected(c),
            None => ParseErrorKind::UnexpectedEnd,
        })
    }

    fn duplicate(&self, start: usize) -> ParseError {
        self.err_at(ParseErrorKind::Duplicate(self.text(start)), start)
    }
}

/// Collapses spellings that mean the same chord, so equal chords compare equal.
fn normalize(chord: &mut ChordSymbol) {
    if chord.extension.is_none() && (chord.quality == Quality::HalfDiminished || chord.alt) {
        chord.extension = Some(Extension::Seven);
    }
    if chord.extension == Some(Extension::Six) && chord.added.remove(&Interval::new(9, 0)) {
        chord.extension = Some(Extension::SixNine);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn parse_ok(s: &str) -> ChordSymbol {
        parse(s).unwrap_or_else(|e| panic!("{s:?} failed to parse: {e}"))
    }

    fn spelled(c: &ChordSymbol) -> String {
        c.notes()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Each row: equivalent spellings, canonical form, spelled chord tones.
    /// This is the grammar table from docs/kord-evaluation.md, plus more.
    const TABLE: &[(&[&str], &str, &str)] = &[
        (&["C", "CM", "Cmaj", "CMaj"], "C", "C E G"),
        (&["Cm", "C-", "Cmi", "Cmin", "C−"], "Cm", "C Eb G"),
        (&["Cm7", "C-7", "Cmi7", "Cmin7"], "Cm7", "C Eb G Bb"),
        (
            &[
                "Cmaj7", "CM7", "CΔ7", "CΔ", "C∆7", "Cma7", "CMaj7", "CMAJ7", "CMa7",
            ],
            "Cmaj7",
            "C E G B",
        ),
        (&["Cmaj9", "CΔ9", "CM9"], "Cmaj9", "C E G B D"),
        (&["Cmaj13", "CΔ13"], "Cmaj13", "C E G B D A"),
        (&["C6", "CM6", "Cmaj6"], "C6", "C E G A"),
        (&["C6/9", "C69", "C6add9", "C6(add9)"], "C6/9", "C E G A D"),
        (&["Cm6", "C-6"], "Cm6", "C Eb G A"),
        (&["Cm6/9", "C-69"], "Cm6/9", "C Eb G A D"),
        (&["C7"], "C7", "C E G Bb"),
        (&["C9"], "C9", "C E G Bb D"),
        (&["C11"], "C11", "C G Bb D F"),
        (&["C13"], "C13", "C E G Bb D A"),
        (&["Cm9", "C-9"], "Cm9", "C Eb G Bb D"),
        (&["Cm11", "C-11"], "Cm11", "C Eb G Bb D F"),
        (&["Cm13"], "Cm13", "C Eb G Bb D F A"),
        (&["Cdim", "Co", "C°"], "Cdim", "C Eb Gb"),
        (&["Cdim7", "Co7", "C°7", "Cº7"], "Cdim7", "C Eb Gb Bbb"),
        (&["C+", "Caug"], "C+", "C E G#"),
        (&["C+7", "Caug7"], "C+7", "C E G# Bb"),
        (&["C+maj7", "CaugMaj7", "C+Δ7", "C+Δ"], "C+maj7", "C E G# B"),
        (&["C7#5", "C7+5", "C7(#5)"], "C7#5", "C E G# Bb"),
        (&["Cø", "Cø7", "CØ7", "CØ"], "Cø7", "C Eb Gb Bb"),
        (&["Cø9"], "Cø9", "C Eb Gb Bb D"),
        (
            &["Cm7b5", "C-7b5", "Cm7(b5)", "Cmi7-5", "Cm7♭5"],
            "Cm7b5",
            "C Eb Gb Bb",
        ),
        (&["Csus", "Csus4"], "Csus4", "C F G"),
        (&["Csus2"], "Csus2", "C D G"),
        (&["C7sus4", "C7sus"], "C7sus4", "C F G Bb"),
        (&["C9sus4", "C9sus"], "C9sus4", "C F G Bb D"),
        (&["C13sus4"], "C13sus4", "C F G Bb D A"),
        (&["Cmaj7sus4"], "Cmaj7sus4", "C F G B"),
        (&["C7b9", "C7-9", "C7(b9)", "C7♭9"], "C7b9", "C E G Bb Db"),
        (&["C7#9", "C7+9", "C7♯9"], "C7#9", "C E G Bb D#"),
        (&["C7#11", "C7(#11)"], "C7#11", "C E G Bb F#"),
        (&["C7b13"], "C7b13", "C E G Bb Ab"),
        (&["C7b5", "C7-5"], "C7b5", "C E Gb Bb"),
        (&["C9#11"], "C9#11", "C E G Bb D F#"),
        (&["C13#11", "C13(#11)"], "C13#11", "C E G Bb D F# A"),
        (&["C13b9"], "C13b9", "C E G Bb Db A"),
        (
            &[
                "C7b9#11",
                "C7#11b9",
                "C7(b9,#11)",
                "C7(#11,b9)",
                "C7(b9)(#11)",
                "C7(b9 #11)",
                "C7(b9, #11)",
                "C7b9(#11)",
            ],
            "C7b9#11",
            "C E G Bb Db F#",
        ),
        (&["C7#9b13", "C7(#9,b13)"], "C7#9b13", "C E G Bb D# Ab"),
        (&["C7b9b13"], "C7b9b13", "C E G Bb Db Ab"),
        (&["C7alt", "Calt", "C7(alt)"], "C7alt", "C E Bb Db D# F# Ab"),
        (&["Cadd9", "C(add9)"], "Cadd9", "C E G D"),
        (&["Cadd2"], "Cadd2", "C D E G"),
        (&["Cmadd9", "Cm(add9)", "C-add9"], "Cmadd9", "C Eb G D"),
        (&["C7add13"], "C7add13", "C E G Bb A"),
        (
            &[
                "CmMaj7", "Cm(maj7)", "CmΔ7", "C-Δ7", "C-Δ", "CmM7", "CminMaj7", "Cmmaj7", "CmMaj",
                "C-(Δ)",
            ],
            "CmMaj7",
            "C Eb G B",
        ),
        (&["CmMaj9", "C-Δ9"], "CmMaj9", "C Eb G B D"),
        (
            &["Cmaj7#11", "CΔ7#11", "CΔ#11", "CΔ(#11)"],
            "Cmaj7#11",
            "C E G B F#",
        ),
        (&["Cmaj7#5", "CΔ7#5"], "Cmaj7#5", "C E G# B"),
        (&["C5"], "C5", "C G"),
        (
            &["C7no5", "C7(no5)", "C7omit5", "C7(omit5)"],
            "C7no5",
            "C E Bb",
        ),
        (&["C7no3"], "C7no3", "C G Bb"),
        (&["C(b5)"], "C(b5)", "C E Gb"),
        (&["Cdim(b9)"], "Cdim(b9)", "C Eb Gb Db"),
        (&["C/E"], "C/E", "C E G"),
        (&["Cm7/Bb", "C-7/B♭"], "Cm7/Bb", "C Eb G Bb"),
        (&["C6/9/E"], "C6/9/E", "C E G A D"),
        (&["Dbmaj7/F", "D♭Δ7/F", "D♭maj7/F"], "Dbmaj7/F", "Db F Ab C"),
        (&["Bb7", "B♭7"], "Bb7", "Bb D F Ab"),
        (&["F#m7", "F♯m7", "F♯-7"], "F#m7", "F# A C# E"),
        (&["Ebmaj7#11"], "Ebmaj7#11", "Eb G Bb D A"),
        (&["Gbm7b5"], "Gbm7b5", "Gb Bbb Dbb Fb"),
        (&["Cb9"], "Cb9", "Cb Eb Gb Bbb Db"),
        (&["F##", "F𝄪"], "F##", "F## A## C##"),
        (&["Bbbdim7", "B𝄫dim7"], "Bbbdim7", "Bbb Dbb Fbb Abbb"),
        (&["E7#9"], "E7#9", "E G# B D F##"),
        (&["  Cm7  ", "\tCm7"], "Cm7", "C Eb G Bb"),
    ];

    #[test]
    fn grammar_table() {
        for &(spellings, canonical, notes) in TABLE {
            let expected = parse_ok(canonical);
            assert_eq!(
                expected.to_string(),
                canonical,
                "canonical form of {canonical}"
            );
            assert_eq!(spelled(&expected), notes, "notes of {canonical}");
            for &s in spellings {
                assert_eq!(parse_ok(s), expected, "{s:?} should equal {canonical}");
            }
        }
    }

    #[test]
    fn deliberate_notation_stays_distinct() {
        // Same pitches, different symbols: the AST keeps the musician's choice.
        assert_ne!(parse_ok("Cm7b5"), parse_ok("Cø7"));
        assert_eq!(
            parse_ok("Cm7b5").pitch_classes(),
            parse_ok("Cø7").pitch_classes()
        );
        assert_ne!(parse_ok("C7#5"), parse_ok("C+7"));
        assert_ne!(parse_ok("C11"), parse_ok("C9sus4"));
        assert_eq!(
            parse_ok("C11").pitch_classes(),
            parse_ok("C9sus4").pitch_classes()
        );
    }

    #[test]
    fn slash_bass_is_in_pitch_classes_but_not_notes() {
        let c = parse_ok("C/Bb");
        assert_eq!(spelled(&c), "C E G");
        assert_eq!(c.pitch_classes().len(), 4);
        assert_eq!(parse_ok("C/E").pitch_classes().len(), 3);
    }

    #[test]
    fn errors() {
        use ParseErrorKind::*;
        let cases: &[(&str, ParseErrorKind, usize)] = &[
            ("", Empty, 0),
            ("   ", Empty, 0),
            ("H7", ExpectedRoot, 0),
            ("c7", ExpectedRoot, 0),
            ("7", ExpectedRoot, 0),
            ("C/", ExpectedBass, 2),
            ("C/9", ExpectedBass, 2),
            ("C7/E/G", Unexpected('/'), 4),
            ("C8", Unexpected('8'), 1),
            ("C79", Unexpected('9'), 2),
            ("Cmaj7x", Unexpected('x'), 5),
            ("C7 b9", Unexpected(' '), 2),
            ("C7+", ExpectedDegree, 3),
            ("C7b7", UnsupportedAlteration("b7".into()), 2),
            ("C7#13", UnsupportedAlteration("#13".into()), 2),
            ("Cadd8", BadAdd, 1),
            ("Cadd", BadAdd, 1),
            ("C7no7", BadOmit, 2),
            ("C7(b9", UnclosedParen, 2),
            ("C7()", EmptyParens, 2),
            ("C7b9b9", Duplicate("b9".into()), 4),
            ("C7(b9,b9)", Duplicate("b9".into()), 6),
            ("Csus4sus2", Duplicate("sus2".into()), 5),
            ("  H", ExpectedRoot, 2),
        ];
        for (input, kind, position) in cases {
            let err = parse(input).expect_err(input);
            assert_eq!(
                (&err.kind, err.position),
                (kind, *position),
                "{input:?}: {err}"
            );
        }
    }

    #[test]
    fn invalid_combinations() {
        for input in [
            "Cm5",
            "CΔ5",
            "C5b9",
            "C5/E7",
            "CøΔ7",
            "Cø6",
            "Cmsus4",
            "Cdimsus",
            "Cmaj7alt",
            "C9alt",
            "Cm7alt",
            "C7altb9",
            "C7sus4alt",
        ] {
            assert!(parse(input).is_err(), "{input:?} should be rejected");
        }
        assert!(matches!(
            parse("C9alt").unwrap_err().kind,
            ParseErrorKind::Invalid(_)
        ));
    }

    #[test]
    fn from_str_and_error_display() {
        let c: ChordSymbol = "F7b9".parse().unwrap();
        assert_eq!(c.to_string(), "F7b9");
        let err = "C7#13".parse::<ChordSymbol>().unwrap_err();
        assert_eq!(
            err.to_string(),
            "#13 is not a supported alteration (use b5, #5, b9, #9, #11 or b13) (at position 2)"
        );
    }

    fn symbol_strategy() -> impl Strategy<Value = String> {
        use prop::sample::select;
        let root = select(vec!["C", "Db", "F#", "Bb", "E♭", "G♯", "B", "Cb", "F𝄪"]);
        let quality = select(vec![
            "", "", "m", "-", "mi", "min", "dim", "o", "°", "aug", "+", "ø", "maj", "M", "Δ",
            "mMaj", "-Δ", "ma",
        ]);
        let number = select(vec![
            "", "", "5", "6", "69", "6/9", "7", "7", "9", "11", "13",
        ]);
        let modifier = select(vec![
            "b5", "#5", "b9", "#9", "#11", "b13", "-9", "+5", "sus", "sus2", "sus4", "add9",
            "add#11", "addb9", "add2", "add13", "alt", "no5", "no3", "(b9,#11)", "(add9)",
            "(maj7)", "(b13)", "(#9 b13)",
        ]);
        let bass = select(vec!["", "", "/E", "/Bb", "/G#", "/F𝄪"]);
        (
            root,
            quality,
            number,
            prop::collection::vec(modifier, 0..4),
            bass,
        )
            .prop_map(|(r, q, n, m, b)| format!("{r}{q}{n}{}{b}", m.concat()))
    }

    proptest! {
        #[test]
        fn canonical_form_round_trips(input in symbol_strategy()) {
            if let Ok(chord) = parse(&input) {
                let printed = chord.to_string();
                prop_assert_eq!(parse(&printed), Ok(chord), "{} printed as {}", input, printed);
            }
        }

        #[test]
        fn notes_match_tones(input in symbol_strategy()) {
            if let Ok(chord) = parse(&input) {
                let tones = chord.tones();
                prop_assert_eq!(tones.first(), Some(&Interval::ROOT));
                for (tone, note) in tones.iter().zip(chord.notes()) {
                    let expected = (chord.root.pitch_class().value() as i32 + tone.semitones())
                        .rem_euclid(12);
                    prop_assert_eq!(note.pitch_class().value() as i32, expected);
                }
            }
        }

        #[test]
        fn never_panics(input in "\\PC{0,16}") {
            let _ = parse(&input);
        }

        #[test]
        fn never_panics_on_chordlike_noise(
            input in "[A-Gb#♭♯𝄪𝄫mMajdiugsnoltø°Δ+\\-−0-9(), /]{0,14}"
        ) {
            let _ = parse(&input);
        }
    }

    #[test]
    fn strategy_mostly_produces_valid_chords() {
        // Guard against the round-trip property passing vacuously.
        use proptest::strategy::ValueTree;
        use proptest::test_runner::TestRunner;
        let mut runner = TestRunner::deterministic();
        let strategy = symbol_strategy();
        let ok = (0..1000)
            .filter(|_| {
                let s = strategy.new_tree(&mut runner).unwrap().current();
                parse(&s).is_ok()
            })
            .count();
        assert!(ok > 250, "only {ok}/1000 generated symbols parsed");
    }
}

//! One bar as written in the chart text format: `Cm7 F7`, `Cm7(3) F7(1)` or `%`. Shared
//! by the whole-chart parser and printer, and public so an editor can take one bar of
//! typed text with exactly the same rules.

use serde::{Deserialize, Serialize};

use super::ChartParseErrorKind as Kind;
use crate::time_signature::TimeSignature;

/// A chord in a bar cell: its symbol as written and how many beats it lasts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct BarChord {
    pub symbol: String,
    pub beats: u32,
}

/// What a bar cell says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BarCell {
    /// `%`: play the previous bar again.
    Repeat,
    /// These chords, beats resolved (an empty list is a bar with no chord written).
    Chords { chords: Vec<BarChord> },
}

/// Parses one bar cell (the text between two `|`). Chords without `(n)` share the beats
/// the explicit ones leave, evenly.
pub fn parse_bar_cell(cell: &str, time: TimeSignature) -> Result<BarCell, Kind> {
    let tokens: Vec<&str> = cell.split_whitespace().collect();
    if tokens.contains(&"%") {
        return if tokens.len() > 1 {
            Err(Kind::RepeatWithChords)
        } else {
            Ok(BarCell::Repeat)
        };
    }

    let parsed = tokens
        .iter()
        .map(|t| split_beats(t))
        .collect::<Result<Vec<_>, _>>()?;
    let given: u32 = parsed.iter().filter_map(|&(_, b)| b).sum();
    let unspecified = parsed.iter().filter(|(_, b)| b.is_none()).count();
    let share = if unspecified == 0 {
        0
    } else {
        let left = time
            .beats
            .checked_sub(given)
            .filter(|&l| l > 0)
            .ok_or(Kind::NoBeatsLeft { beats: time.beats })?;
        let n = u32::try_from(unspecified).unwrap_or(u32::MAX);
        if left % n != 0 {
            return Err(Kind::UnevenSplit {
                beats: left,
                chords: unspecified,
            });
        }
        left / n
    };
    Ok(BarCell::Chords {
        chords: parsed
            .into_iter()
            .map(|(symbol, beats)| BarChord {
                symbol: symbol.to_owned(),
                beats: beats.unwrap_or(share),
            })
            .collect(),
    })
}

/// Writes chords as a bar cell, giving beats only when they aren't an even split. Fails
/// (with the chord's index) for a chord the format can't express.
pub(super) fn format_chords<'a>(
    chords: impl ExactSizeIterator<Item = (&'a str, u32)> + Clone,
    time: TimeSignature,
) -> Result<String, (usize, String)> {
    let n = u32::try_from(chords.len()).unwrap_or(u32::MAX);
    let mut all = chords.clone();
    let even = all.next().is_some_and(|(_, first)| {
        first.checked_mul(n) == Some(time.beats) && all.all(|(_, b)| b == first)
    });
    let mut tokens = Vec::with_capacity(chords.len());
    for (i, (symbol, beats)) in chords.enumerate() {
        if symbol.is_empty()
            || symbol == "%"
            || symbol.contains(|c: char| c.is_whitespace() || c == '|')
        {
            return Err((
                i,
                format!("chord symbol {symbol:?} can't be written in a bar"),
            ));
        }
        if ends_with_beats(symbol) {
            return Err((
                i,
                format!("chord symbol {symbol:?} would be read as a beat count"),
            ));
        }
        if beats == 0 {
            return Err((i, "a chord with 0 beats can't be written".to_owned()));
        }
        tokens.push(if even {
            symbol.to_owned()
        } else {
            format!("{symbol}({beats})")
        });
    }
    Ok(tokens.join(" "))
}

/// The text of one bar, as [`parse_bar_cell`] reads it back.
pub fn format_bar_cell(chords: &[BarChord], time: TimeSignature) -> Result<String, String> {
    format_chords(chords.iter().map(|c| (c.symbol.as_str(), c.beats)), time)
        .map_err(|(i, message)| format!("chord {}: {message}", i + 1))
}

/// True for symbols like `C(9)` whose trailing `(digits)` the parser would take as beats.
pub(super) fn ends_with_beats(symbol: &str) -> bool {
    symbol
        .strip_suffix(')')
        .and_then(|s| s.rfind('(').map(|open| &s[open + 1..]))
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// `Cm7(2)` → `("Cm7", Some(2))`; `C7(b9)` → `("C7(b9)", None)`.
pub(super) fn split_beats(token: &str) -> Result<(&str, Option<u32>), Kind> {
    let bad = || Kind::BadBeats(token.to_owned());
    let Some(open) = token.strip_suffix(')').and_then(|t| t.rfind('(')) else {
        return Ok((token, None));
    };
    let digits = &token[open + 1..token.len() - 1];
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Ok((token, None));
    }
    let symbol = &token[..open];
    let beats: u32 = digits.parse().map_err(|_| bad())?;
    if symbol.is_empty() || beats == 0 {
        return Err(bad());
    }
    Ok((symbol, Some(beats)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOUR: TimeSignature = TimeSignature { beats: 4, unit: 4 };
    const THREE: TimeSignature = TimeSignature { beats: 3, unit: 4 };

    fn chords(cell: &str, time: TimeSignature) -> Vec<(String, u32)> {
        match parse_bar_cell(cell, time).unwrap() {
            BarCell::Chords { chords } => chords.into_iter().map(|c| (c.symbol, c.beats)).collect(),
            BarCell::Repeat => panic!("repeat"),
        }
    }

    #[test]
    fn parses_cells() {
        assert_eq!(
            chords("Cm7 F7", FOUR),
            [("Cm7".into(), 2), ("F7".into(), 2)]
        );
        assert_eq!(
            chords("Cm7(3) F7", FOUR),
            [("Cm7".into(), 3), ("F7".into(), 1)]
        );
        assert_eq!(chords("  ", FOUR), []);
        assert_eq!(chords("C7(b9)", THREE), [("C7(b9)".into(), 3)]);
        assert_eq!(parse_bar_cell(" % ", FOUR), Ok(BarCell::Repeat));
        assert_eq!(parse_bar_cell("% C", FOUR), Err(Kind::RepeatWithChords));
        assert_eq!(
            parse_bar_cell("A B C", FOUR),
            Err(Kind::UnevenSplit {
                beats: 4,
                chords: 3
            })
        );
        assert_eq!(
            parse_bar_cell("A(4) B", FOUR),
            Err(Kind::NoBeatsLeft { beats: 4 })
        );
        assert_eq!(
            parse_bar_cell("A(0)", FOUR),
            Err(Kind::BadBeats("A(0)".into()))
        );
    }

    #[test]
    fn formats_cells_and_round_trips() {
        let bar = |list: &[(&str, u32)]| -> Vec<BarChord> {
            list.iter()
                .map(|&(s, b)| BarChord {
                    symbol: s.into(),
                    beats: b,
                })
                .collect()
        };
        for (list, time, text) in [
            (bar(&[("Cm7", 2), ("F7", 2)]), FOUR, "Cm7 F7"),
            (bar(&[("Cm7", 3), ("F7", 1)]), FOUR, "Cm7(3) F7(1)"),
            (bar(&[("Em7b5", 2), ("A7b9", 1)]), THREE, "Em7b5(2) A7b9(1)"),
            (bar(&[]), FOUR, ""),
        ] {
            assert_eq!(format_bar_cell(&list, time).unwrap(), text);
            assert_eq!(
                parse_bar_cell(text, time).unwrap(),
                BarCell::Chords { chords: list }
            );
        }
        assert!(
            format_bar_cell(&bar(&[("C(9)", 4)]), FOUR)
                .unwrap_err()
                .contains("chord 1")
        );
    }
}

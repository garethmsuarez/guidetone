//! [`Song`] → canonical chart text. See the [module docs](super) for the format.

use std::fmt::Write as _;

use super::parse::is_section_key;
use super::{BARS_PER_LINE, ChartPrintError};
use crate::song::{Bar, Song};
use crate::time_signature::TimeSignature;

impl Song {
    /// Prints the song as canonical chart text, ending in a newline.
    ///
    /// Fails, naming the value, when the text format can't express the song exactly:
    /// multi-line or untrimmed header values, chord symbols with spaces, section keys with
    /// spaces, an ending with no bars, and so on. Chord ids, voicing overrides and unknown
    /// fields are left out silently; the format never carries them.
    pub fn to_chart_text(&self) -> Result<String, ChartPrintError> {
        let mut out = String::new();
        let meta = &self.meta;

        let time: TimeSignature = meta
            .time_signature
            .parse()
            .map_err(|e: crate::TimeSignatureError| fail("meta.time_signature", e.to_string()))?;

        for (name, value) in [
            ("title", &meta.title),
            ("composer", &meta.composer),
            ("key", &meta.key),
            ("style", &meta.style),
        ] {
            if !value.is_empty() {
                single_line(&format!("meta.{name}"), value)?;
                writeln!(out, "{name}: {value}").expect("writing to a String");
            }
        }
        if let Some(tempo) = meta.tempo {
            writeln!(out, "tempo: {tempo}").expect("writing to a String");
        }
        if meta.time_signature != "4/4" {
            single_line("meta.time_signature", &meta.time_signature)?;
            writeln!(out, "time: {}", meta.time_signature).expect("writing to a String");
        }
        if !meta.tags.is_empty() {
            for (i, tag) in meta.tags.iter().enumerate() {
                let path = format!("meta.tags[{i}]");
                single_line(&path, tag)?;
                if tag.is_empty() || tag.contains(',') {
                    return Err(fail(&path, "tags must be non-empty and contain no comma"));
                }
            }
            writeln!(out, "tags: {}", meta.tags.join(", ")).expect("writing to a String");
        }
        if !self.form.is_empty() {
            for (i, key) in self.form.iter().enumerate() {
                if !is_section_key(key) {
                    return Err(fail(
                        &format!("form[{i}]"),
                        "section keys can't contain spaces, ':', '[' or ']'",
                    ));
                }
            }
            writeln!(out, "form: {}", self.form.join(" ")).expect("writing to a String");
        }

        for key in self.section_print_order() {
            let section = &self.sections[key];
            let path = format!("sections.{key}");
            if !is_section_key(key) {
                return Err(fail(
                    &path,
                    "section keys can't contain spaces, ':', '[' or ']'",
                ));
            }
            if !out.is_empty() {
                out.push('\n');
            }
            if section.label == *key {
                writeln!(out, "[{key}]").expect("writing to a String");
            } else {
                let label_path = format!("{path}.label");
                single_line(&label_path, &section.label)?;
                if section.label.contains(']') {
                    return Err(fail(&label_path, "labels can't contain ']'"));
                }
                writeln!(out, "[{key}: {}]", section.label).expect("writing to a String");
            }
            print_bars(&mut out, &section.bars, "", &format!("{path}.bars"), time)?;
            for (n, ending) in section.endings.iter().enumerate() {
                let ending_path = format!("{path}.endings[{n}]");
                if ending.bars.is_empty() {
                    return Err(fail(
                        &ending_path,
                        "an ending with no bars can't be written as text",
                    ));
                }
                let prefix = format!("{}. ", n + 1);
                print_bars(
                    &mut out,
                    &ending.bars,
                    &prefix,
                    &format!("{ending_path}.bars"),
                    time,
                )?;
            }
        }
        Ok(out)
    }

    /// Sections in order of first appearance in the form, then the rest by key.
    fn section_print_order(&self) -> Vec<&String> {
        let mut order: Vec<&String> = Vec::new();
        let in_form = self
            .form
            .iter()
            .filter_map(|k| self.sections.get_key_value(k).map(|(k, _)| k));
        for key in in_form.chain(self.sections.keys()) {
            if !order.contains(&key) {
                order.push(key);
            }
        }
        order
    }
}

/// Bar lines, [`BARS_PER_LINE`] per line. The first line gets `prefix` (`"1. "` for an
/// ending); continuation lines are indented to match.
fn print_bars(
    out: &mut String,
    bars: &[Bar],
    prefix: &str,
    path: &str,
    time: TimeSignature,
) -> Result<(), ChartPrintError> {
    let mut cells = Vec::with_capacity(bars.len());
    for (i, bar) in bars.iter().enumerate() {
        let repeats_previous = i > 0 && !bar.chords.is_empty() && same_chords(bar, &bars[i - 1]);
        cells.push(if repeats_previous {
            "%".to_owned()
        } else {
            bar_cell(bar, &format!("{path}[{i}]"), time)?
        });
    }
    let indent = " ".repeat(prefix.chars().count());
    for (line, chunk) in cells.chunks(BARS_PER_LINE).enumerate() {
        let lead = if line == 0 { prefix } else { indent.as_str() };
        writeln!(out, "{lead}| {} |", chunk.join(" | ")).expect("writing to a String");
    }
    Ok(())
}

fn bar_cell(bar: &Bar, path: &str, time: TimeSignature) -> Result<String, ChartPrintError> {
    let n = u32::try_from(bar.chords.len()).unwrap_or(u32::MAX);
    let even = bar.chords.first().is_some_and(|first| {
        bar.chords.iter().all(|c| c.beats == first.beats)
            && first.beats.checked_mul(n) == Some(time.beats)
    });
    let mut tokens = Vec::with_capacity(bar.chords.len());
    for (i, chord) in bar.chords.iter().enumerate() {
        let path = format!("{path}.chords[{i}]");
        let symbol = &chord.symbol;
        if symbol.is_empty()
            || symbol == "%"
            || symbol.contains(|c: char| c.is_whitespace() || c == '|')
        {
            return Err(fail(
                &path,
                format!("chord symbol {symbol:?} can't be written in a bar"),
            ));
        }
        if ends_with_beats(symbol) {
            return Err(fail(
                &path,
                format!("chord symbol {symbol:?} would be read as a beat count"),
            ));
        }
        if chord.beats == 0 {
            return Err(fail(&path, "a chord with 0 beats can't be written"));
        }
        tokens.push(if even {
            symbol.clone()
        } else {
            format!("{symbol}({})", chord.beats)
        });
    }
    Ok(tokens.join(" "))
}

/// True for symbols like `C(9)` whose trailing `(digits)` the parser would take as beats.
fn ends_with_beats(symbol: &str) -> bool {
    symbol
        .strip_suffix(')')
        .and_then(|s| s.rfind('(').map(|open| &s[open + 1..]))
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

fn same_chords(a: &Bar, b: &Bar) -> bool {
    a.chords.len() == b.chords.len()
        && a.chords
            .iter()
            .zip(&b.chords)
            .all(|(x, y)| x.symbol == y.symbol && x.beats == y.beats)
}

fn single_line(path: &str, value: &str) -> Result<(), ChartPrintError> {
    if value.contains(['\n', '\r']) || value.trim() != value {
        return Err(fail(
            path,
            "must be one line with no leading or trailing spaces",
        ));
    }
    Ok(())
}

fn fail(path: &str, message: impl Into<String>) -> ChartPrintError {
    ChartPrintError {
        path: path.to_owned(),
        message: message.into(),
    }
}

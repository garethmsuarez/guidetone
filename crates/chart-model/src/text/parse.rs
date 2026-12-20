//! Chart text → [`Song`]. See the [module docs](super) for the format.

use std::collections::BTreeSet;

use super::cell::{BarCell, parse_bar_cell};
use super::{ChartParseError, ChartParseErrorKind as Kind};
use crate::id::ChordId;
use crate::song::{Bar, ChordEvent, Ending, Section, Song};
use crate::time_signature::TimeSignature;

impl Song {
    /// Parses chart text. Text has no ids, so the song gets `song_id` and each chord
    /// (including copies made by `%`) gets `next_id()`. Ids must be unique within the
    /// song; use [`ChordId::from_random_bytes`] with real randomness outside tests.
    ///
    /// Doesn't run [`validate`](Song::validate): a form naming a missing section parses.
    pub fn from_chart_text(
        text: &str,
        song_id: impl Into<String>,
        next_id: impl FnMut() -> ChordId,
    ) -> Result<Song, ChartParseError> {
        let mut parser = Parser {
            song: Song::new(song_id),
            time: TimeSignature { beats: 4, unit: 4 },
            headers: BTreeSet::new(),
            section: None,
            next_id,
        };
        for (i, line) in text.lines().enumerate() {
            parser
                .line(line.trim())
                .map_err(|kind| ChartParseError { line: i + 1, kind })?;
        }
        Ok(parser.song)
    }
}

struct Parser<F> {
    song: Song,
    time: TimeSignature,
    headers: BTreeSet<String>,
    /// Key of the section being filled, if any.
    section: Option<String>,
    next_id: F,
}

impl<F: FnMut() -> ChordId> Parser<F> {
    fn line(&mut self, line: &str) -> Result<(), Kind> {
        if line.is_empty() || line.starts_with('#') {
            Ok(())
        } else if line.starts_with('[') {
            self.section_header(line)
        } else if line.starts_with('|') {
            self.bar_line(line, None)
        } else if let Some((number, rest)) = ending_start(line) {
            self.bar_line(rest, Some(number))
        } else if let Some((name, value)) = header(line) {
            if self.section.is_some() {
                return Err(Kind::HeaderAfterSection);
            }
            self.header(name, value)
        } else {
            Err(Kind::UnexpectedLine)
        }
    }

    fn header(&mut self, name: &str, value: &str) -> Result<(), Kind> {
        let meta = &mut self.song.meta;
        match name {
            "title" => meta.title = value.to_owned(),
            "composer" => meta.composer = value.to_owned(),
            "key" => meta.key = value.to_owned(),
            "style" => meta.style = value.to_owned(),
            "tempo" => {
                meta.tempo = Some(
                    value
                        .parse()
                        .map_err(|_| Kind::BadTempo(value.to_owned()))?,
                );
            }
            "time" => {
                self.time = value.parse()?;
                meta.time_signature = value.to_owned();
            }
            "tags" => {
                meta.tags = value
                    .split(',')
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
            "form" => self.song.form = value.split_whitespace().map(str::to_owned).collect(),
            _ => return Err(Kind::UnknownHeader(name.to_owned())),
        }
        if !self.headers.insert(name.to_owned()) {
            return Err(Kind::DuplicateHeader(name.to_owned()));
        }
        Ok(())
    }

    fn section_header(&mut self, line: &str) -> Result<(), Kind> {
        let inner = line
            .strip_prefix('[')
            .and_then(|l| l.strip_suffix(']'))
            .ok_or(Kind::BadSectionHeader)?;
        let (key, label) = match inner.split_once(':') {
            Some((key, label)) => (key.trim(), label.trim()),
            None => (inner.trim(), inner.trim()),
        };
        if !is_section_key(key) {
            return Err(Kind::BadSectionHeader);
        }
        if self.song.sections.contains_key(key) {
            return Err(Kind::DuplicateSection(key.to_owned()));
        }
        self.song.sections.insert(
            key.to_owned(),
            Section {
                label: label.to_owned(),
                ..Section::default()
            },
        );
        self.section = Some(key.to_owned());
        Ok(())
    }

    /// `line` starts with `|`. `ending` is `Some(n)` when the line began with `n.`.
    fn bar_line(&mut self, line: &str, ending: Option<usize>) -> Result<(), Kind> {
        let key = self.section.clone().ok_or(Kind::BarsOutsideSection)?;
        let section = self
            .song
            .sections
            .get_mut(&key)
            .expect("current section exists");
        if let Some(found) = ending {
            let expected = section.endings.len() + 1;
            if found != expected {
                return Err(Kind::EndingOutOfOrder { expected, found });
            }
            section.endings.push(Ending::default());
        }

        let inner = line.strip_prefix('|').unwrap_or(line);
        let inner = inner.strip_suffix('|').unwrap_or(inner);
        for cell in inner.split('|') {
            let bar = self.bar(&key, cell)?;
            let section = self
                .song
                .sections
                .get_mut(&key)
                .expect("current section exists");
            match section.endings.last_mut() {
                Some(ending) => ending.bars.push(bar),
                None => section.bars.push(bar),
            }
        }
        Ok(())
    }

    fn bar(&mut self, key: &str, cell: &str) -> Result<Bar, Kind> {
        let chords: Vec<(String, u32)> = match parse_bar_cell(cell, self.time)? {
            BarCell::Repeat => {
                let section = &self.song.sections[key];
                // In an ending, the bar before the first bar is the last body bar.
                let previous = section
                    .endings
                    .last()
                    .and_then(|e| e.bars.last())
                    .or_else(|| section.bars.last())
                    .ok_or(Kind::RepeatWithoutPrevious)?;
                previous
                    .chords
                    .iter()
                    .map(|c| (c.symbol.clone(), c.beats))
                    .collect()
            }
            BarCell::Chords { chords } => chords.into_iter().map(|c| (c.symbol, c.beats)).collect(),
        };
        Ok(self.make_bar(chords))
    }

    fn make_bar(&mut self, chords: Vec<(String, u32)>) -> Bar {
        Bar {
            chords: chords
                .into_iter()
                .map(|(symbol, beats)| ChordEvent::new((self.next_id)(), symbol, beats))
                .collect(),
            ..Bar::default()
        }
    }
}

/// `name: value` where name is a lower-case word.
fn header(line: &str) -> Option<(&str, &str)> {
    let (name, value) = line.split_once(':')?;
    let name = name.trim();
    (!name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase())).then(|| (name, value.trim()))
}

/// `2. | …` → `(2, "| …")`.
fn ending_start(line: &str) -> Option<(usize, &str)> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let number = line[..digits].parse().ok()?;
    let rest = line[digits..].strip_prefix('.')?.trim_start();
    rest.starts_with('|').then_some((number, rest))
}

/// True for keys the text format can write: non-empty, no whitespace, `:`, `[` or `]`.
pub fn is_section_key(key: &str) -> bool {
    !key.is_empty()
        && !key
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, ':' | '[' | ']'))
}

#[cfg(test)]
mod tests {
    use super::super::cell::split_beats;
    use super::*;

    #[test]
    fn beats_suffix() {
        assert_eq!(split_beats("Cm7(2)"), Ok(("Cm7", Some(2))));
        assert_eq!(split_beats("C7(b9)"), Ok(("C7(b9)", None)));
        assert_eq!(split_beats("C7(b9)(3)"), Ok(("C7(b9)", Some(3))));
        assert_eq!(split_beats("C()"), Ok(("C()", None)));
        assert_eq!(split_beats("C(2"), Ok(("C(2", None)));
        assert!(split_beats("(2)").is_err());
        assert!(split_beats("C(0)").is_err());
    }

    #[test]
    fn ending_prefix() {
        assert_eq!(ending_start("1. | C |"), Some((1, "| C |")));
        assert_eq!(ending_start("12.| C |"), Some((12, "| C |")));
        assert_eq!(ending_start("1 | C |"), None);
        assert_eq!(ending_start("1. C"), None);
        assert_eq!(ending_start(". | C |"), None);
    }
}

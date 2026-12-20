//! Chart text → [`Song`]. See the [module docs](super) for the format.

use std::collections::BTreeSet;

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
        let tokens: Vec<&str> = cell.split_whitespace().collect();
        if tokens.contains(&"%") {
            if tokens.len() > 1 {
                return Err(Kind::RepeatWithChords);
            }
            let section = &self.song.sections[key];
            // In an ending, the bar before the first bar is the last body bar.
            let previous = section
                .endings
                .last()
                .and_then(|e| e.bars.last())
                .or_else(|| section.bars.last())
                .ok_or(Kind::RepeatWithoutPrevious)?;
            let chords: Vec<(String, u32)> = previous
                .chords
                .iter()
                .map(|c| (c.symbol.clone(), c.beats))
                .collect();
            return Ok(self.make_bar(chords));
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
            let left = self
                .time
                .beats
                .checked_sub(given)
                .filter(|&l| l > 0)
                .ok_or(Kind::NoBeatsLeft {
                    beats: self.time.beats,
                })?;
            let n = u32::try_from(unspecified).unwrap_or(u32::MAX);
            if left % n != 0 {
                return Err(Kind::UnevenSplit {
                    beats: left,
                    chords: unspecified,
                });
            }
            left / n
        };
        let chords = parsed
            .into_iter()
            .map(|(symbol, beats)| (symbol.to_owned(), beats.unwrap_or(share)))
            .collect();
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

/// `Cm7(2)` → `("Cm7", Some(2))`; `C7(b9)` → `("C7(b9)", None)`.
fn split_beats(token: &str) -> Result<(&str, Option<u32>), Kind> {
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

pub(super) fn is_section_key(key: &str) -> bool {
    !key.is_empty()
        && !key
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, ':' | '[' | ']'))
}

#[cfg(test)]
mod tests {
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

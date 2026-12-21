//! Reading ChordPro.
//!
//! - **Grids** (`{start_of_grid}`): bar lines `|`, `||`, `|.`; `|:` and `:|` repeats;
//!   `|1`, `:|2` (or `|2>`) endings. Each cell is a chord or `.`/`/` (the chord goes
//!   on); `%` repeats the bar before, `%%` the two before; `C~G` is two chords in one
//!   cell. Cells share the bar's beats as in iReal Pro. Text before the first bar line
//!   (a label) and after the last (a comment) is skipped.
//! - **Lyric lines** (`[Am7]Autumn [D7]leaves`): if the line has bar lines (`|` outside
//!   brackets), the chords between two of them share a bar. Otherwise each chord gets
//!   a bar of its own, a guess that is reported. `[*Rit.]` is an annotation, and
//!   `[N.C.]` no chord.
//! - **Sections:** each `start_of_…` starts a section named by its label, or by its kind
//!   (Verse, Chorus, Bridge). Grids and paragraphs outside sections are named `A`.
//!   Sections with the same name and chords become one section played again. Tabs and
//!   other non-chord blocks are skipped.

use guidetone_chart_model::{Song, TimeSignature};
use guidetone_theory_core::{Key, Mode};

use crate::sections::{self, Chord, Name, Written};
use crate::{FailedSong, Ids, Import, ImportedSong, Note, chord_notes};

/// Directives that make text ChordPro.
const KNOWN: [&str; 16] = [
    "title",
    "t",
    "subtitle",
    "st",
    "composer",
    "artist",
    "key",
    "start_of_verse",
    "sov",
    "start_of_chorus",
    "soc",
    "start_of_grid",
    "sog",
    "start_of_bridge",
    "sob",
    "chorus",
];

pub fn detects(input: &str) -> bool {
    input
        .lines()
        .any(|line| directive(line.trim()).is_some_and(|d| KNOWN.contains(&d.name.as_str())))
}

/// `{name: value}`, `{name value}` or `{name key="value"}`.
struct Directive {
    name: String,
    value: String,
}

impl Directive {
    /// `label="Verse 1"` from the value, else the value itself unless it is a grid shape.
    fn label(&self) -> Option<String> {
        let v = self.value.trim();
        if let Some(at) = v.find("label=") {
            let rest = v[at + 6..].trim_start_matches(['"', '\'']);
            let end = rest.find(['"', '\'']).unwrap_or(rest.len());
            return Some(rest[..end].trim().to_owned()).filter(|s| !s.is_empty());
        }
        let shape = v.contains("shape=")
            || (!v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || "+x".contains(c)));
        (!v.is_empty() && !shape).then(|| v.to_owned())
    }
}

fn directive(line: &str) -> Option<Directive> {
    let inner = line.strip_prefix('{')?.strip_suffix('}')?.trim();
    let end = inner
        .find(|c: char| c == ':' || c.is_whitespace())
        .unwrap_or(inner.len());
    let name = inner[..end].trim().to_lowercase();
    let value = inner[end..].trim_start_matches(':').trim().to_owned();
    (!name.is_empty()).then_some(Directive { name, value })
}

pub fn import(input: &str, ids: &mut dyn Ids) -> Import {
    let mut import = Import {
        collection: None,
        songs: Vec::new(),
        failed: Vec::new(),
    };
    let mut current: Vec<&str> = Vec::new();
    let mut songs: Vec<Vec<&str>> = Vec::new();
    for line in input.lines() {
        if directive(line.trim()).is_some_and(|d| d.name == "new_song" || d.name == "ns") {
            songs.push(std::mem::take(&mut current));
        } else {
            current.push(line);
        }
    }
    songs.push(current);
    for lines in songs {
        if lines.iter().all(|l| l.trim().is_empty()) {
            continue;
        }
        match song(&lines, ids) {
            Ok(song) => import.songs.push(song),
            Err(failed) => import.failed.push(failed),
        }
    }
    import
}

/// What kind of block the reader is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Block {
    /// Outside any section: paragraphs.
    Loose,
    Lyrics,
    Grid,
    /// Tab, ABC, Lilypond and such: no chords to read.
    Skipped,
}

struct Reader {
    song: Song,
    written: Vec<Written>,
    block: Block,
    /// The name the next bar starts, when a section has just begun.
    pending: Option<Name>,
    /// Grid bar-line flags for the next bar.
    repeat_start: bool,
    ending: Option<u32>,
    /// The bars of the last chorus, for `{chorus}`.
    chorus: Option<(usize, usize)>,
    chorus_start: Option<usize>,
    /// The bar after `%%`.
    second: Option<Vec<Chord>>,
    beats: u32,
    guessed: bool,
    notes: Vec<Note>,
}

fn song(lines: &[&str], ids: &mut dyn Ids) -> Result<ImportedSong, FailedSong> {
    let mut r = Reader {
        song: Song::new(ids.song_id()),
        written: Vec::new(),
        block: Block::Loose,
        pending: Some(Name::same("A")),
        repeat_start: false,
        ending: None,
        chorus: None,
        chorus_start: None,
        second: None,
        beats: 4,
        guessed: false,
        notes: Vec::new(),
    };
    for line in lines {
        r.line(line.trim());
    }
    r.end_chorus();
    let title = r.song.meta.title.clone();
    if r.written.is_empty() {
        return Err(FailedSong {
            title,
            message: "no chords found".into(),
        });
    }
    if r.guessed {
        r.notes.push(Note {
            bar: None,
            message: "Lyric lines don’t say how long chords last: each chord without bar \
                      lines around it was given a bar."
                .into(),
        });
    }
    let mut notes = r.notes;
    let mut song = r.song;
    sections::build(&mut song, &r.written, ids, &mut notes);
    notes.extend(chord_notes(&song));
    Ok(ImportedSong { song, notes })
}

impl Reader {
    fn line(&mut self, line: &str) {
        if line.starts_with('#') {
            return;
        }
        if let Some(d) = directive(line) {
            self.directive(&d);
            return;
        }
        match self.block {
            Block::Skipped => {}
            Block::Grid => self.grid_line(line),
            Block::Loose if line.is_empty() => {
                // A new paragraph is a new section, unless nothing was written yet.
                if !self.written.is_empty() {
                    self.pending = Some(Name::same("A"));
                }
            }
            Block::Loose | Block::Lyrics => self.lyric_line(line),
        }
    }

    fn directive(&mut self, d: &Directive) {
        let meta = &mut self.song.meta;
        let value = d.value.trim();
        match d.name.as_str() {
            "title" | "t" => meta.title = value.to_owned(),
            "composer" => meta.composer = value.to_owned(),
            "key" => meta.key = key_name(value),
            "tempo" => meta.tempo = value.parse().ok().filter(|&t: &u32| t > 0),
            "time" => {
                if let Ok(t) = value.parse::<TimeSignature>() {
                    if self.written.is_empty() {
                        meta.time_signature = t.to_string();
                    }
                    self.beats = t.beats;
                }
            }
            "meta" => match value.split_once(char::is_whitespace) {
                Some(("style", style)) => meta.style = style.trim().to_owned(),
                Some(("tag" | "tags", tag)) => meta.tags.push(tag.trim().to_owned()),
                Some(("composer", c)) => meta.composer = c.trim().to_owned(),
                _ => {}
            },
            "chorus" => self.recall_chorus(),
            name => {
                if let Some(kind) = name.strip_prefix("start_of_").or_else(|| short_start(name)) {
                    self.start(kind, d.label());
                } else if name.starts_with("end_of_") || short_end(name) {
                    self.end_chorus();
                    self.block = Block::Loose;
                    self.pending = Some(Name::same("A"));
                }
            }
        }
    }

    fn start(&mut self, kind: &str, label: Option<String>) {
        self.end_chorus();
        self.block = match kind {
            "grid" => Block::Grid,
            "verse" | "chorus" | "bridge" => Block::Lyrics,
            k if k.starts_with("tab") || matches!(k, "abc" | "ly" | "svg" | "textblock") => {
                Block::Skipped
            }
            _ => Block::Lyrics,
        };
        if self.block == Block::Skipped {
            return;
        }
        let label = label.unwrap_or_else(|| match kind {
            "grid" => "A".to_owned(),
            k => capitalized(k),
        });
        self.pending = Some(Name::from_label(&label));
        self.repeat_start = false;
        self.ending = None;
        if kind == "chorus" {
            self.chorus_start = Some(self.written.len());
        }
    }

    fn end_chorus(&mut self) {
        if let Some(start) = self.chorus_start.take()
            && self.written.len() > start
        {
            self.chorus = Some((start, self.written.len()));
        }
    }

    /// `{chorus}`: the last chorus again.
    fn recall_chorus(&mut self) {
        self.end_chorus();
        if let Some((a, b)) = self.chorus {
            let again: Vec<Written> = self.written[a..b].to_vec();
            self.written.extend(again);
        } else {
            self.notes.push(Note {
                bar: None,
                message: "{chorus} comes before any chorus, so it was skipped.".into(),
            });
        }
        self.pending = Some(Name::same("A"));
    }

    fn push(&mut self, chords: Vec<Chord>) {
        let name = self.pending.take();
        let repeat_start = std::mem::take(&mut self.repeat_start);
        let ending = self.ending.take();
        self.written.push(Written {
            name,
            repeat_start,
            repeat_end: false,
            ending,
            chords,
        });
    }

    fn previous(&self, back: usize) -> Vec<Chord> {
        self.written
            .len()
            .checked_sub(back)
            .map(|i| self.written[i].chords.clone())
            .unwrap_or_default()
    }

    fn lyric_line(&mut self, line: &str) {
        let mut bars: Vec<Vec<String>> = vec![Vec::new()];
        let mut barred = false;
        let mut chars = line.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            match c {
                '[' => {
                    let end = line[i..].find(']').map_or(line.len(), |e| i + e);
                    let chord = line[i + 1..end].trim();
                    if !chord.is_empty()
                        && !chord.starts_with('*')
                        && let Some(bar) = bars.last_mut()
                    {
                        bar.push(chord.to_owned());
                    }
                    while chars.peek().is_some_and(|(j, _)| *j <= end) {
                        chars.next();
                    }
                }
                '|' => {
                    barred = true;
                    bars.push(Vec::new());
                }
                _ => {}
            }
        }
        let no_chord = |s: &String| matches!(s.to_lowercase().as_str(), "n.c." | "nc" | "n.c");
        if barred {
            for bar in bars.into_iter().filter(|b| !b.is_empty()) {
                let chords: Vec<String> = bar.into_iter().filter(|c| !no_chord(c)).collect();
                let cells = vec![1; chords.len()];
                let beats = sections::beats(&cells, self.beats);
                self.push(chords.into_iter().zip(beats).collect());
            }
        } else {
            for chord in bars.into_iter().flatten() {
                self.guessed = true;
                let chords = if no_chord(&chord) {
                    Vec::new()
                } else {
                    vec![(chord, self.beats)]
                };
                self.push(chords);
            }
        }
    }

    fn grid_line(&mut self, line: &str) {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let Some(first) = tokens.iter().position(|t| barline(t).is_some()) else {
            return;
        };
        let last = tokens
            .iter()
            .rposition(|t| barline(t).is_some())
            .unwrap_or(first);
        let mut cells: Vec<&str> = Vec::new();
        for token in &tokens[first..=last] {
            match barline(token) {
                Some(bar) => {
                    if !cells.is_empty() {
                        self.grid_bar(&std::mem::take(&mut cells));
                    }
                    if bar.end_repeat
                        && let Some(prev) = self.written.last_mut()
                    {
                        prev.repeat_end = true;
                    }
                    self.repeat_start |= bar.start_repeat;
                    if bar.ending.is_some() {
                        self.ending = bar.ending;
                    }
                }
                None => cells.push(token),
            }
        }
    }

    fn grid_bar(&mut self, cells: &[&str]) {
        if cells == ["%"] {
            let again = self.previous(1);
            return self.push(again);
        }
        if cells.first() == Some(&"%%") {
            self.second = Some(self.previous(1));
            let again = self.previous(2);
            return self.push(again);
        }
        let continuing = cells.iter().all(|c| matches!(*c, "." | "/"));
        if continuing && let Some(second) = self.second.take() {
            return self.push(second);
        }
        self.second = None;
        let mut items: Vec<(String, u32)> = Vec::new();
        let mut lead = 0;
        for cell in cells {
            match *cell {
                "." | "/" => match items.last_mut() {
                    Some(item) => item.1 += 1,
                    None => lead += 1,
                },
                cell => {
                    for chord in cell.split('~').filter(|c| !c.is_empty()) {
                        items.push((chord.to_owned(), 1));
                    }
                }
            }
        }
        if let Some(first) = items.first_mut() {
            first.1 += lead;
        }
        let cells: Vec<u32> = items.iter().map(|(_, n)| *n).collect();
        let beats = sections::beats(&cells, self.beats);
        self.push(items.into_iter().map(|(s, _)| s).zip(beats).collect());
    }
}

/// A grid bar line: `|`, `||`, `|.`, `|:`, `:|`, `:|:`, `|2`, `:|2`, `|2>`.
struct Barline {
    start_repeat: bool,
    end_repeat: bool,
    ending: Option<u32>,
}

fn barline(token: &str) -> Option<Barline> {
    if !token.contains('|')
        || !token
            .chars()
            .all(|c| "|:.>".contains(c) || c.is_ascii_digit())
    {
        return None;
    }
    let digits: String = token.chars().filter(char::is_ascii_digit).collect();
    let after = &token[token.find('|').unwrap_or(0)..];
    Some(Barline {
        start_repeat: after.ends_with(':'),
        end_repeat: token.starts_with(':'),
        ending: digits.parse().ok(),
    })
}

fn short_start(name: &str) -> Option<&'static str> {
    Some(match name {
        "sov" => "verse",
        "soc" => "chorus",
        "sob" => "bridge",
        "sog" => "grid",
        "sot" => "tab",
        _ => return None,
    })
}

fn short_end(name: &str) -> bool {
    matches!(name, "eov" | "eoc" | "eob" | "eog" | "eot")
}

fn capitalized(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// `Gm` → `G minor`, `Bb` → `Bb major`; anything else as written.
fn key_name(k: &str) -> String {
    match Key::parse(k) {
        Ok(key) => format!(
            "{} {}",
            key.tonic,
            if key.mode == Mode::Minor {
                "minor"
            } else {
                "major"
            }
        ),
        Err(_) => k.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directives() {
        let d = directive("{title: Autumn Leaves}").unwrap();
        assert_eq!(
            (d.name.as_str(), d.value.as_str()),
            ("title", "Autumn Leaves")
        );
        let d = directive("{start_of_verse label=\"Verse 1\"}").unwrap();
        assert_eq!(d.label().as_deref(), Some("Verse 1"));
        assert_eq!(
            directive("{sov: Verse 2}").unwrap().label().as_deref(),
            Some("Verse 2")
        );
        assert_eq!(directive("{start_of_grid: 1+4x2+4}").unwrap().label(), None);
        assert_eq!(
            directive("{start_of_grid shape=\"4x4\"}").unwrap().label(),
            None
        );
        assert!(directive("[C]text").is_none());
    }

    #[test]
    fn barlines() {
        let b = |t: &str| barline(t).map(|b| (b.start_repeat, b.end_repeat, b.ending));
        assert_eq!(b("|"), Some((false, false, None)));
        assert_eq!(b("||"), Some((false, false, None)));
        assert_eq!(b("|."), Some((false, false, None)));
        assert_eq!(b("|:"), Some((true, false, None)));
        assert_eq!(b(":|"), Some((false, true, None)));
        assert_eq!(b(":|:"), Some((true, true, None)));
        assert_eq!(b("|1"), Some((false, false, Some(1))));
        assert_eq!(b(":|2"), Some((false, true, Some(2))));
        assert_eq!(b("|2>"), Some((false, false, Some(2))));
        assert_eq!(b("C7"), None);
        assert_eq!(b("%"), None);
    }

    #[test]
    fn keys() {
        assert_eq!(key_name("Gm"), "G minor");
        assert_eq!(key_name("Bb"), "Bb major");
        assert_eq!(key_name("whatever"), "whatever");
    }
}

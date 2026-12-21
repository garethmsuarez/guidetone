//! Writing ChordPro: the song's details as directives, then one chord grid per stretch
//! of the form ([`sections::blocks`]), four bars to a line.
//!
//! ```text
//! {title: Quick Changes}
//! {key: Bb}
//! {time: 4/4}
//!
//! {start_of_grid label="A"}
//! |: Bbmaj7 . G7 . | Cm7 . F7 . | Dm7 . G7 . | Cm7 . F7 . |
//! | Fm7 . Bb7 . | Ebmaj7 . Ab7 . |1 Dm7 . G7 . | Cm7 . F7 . :|
//! |2 Cm7 . F7 . | Bb6 . . . |
//! {end_of_grid}
//! ```
//!
//! A chord takes a cell per beat (`.` for the beats after the first), a bar the same as
//! the one before is `%`, and an empty bar is all `.`. Chord symbols go as written.

use guidetone_chart_model::{Bar, Song};
use guidetone_theory_core::{Key, Mode};

use crate::sections::{self, Block};
use crate::{Export, Note};

const BARS_PER_LINE: usize = 4;

pub fn export(song: &Song) -> Export {
    let mut notes = Vec::new();
    let meta = &song.meta;
    let mut out = String::new();
    let mut line = |name: &str, value: &str| {
        if !value.trim().is_empty() {
            out.push_str(&format!("{{{name}: {}}}\n", value.trim()));
        }
    };
    line("title", &meta.title);
    line("composer", &meta.composer);
    line("key", &key(&meta.key));
    line(
        "tempo",
        &meta.tempo.map(|t| t.to_string()).unwrap_or_default(),
    );
    line("time", &meta.time_signature);
    if !meta.style.trim().is_empty() {
        line("meta", &format!("style {}", meta.style.trim()));
    }
    for tag in &meta.tags {
        line("meta", &format!("tag {tag}"));
    }
    for block in sections::blocks(song, |_, _| true) {
        out.push_str(&grid(block));
    }
    for symbol in song.chord_events().map(|c| &c.symbol) {
        if symbol.chars().any(char::is_whitespace) || symbol.contains('|') {
            notes.push(Note {
                bar: None,
                message: format!(
                    "“{symbol}” has spaces or a bar line in it, so it won’t read back as one chord."
                ),
            });
        }
    }
    Export { text: out, notes }
}

/// `G minor` → `Gm`, `Bb major` → `Bb`; anything else as written.
fn key(k: &str) -> String {
    match Key::parse(k) {
        Ok(key) => match key.mode {
            Mode::Major => key.tonic.to_string(),
            Mode::Minor => format!("{}m", key.tonic),
        },
        Err(_) => k.trim().to_owned(),
    }
}

/// A bar line between two bars: what ends the one before, what starts the next.
#[derive(Default, Clone, Copy)]
struct Line {
    end_repeat: bool,
    start_repeat: bool,
    ending: Option<usize>,
}

impl Line {
    /// At the end of a written line: only what ends the bar before.
    fn closing(self) -> &'static str {
        if self.end_repeat { ":|" } else { "|" }
    }

    /// At the start of a line or between bars.
    fn opening(self, inside: bool) -> String {
        let mut s = String::new();
        if inside && self.end_repeat {
            s.push(':');
        }
        s.push('|');
        if self.start_repeat {
            s.push(':');
        }
        if let Some(n) = self.ending {
            s.push_str(&(n + 1).to_string());
        }
        s
    }
}

fn grid<'a>(block: Block<'a>) -> String {
    let (Block::Endings { key, section }
    | Block::Twice { key, section }
    | Block::Once { key, section, .. }) = block;
    let label = if section.label.trim().is_empty() {
        key
    } else {
        section.label.trim()
    };
    // The bars in order, each with the bar line before it.
    let mut bars: Vec<(Line, &'a Bar, bool)> = Vec::new();
    let body = |bars: &mut Vec<(Line, &'a Bar, bool)>, first: Line| {
        for (i, bar) in section.bars.iter().enumerate() {
            bars.push((if i == 0 { first } else { Line::default() }, bar, false));
        }
    };
    let mut after = Line::default();
    match block {
        Block::Endings { .. } => {
            body(
                &mut bars,
                Line {
                    start_repeat: true,
                    ..Line::default()
                },
            );
            let count = section.endings.len();
            for (n, ending) in section.endings.iter().enumerate() {
                for (i, bar) in ending.bars.iter().enumerate() {
                    let line = Line {
                        end_repeat: i == 0 && n > 0,
                        ending: (i == 0).then_some(n),
                        ..Line::default()
                    };
                    bars.push((line, bar, i == 0));
                }
                if ending.bars.is_empty() && n + 1 < count {
                    after.end_repeat = true;
                }
            }
        }
        Block::Twice { .. } => {
            body(
                &mut bars,
                Line {
                    start_repeat: true,
                    ..Line::default()
                },
            );
            after.end_repeat = true;
        }
        Block::Once { ending, .. } => {
            body(&mut bars, Line::default());
            if let Some(n) = ending {
                for (i, bar) in section.endings[n].bars.iter().enumerate() {
                    bars.push((Line::default(), bar, i == 0));
                }
            }
        }
    }
    let mut out = format!("\n{{start_of_grid label=\"{label}\"}}\n");
    let mut previous: Option<&Bar> = None;
    for (row, chunk) in bars.chunks(BARS_PER_LINE).enumerate() {
        let mut text = String::new();
        for (i, (line, bar, fresh)) in chunk.iter().enumerate() {
            text.push_str(&line.opening(i > 0));
            text.push(' ');
            let same = !fresh && previous.is_some_and(|p| same_chords(p, bar));
            text.push_str(&if same { "%".to_owned() } else { cells(bar) });
            text.push(' ');
            previous = Some(bar);
        }
        // What ends the line: the next bar's line (its end-repeat part), or the block's.
        let next = bars
            .get((row + 1) * BARS_PER_LINE)
            .map_or(after, |(line, _, _)| *line);
        text.push_str(next.closing());
        out.push_str(&text);
        out.push('\n');
    }
    out.push_str("{end_of_grid}\n");
    out
}

fn same_chords(a: &Bar, b: &Bar) -> bool {
    !b.chords.is_empty()
        && a.chords.len() == b.chords.len()
        && a.chords
            .iter()
            .zip(&b.chords)
            .all(|(x, y)| x.symbol == y.symbol && x.beats == y.beats)
}

/// `Cm7 . F7 .`; an empty bar is a `.` per beat (4 if it has none).
fn cells(bar: &Bar) -> String {
    if bar.chords.is_empty() {
        return ". . . .".to_owned();
    }
    let mut cells: Vec<String> = Vec::new();
    for chord in &bar.chords {
        cells.push(chord.symbol.clone());
        for _ in 1..chord.beats.max(1) {
            cells.push(".".to_owned());
        }
    }
    cells.join(" ")
}

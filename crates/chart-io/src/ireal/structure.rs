//! From iReal bars as written to chords and beats; [`crate::sections`] then makes
//! sections and a form of them.
//!
//! **Beats:** a bar's cells share its beats; a chord gets the cells up to the next
//! one. When that doesn't come out in whole beats (two chords in a 3/4 bar), the bar is
//! split evenly instead, the first chords taking the odd beat.
//!
//! **Sections** start at rehearsal marks: `*A` is section A, `*i` Intro, `*V` Verse.

use guidetone_chart_model::Song;

use super::chart::{Cell, RawBar};
use super::symbol::IRealChord;
use crate::sections::{self, Chord, Name, Written, beats};
use crate::{Ids, Note};

/// Fills `song`'s sections and form from `bars`, adding notes for what doesn't fit.
pub fn build(song: &mut Song, bars: &[RawBar], ids: &mut dyn Ids, notes: &mut Vec<Note>) {
    let written = chords(bars, notes);
    sections::build(song, &written, ids, notes);
}

/// The section a rehearsal mark names.
fn name(mark: char) -> Name {
    match mark {
        'i' => Name::same("Intro"),
        'V' => Name::same("Verse"),
        c => Name::same(&c.to_uppercase().collect::<String>()),
    }
}

/// Works out each bar's chords and beats: `x` and `r` copied, `W` resolved, N.C. kept
/// only as a whole bar (an empty one).
fn chords(bars: &[RawBar], notes: &mut Vec<Note>) -> Vec<Written> {
    let mut out: Vec<Written> = Vec::new();
    let mut time = (4, 4);
    let mut second: Option<Vec<Chord>> = None;
    let mut last: Option<IRealChord> = None;
    for bar in bars {
        let at = |message: String| Note {
            bar: None,
            message: format!("Bar {}: {message}", bar.number),
        };
        if let Some(t) = bar.time {
            if !out.is_empty() && t != time {
                notes.push(at(format!(
                    "the time changes to {}/{}. A song has one time signature here, so \
                     these bars don’t add up to the song’s.",
                    t.0, t.1
                )));
            }
            time = t;
        }
        for text in &bar.texts {
            notes.push(at(format!("the text “{text}” isn’t imported.")));
        }
        let previous = |back: usize| {
            out.len()
                .checked_sub(back)
                .map(|i| out[i].chords.clone())
                .unwrap_or_default()
        };
        let blank = bar.cells.iter().all(|c| *c == Cell::Empty);
        let chords = if bar.cells.contains(&Cell::RepeatOne) {
            previous(1)
        } else if bar.cells.contains(&Cell::RepeatTwo) {
            second = Some(previous(1));
            previous(2)
        } else if blank && let Some(s) = second.take() {
            s
        } else {
            from_cells(&bar.cells, time.0, &mut last, &mut |m| notes.push(at(m)))
        };
        if !blank && !bar.cells.contains(&Cell::RepeatTwo) {
            second = None;
        }
        out.push(Written {
            name: bar.mark.map(name),
            repeat_start: bar.repeat_start,
            repeat_end: bar.repeat_end,
            ending: bar.ending,
            chords,
        });
    }
    out
}

/// A bar's chords from its cells, with beats out of `total`.
fn from_cells(
    cells: &[Cell],
    total: u32,
    last: &mut Option<IRealChord>,
    note: &mut dyn FnMut(String),
) -> Vec<Chord> {
    // (symbol or N.C., cells), and empty cells before the first chord.
    let mut items: Vec<(Option<String>, u32)> = Vec::new();
    let mut lead = 0;
    for cell in cells {
        match cell {
            Cell::Chord(c) => {
                let chord = if c.root == "W" {
                    match last {
                        Some(prev) => IRealChord {
                            bass: c.bass.clone(),
                            ..prev.clone()
                        },
                        None => {
                            note("a chord with no root (W) has no chord before it.".into());
                            continue;
                        }
                    }
                } else {
                    c.clone()
                };
                items.push((Some(chord.symbol()), 1));
                *last = Some(chord);
            }
            Cell::NoChord => items.push((None, 1)),
            Cell::Empty => match items.last_mut() {
                Some(item) => item.1 += 1,
                None => lead += 1,
            },
            Cell::RepeatOne | Cell::RepeatTwo => {}
        }
    }
    let Some(first) = items.first_mut() else {
        return Vec::new();
    };
    first.1 += lead;
    if items.iter().all(|(s, _)| s.is_none()) {
        return Vec::new(); // N.C. for the bar: no chord written
    }
    if items.iter().any(|(s, _)| s.is_none()) {
        note("N.C. part-way through a bar isn’t kept; the chord before it goes on.".into());
        let mut merged: Vec<(String, u32)> = Vec::new();
        let mut carry = 0;
        for (symbol, n) in items {
            match (symbol, merged.last_mut()) {
                (Some(s), _) => merged.push((s, n + carry)),
                (None, Some(prev)) => prev.1 += n,
                (None, None) => {
                    carry += n;
                    continue;
                }
            }
            carry = 0;
        }
        items = merged.into_iter().map(|(s, n)| (Some(s), n)).collect();
    }
    let cells: Vec<u32> = items.iter().map(|(_, n)| *n).collect();
    let beats = beats(&cells, total);
    if cells.len() > total as usize {
        note(format!(
            "{} chords in a bar of {total} beats get a beat each.",
            cells.len()
        ));
    }
    items
        .into_iter()
        .zip(beats)
        .map(|((s, _), b)| (s.unwrap_or_default(), b))
        .collect()
}

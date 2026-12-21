//! From bars as written to sections and a form.
//!
//! - **Beats:** a bar's cells share its beats; a chord gets the cells up to the next
//!   one. When that doesn't come out in whole beats (two chords in a 3/4 bar), the bar
//!   is split evenly instead, the first chords taking the odd beat.
//! - **Sections** start at rehearsal marks (`*A`); bars before the first mark are an
//!   `Intro`, or section `A` if there are no marks at all.
//! - **Repeats** a section can hold become its form: `{ … }` plays it twice, and
//!   `{ … N1 … } N2 …` gives it endings, played once each. A section written out again
//!   later (the last A of an AABA) is the same section if it plays what that section
//!   plays next; otherwise it gets a key of its own (`A2`).
//! - Any other repeats (one starting mid-section, or spanning sections) are written out
//!   as played, and reported.

use std::collections::BTreeMap;

use guidetone_chart_model::{Bar, ChordEvent, Ending, Section, Song};

use super::chart::{Cell, RawBar};
use super::symbol::IRealChord;
use crate::{Ids, Note};

/// A chord and its beats, before it gets an id.
type Chord = (String, u32);

/// A bar's chords.
type Chords = Vec<Chord>;

/// A section before ids: label, bars, endings.
type Draft = (String, Vec<Chords>, Vec<Vec<Chords>>);

/// A bar with its chords worked out.
#[derive(Debug, Clone)]
struct Played {
    mark: Option<char>,
    repeat_start: bool,
    repeat_end: bool,
    ending: Option<u32>,
    chords: Vec<Chord>,
}

/// Fills `song`'s sections and form from `bars`, adding notes for what doesn't fit.
pub fn build(song: &mut Song, bars: &[RawBar], ids: &mut dyn Ids, notes: &mut Vec<Note>) {
    let played = chords(bars, notes);
    let segments = match segments(&played).iter().map(|s| sectioned(s)).collect() {
        Some(segments) => segments,
        None => {
            notes.push(song_note(
                "Repeats that don’t fit a section are written out as played.",
            ));
            segments(&expand(&played))
                .into_iter()
                .map(|s| Segment {
                    mark: s.mark,
                    bars: s.bars.iter().map(|b| b.chords.clone()).collect(),
                    endings: Vec::new(),
                    plays: 1,
                })
                .collect()
        }
    };
    assemble(song, segments, bars_have_marks(&played), ids);
}

fn song_note(message: &str) -> Note {
    Note {
        bar: None,
        message: message.to_owned(),
    }
}

/// Works out each bar's chords and beats: `x` and `r` copied, `W` resolved, N.C. kept
/// only as a whole bar (an empty one).
fn chords(bars: &[RawBar], notes: &mut Vec<Note>) -> Vec<Played> {
    let mut out: Vec<Played> = Vec::new();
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
        out.push(Played {
            mark: bar.mark,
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

/// Beats for chords lasting `cells` cells, in a bar of `total` beats.
fn beats(cells: &[u32], total: u32) -> Vec<u32> {
    let sum: u32 = cells.iter().sum();
    if cells
        .iter()
        .all(|c| (c * total).is_multiple_of(sum) && c * total >= sum)
    {
        return cells.iter().map(|c| c * total / sum).collect();
    }
    let n = cells.len() as u32;
    if n > total {
        return vec![1; cells.len()];
    }
    (0..n)
        .map(|i| total / n + u32::from(i < total % n))
        .collect()
}

/// A run of bars from one rehearsal mark to the next.
struct Run<'a> {
    mark: Option<char>,
    bars: &'a [Played],
}

fn segments(bars: &[Played]) -> Vec<Run<'_>> {
    let mut starts: Vec<usize> = bars
        .iter()
        .enumerate()
        .filter(|(i, b)| *i > 0 && b.mark.is_some())
        .map(|(i, _)| i)
        .collect();
    starts.insert(0, 0);
    starts.push(bars.len());
    starts
        .windows(2)
        .filter(|w| w[0] < w[1])
        .map(|w| Run {
            mark: bars[w[0]].mark,
            bars: &bars[w[0]..w[1]],
        })
        .collect()
}

fn bars_have_marks(bars: &[Played]) -> bool {
    bars.iter().any(|b| b.mark.is_some())
}

/// A section's worth of bars, and how many times it plays in a row.
struct Segment {
    mark: Option<char>,
    bars: Vec<Vec<Chord>>,
    endings: Vec<Vec<Vec<Chord>>>,
    plays: usize,
}

/// The run as one section: plain, `{ … }`, or `{ … N1 … } N2 …`. `None` for other
/// repeats.
fn sectioned(run: &Run<'_>) -> Option<Segment> {
    let bars = run.bars;
    let chords = |bars: &[Played]| bars.iter().map(|b| b.chords.clone()).collect::<Vec<_>>();
    let segment = |body, endings: Vec<_>, plays| Segment {
        mark: run.mark,
        bars: body,
        endings,
        plays,
    };
    let starts_after_first = bars.iter().skip(1).any(|b| b.repeat_start);
    let ends = bars.iter().filter(|b| b.repeat_end).count();
    match bars.iter().position(|b| b.ending.is_some()) {
        None if ends == 0 && !bars.iter().any(|b| b.repeat_start) => {
            Some(segment(chords(bars), Vec::new(), 1))
        }
        None if ends == 1 && !starts_after_first && bars.last()?.repeat_end => {
            Some(segment(chords(bars), Vec::new(), 2))
        }
        None => None,
        Some(first) => {
            if starts_after_first || bars[..first].iter().any(|b| b.repeat_end) {
                return None;
            }
            let mut starts: Vec<usize> = (first..bars.len())
                .filter(|&i| bars[i].ending.is_some())
                .collect();
            starts.push(bars.len());
            let endings: Vec<&[Played]> = starts.windows(2).map(|w| &bars[w[0]..w[1]]).collect();
            let (last, rest) = endings.split_last()?;
            let well_formed = endings.len() >= 2
                && rest.iter().all(|e| e.last().is_some_and(|b| b.repeat_end))
                && rest
                    .iter()
                    .all(|e| e[..e.len() - 1].iter().all(|b| !b.repeat_end))
                && !last.iter().any(|b| b.repeat_end);
            well_formed.then(|| {
                let plays = endings.len();
                segment(
                    chords(&bars[..first]),
                    endings.into_iter().map(chords).collect(),
                    plays,
                )
            })
        }
    }
}

/// The bars in the order they are played, repeats and endings followed.
fn expand(bars: &[Played]) -> Vec<Played> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut pass = 1;
    let mut taken = vec![false; bars.len()];
    let mut i = 0;
    while i < bars.len() && out.len() < bars.len() * 8 {
        let bar = &bars[i];
        if bar.repeat_start && i != start {
            start = i;
            pass = 1;
        }
        if let Some(k) = bar.ending
            && k != pass
            && let Some(j) = (i..bars.len()).find(|&j| bars[j].ending == Some(pass))
        {
            i = j;
            continue;
        }
        out.push(bar.clone());
        if bar.repeat_end && !taken[i] {
            taken[i] = true;
            pass += 1;
            i = start;
            continue;
        }
        i += 1;
    }
    out
}

fn section_key(mark: Option<char>, marks: bool) -> String {
    match mark {
        Some('i') => "Intro".into(),
        Some('V') => "Verse".into(),
        Some(c) => c.to_uppercase().collect(),
        None if marks => "Intro".into(),
        None => "A".into(),
    }
}

/// Puts the segments into `song`: sections (reused when written out again) and form.
fn assemble(song: &mut Song, segments: Vec<Segment>, marks: bool, ids: &mut dyn Ids) {
    let mut sections: BTreeMap<String, Draft> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    for seg in segments {
        let base = section_key(seg.mark, marks);
        let plain = seg.endings.is_empty() && seg.plays == 1;
        let reuse = plain
            .then(|| {
                sections
                    .iter()
                    .filter(|(key, (label, _, _))| **key == base || *label == base)
                    .find(|(key, (_, bars, endings))| {
                        let played = song.form.iter().filter(|k| k == key).count();
                        let mut next = bars.clone();
                        if let Some(e) = endings.get(played.min(endings.len().saturating_sub(1))) {
                            next.extend(e.iter().cloned());
                        }
                        next == seg.bars
                    })
                    .map(|(key, _)| key.clone())
            })
            .flatten();
        let key = reuse.unwrap_or_else(|| {
            let key = (1..)
                .map(|n| {
                    if n == 1 {
                        base.clone()
                    } else {
                        format!("{base}{n}")
                    }
                })
                .find(|k| !sections.contains_key(k))
                .unwrap_or_default();
            sections.insert(key.clone(), (base.clone(), seg.bars, seg.endings));
            order.push(key.clone());
            key
        });
        for _ in 0..seg.plays {
            song.form.push(key.clone());
        }
    }
    let mut bar = |chords: Vec<Chord>| Bar {
        chords: chords
            .into_iter()
            .map(|(symbol, beats)| ChordEvent::new(ids.chord_id(), symbol, beats))
            .collect(),
        ..Bar::default()
    };
    for key in order {
        let Some((label, bars, endings)) = sections.remove(&key) else {
            continue;
        };
        let section = Section {
            label,
            bars: bars.into_iter().map(&mut bar).collect(),
            endings: endings
                .into_iter()
                .map(|e| Ending {
                    bars: e.into_iter().map(&mut bar).collect(),
                    ..Ending::default()
                })
                .collect(),
            ..Section::default()
        };
        song.sections.insert(key, section);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_to_beats() {
        assert_eq!(beats(&[4], 4), [4]);
        assert_eq!(beats(&[2, 2], 4), [2, 2]);
        assert_eq!(beats(&[2, 1, 1], 4), [2, 1, 1]);
        assert_eq!(beats(&[1, 1, 1, 1], 4), [1, 1, 1, 1]);
        assert_eq!(beats(&[4], 3), [3]);
        assert_eq!(
            beats(&[2, 2], 3),
            [2, 1],
            "uneven: split evenly, odd beat first"
        );
        assert_eq!(beats(&[2, 4], 4), [2, 2]);
        assert_eq!(beats(&[1, 1, 1, 1, 1], 4), [1; 5]);
        assert_eq!(beats(&[1, 1], 8), [4, 4]);
    }
}

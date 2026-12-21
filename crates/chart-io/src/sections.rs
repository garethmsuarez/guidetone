//! From bars as a format writes them to sections and a form, and back.
//!
//! **Reading** ([`build`]): bars come in as written, some starting a named section, some
//! with repeat signs and ending numbers.
//! - **Sections** start where a bar is named; bars before the first name are an
//!   `Intro`, or section `A` if nothing is named.
//! - **Repeats** a section can hold become its form: `{ … }` plays it twice, and
//!   `{ … N1 … } N2 …` gives it endings, played once each. A section written out again
//!   later (the last A of an AABA) is the same section if it plays what that section
//!   plays next; otherwise it gets a key of its own (`A2`).
//! - Any other repeats (one starting mid-section, or spanning sections) are written out
//!   as played, and reported.
//!
//! **Writing** ([`blocks`]): the form as a format writes it, which reads back the same
//! way.
//!
//! [`beats`] shares a bar's beats out by cells, for formats that count cells.

use std::collections::BTreeMap;

use guidetone_chart_model::{Bar, ChordEvent, Ending, Section, Song};

use crate::{Ids, Note};

/// A chord and its beats, before it gets an id.
pub type Chord = (String, u32);

/// A bar's chords.
type Chords = Vec<Chord>;

/// A section before ids: base key, label, bars, endings.
type Draft = (String, String, Vec<Chords>, Vec<Vec<Chords>>);

/// A section's name as written: the key it is filed under (no spaces) and its label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    pub key: String,
    pub label: String,
}

impl Name {
    /// Key and label the same: `A`.
    pub fn same(s: &str) -> Self {
        Self {
            key: s.to_owned(),
            label: s.to_owned(),
        }
    }

    /// A key from a label: `Verse 1` → `Verse1`.
    pub fn from_label(label: &str) -> Self {
        let key: String = label
            .chars()
            .filter(|c| !c.is_whitespace() && !matches!(c, ':' | '[' | ']'))
            .collect();
        Self {
            key: if key.is_empty() { "A".to_owned() } else { key },
            label: label.trim().to_owned(),
        }
    }
}

/// A bar as written, its chords worked out.
#[derive(Debug, Clone, Default)]
pub struct Written {
    /// Set on the first bar of a section.
    pub name: Option<Name>,
    pub repeat_start: bool,
    pub repeat_end: bool,
    /// `Some(1)` on the first bar of a 1st ending.
    pub ending: Option<u32>,
    pub chords: Vec<Chord>,
}

/// Fills `song`'s sections and form from `bars`, adding notes for what doesn't fit.
pub fn build(song: &mut Song, played: &[Written], ids: &mut dyn Ids, notes: &mut Vec<Note>) {
    let segments = match segments(played).iter().map(|s| sectioned(s)).collect() {
        Some(segments) => segments,
        None => {
            notes.push(song_note(
                "Repeats that don’t fit a section are written out as played.",
            ));
            segments(&expand(played))
                .into_iter()
                .map(|s| Segment {
                    name: s.name,
                    bars: s.bars.iter().map(|b| b.chords.clone()).collect(),
                    endings: Vec::new(),
                    plays: 1,
                })
                .collect()
        }
    };
    assemble(song, segments, bars_have_names(played), ids);
}

fn song_note(message: &str) -> Note {
    Note {
        bar: None,
        message: message.to_owned(),
    }
}

/// Beats for chords lasting `cells` cells, in a bar of `total` beats.
pub fn beats(cells: &[u32], total: u32) -> Vec<u32> {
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

/// A run of bars from one section start to the next.
struct Run<'a> {
    name: Option<Name>,
    bars: &'a [Written],
}

fn segments(bars: &[Written]) -> Vec<Run<'_>> {
    let mut starts: Vec<usize> = bars
        .iter()
        .enumerate()
        .filter(|(i, b)| *i > 0 && b.name.is_some())
        .map(|(i, _)| i)
        .collect();
    starts.insert(0, 0);
    starts.push(bars.len());
    starts
        .windows(2)
        .filter(|w| w[0] < w[1])
        .map(|w| Run {
            name: bars[w[0]].name.clone(),
            bars: &bars[w[0]..w[1]],
        })
        .collect()
}

fn bars_have_names(bars: &[Written]) -> bool {
    bars.iter().any(|b| b.name.is_some())
}

/// A section's worth of bars, and how many times it plays in a row.
struct Segment {
    name: Option<Name>,
    bars: Vec<Vec<Chord>>,
    endings: Vec<Vec<Vec<Chord>>>,
    plays: usize,
}

/// The run as one section: plain, `{ … }`, or `{ … N1 … } N2 …`. `None` for other
/// repeats.
fn sectioned(run: &Run<'_>) -> Option<Segment> {
    let bars = run.bars;
    let chords = |bars: &[Written]| bars.iter().map(|b| b.chords.clone()).collect::<Vec<_>>();
    let segment = |body, endings: Vec<_>, plays| Segment {
        name: run.name.clone(),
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
            let endings: Vec<&[Written]> = starts.windows(2).map(|w| &bars[w[0]..w[1]]).collect();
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
fn expand(bars: &[Written]) -> Vec<Written> {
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

/// The section a run belongs to: its own name, or for bars before the first named
/// section an `Intro` (or `A` when nothing is named).
fn name_of(name: Option<Name>, named: bool) -> Name {
    name.unwrap_or_else(|| Name::same(if named { "Intro" } else { "A" }))
}

/// Puts the segments into `song`: sections (reused when written out again) and form.
fn assemble(song: &mut Song, segments: Vec<Segment>, named: bool, ids: &mut dyn Ids) {
    let mut sections: BTreeMap<String, Draft> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    for seg in segments {
        let Name { key: base, label } = name_of(seg.name, named);
        let plain = seg.endings.is_empty() && seg.plays == 1;
        let reuse = plain
            .then(|| {
                sections
                    .iter()
                    .filter(|(_, (b, _, _, _))| *b == base)
                    .find(|(key, (_, _, bars, endings))| {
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
            sections.insert(key.clone(), (base.clone(), label, seg.bars, seg.endings));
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
        let Some((_, label, bars, endings)) = sections.remove(&key) else {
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

/// One stretch of the form, as a format writes it.
#[derive(Debug, Clone, Copy)]
pub enum Block<'a> {
    /// Every play of a section with endings, in a row: the body once, then each ending
    /// (`{ … N1 … } N2 …`).
    Endings { key: &'a str, section: &'a Section },
    /// Two plays of a section without endings, as one repeat (`{ … }`).
    Twice { key: &'a str, section: &'a Section },
    /// One play: the body, then that pass's ending if the section has endings.
    Once {
        key: &'a str,
        section: &'a Section,
        ending: Option<usize>,
    },
}

/// The form as blocks that read back (with [`build`]) to the same played bars.
///
/// A section played as many times in a row as it has endings, on its first plays, is
/// one [`Block::Endings`]; two plays in a row of a section without endings, one
/// [`Block::Twice`]; every other play is a [`Block::Once`]. Only sections for which
/// `repeatable` is true become repeats: in some formats a section can come back only as
/// part of the one before it. Form entries naming no section are skipped.
pub fn blocks<'a>(song: &'a Song, repeatable: impl Fn(&str, &Section) -> bool) -> Vec<Block<'a>> {
    let mut out = Vec::new();
    let mut passes: BTreeMap<&str, usize> = BTreeMap::new();
    let mut i = 0;
    while i < song.form.len() {
        let key = song.form[i].as_str();
        let Some(section) = song.sections.get(key) else {
            i += 1;
            continue;
        };
        let run = song.form[i..].iter().take_while(|k| *k == key).count();
        let pass = passes.entry(key).or_default();
        let endings = section.endings.len();
        let repeat = repeatable(key, section);
        let (block, plays) = if repeat && *pass == 0 && endings >= 2 && run >= endings {
            (Block::Endings { key, section }, endings)
        } else if repeat && endings == 0 && run >= 2 {
            (Block::Twice { key, section }, 2)
        } else {
            let ending = (endings > 0).then(|| (*pass).min(endings - 1));
            (
                Block::Once {
                    key,
                    section,
                    ending,
                },
                1,
            )
        };
        out.push(block);
        *pass += plays;
        i += plays;
    }
    out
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

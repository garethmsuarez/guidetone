//! Helpers for this crate's tests: fixtures, comparing songs as played, random songs.

use std::path::PathBuf;

use guidetone_chart_model::{Bar, ChordEvent, ChordId, Ending, Section, Song};
use guidetone_theory_core::ChordSymbol;
use proptest::prelude::*;

pub fn fixture(path: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The song as played: each bar's chords as root, bass and notes (so spellings like
/// `Gø7`/`Gm7b5` don't matter), and beats.
pub fn played(song: &Song) -> Vec<Vec<(String, u32)>> {
    song.played_bars()
        .iter()
        .map(|p| {
            p.bar
                .chords
                .iter()
                .map(|c| {
                    let parsed = ChordSymbol::parse(&c.symbol)
                        .unwrap_or_else(|e| panic!("{}: {e}", c.symbol));
                    let notes = format!(
                        "{}/{:?} {:?}",
                        parsed.root,
                        parsed.bass,
                        parsed.pitch_classes()
                    );
                    (notes, c.beats)
                })
                .collect()
        })
        .collect()
}

/// The form as section numbers by first appearance: A A B A → 0 0 1 0.
pub fn shape(song: &Song) -> Vec<usize> {
    let mut seen: Vec<&String> = Vec::new();
    song.form
        .iter()
        .map(|k| {
            seen.iter().position(|s| *s == k).unwrap_or_else(|| {
                seen.push(k);
                seen.len() - 1
            })
        })
        .collect()
}

pub fn chart_fixture(name: &str) -> Song {
    let mut n = 0;
    Song::from_chart_text(&fixture(&format!("{name}.chart")), "fixture", || {
        n += 1;
        ChordId::new(format!("f{n:07}"))
    })
    .expect("fixture parses")
}

const SYMBOLS: [&str; 12] = [
    "Cmaj7", "Dm7", "G7", "Bbm7b5", "Ebdim7", "F#7alt", "Ab6/9", "E7sus4", "Am", "Db13#11",
    "Gm(maj7)", "Bb7/D",
];

fn bar() -> impl Strategy<Value = Vec<(usize, u32)>> {
    prop_oneof![
        1 => Just(vec![]),
        4 => (0..SYMBOLS.len()).prop_map(|s| vec![(s, 4)]),
        3 => (0..SYMBOLS.len(), 0..SYMBOLS.len()).prop_map(|(a, b)| vec![(a, 2), (b, 2)]),
        1 => (0..SYMBOLS.len(), 0..SYMBOLS.len(), 0..SYMBOLS.len())
            .prop_map(|(a, b, c)| vec![(a, 2), (b, 1), (c, 1)]),
    ]
}

fn bars(n: std::ops::Range<usize>) -> impl Strategy<Value = Vec<Vec<(usize, u32)>>> {
    prop::collection::vec(bar(), n)
}

/// Sections A–C (some with two or three endings) and a form over them.
pub fn random_song() -> impl Strategy<Value = Song> {
    let section = (bars(1..6), prop_oneof![Just(0usize), Just(2), Just(3)])
        .prop_flat_map(|(body, n)| (Just(body), prop::collection::vec(bars(1..3), n)));
    (
        prop::collection::vec(section, 1..4),
        prop::collection::vec(0..3usize, 1..7),
    )
        .prop_map(|(sections, form)| {
            let mut id = 0;
            let mut make = |b: Vec<(usize, u32)>| Bar {
                chords: b
                    .into_iter()
                    .map(|(s, beats)| {
                        id += 1;
                        ChordEvent::new(ChordId::new(format!("c{id:07}")), SYMBOLS[s], beats)
                    })
                    .collect(),
                ..Bar::default()
            };
            let mut song = Song::new("random");
            song.meta.title = "Random".into();
            let keys = ["A", "B", "C"];
            for (k, (body, endings)) in sections.into_iter().enumerate() {
                song.sections.insert(
                    keys[k].into(),
                    Section {
                        label: keys[k].into(),
                        bars: body.into_iter().map(&mut make).collect(),
                        endings: endings
                            .into_iter()
                            .map(|e| Ending {
                                bars: e.into_iter().map(&mut make).collect(),
                                ..Ending::default()
                            })
                            .collect(),
                        ..Section::default()
                    },
                );
            }
            let count = song.sections.len();
            song.form = form
                .into_iter()
                .map(|i| keys[i % count].to_owned())
                .collect();
            song
        })
}

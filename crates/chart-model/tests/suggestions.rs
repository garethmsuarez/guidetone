//! Suggestions for every chord of every fixture are well formed: each edit names a chord
//! of the song and fills exactly its beats with readable chords.
//! `cargo test -p guidetone-chart-model --test suggestions -- --nocapture print` prints
//! what Autumn Leaves gets.

use std::fs;
use std::path::{Path, PathBuf};

use guidetone_chart_model::{Song, song_suggestions};
use guidetone_theory_core::ChordSymbol;

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn fixtures() -> Vec<(String, Song)> {
    let mut out: Vec<(String, Song)> = fs::read_dir(fixtures_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "jchart"))
        .map(|p| {
            let name = p.file_stem().unwrap().to_string_lossy().into_owned();
            (
                name,
                Song::from_json(&fs::read_to_string(&p).unwrap()).unwrap(),
            )
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[test]
fn every_suggestion_fits_its_bars() {
    let mut total = 0;
    for (name, song) in fixtures() {
        for chord in song.chord_events() {
            for s in song_suggestions(&song, std::slice::from_ref(&chord.id)) {
                total += 1;
                assert!(!s.edits.is_empty(), "{name}: {}", s.title);
                for edit in &s.edits {
                    let replaced = song
                        .chord_events()
                        .find(|e| e.id == edit.chord_id)
                        .unwrap_or_else(|| panic!("{name}: {} edits a missing chord", s.title));
                    assert_eq!(edit.before, replaced.symbol);
                    let beats: u32 = edit.chords.iter().map(|c| c.beats).sum();
                    assert_eq!(beats, replaced.beats, "{name}: {}", s.title);
                    for c in &edit.chords {
                        assert!(c.beats > 0);
                        ChordSymbol::parse(&c.symbol)
                            .unwrap_or_else(|e| panic!("{name}: {}: {e}", c.symbol));
                    }
                }
            }
        }
    }
    assert!(total > 100, "only {total} suggestions across the fixtures");
}

#[test]
fn print_autumn_leaves() {
    let (_, song) = fixtures()
        .into_iter()
        .find(|(n, _)| n == "autumn-leaves")
        .unwrap();
    let section = &song.sections["C"];
    for bar in &section.bars {
        let ids: Vec<_> = bar.chords.iter().map(|c| c.id.clone()).collect();
        let symbols: Vec<&str> = bar.chords.iter().map(|c| c.symbol.as_str()).collect();
        println!("| {} |", symbols.join(" "));
        for s in song_suggestions(&song, &ids) {
            let star = if s.advanced { " *" } else { "" };
            println!("    {}: {}{star}", s.rule_name, s.title);
        }
    }
}

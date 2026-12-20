//! Every song in `/fixtures` comes as a `.jchart` and a `.chart` of the same name. For each
//! pair: the JSON loads cleanly and saves byte-identical, the text prints back
//! byte-identical, both describe the same song, and every chord symbol parses.

use std::fs;
use std::path::{Path, PathBuf};

use guidetone_chart_model::{ChordId, Song};
use guidetone_theory_core::ChordSymbol;

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// `(name, json, text)` for every `.jchart` in the fixtures folder, sorted by name.
fn fixtures() -> Vec<(String, String, String)> {
    let mut out: Vec<_> = fs::read_dir(fixtures_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "jchart"))
        .map(|p| {
            let name = p.file_stem().unwrap().to_string_lossy().into_owned();
            let json = fs::read_to_string(&p).unwrap();
            let text = fs::read_to_string(p.with_extension("chart"))
                .unwrap_or_else(|e| panic!("{name}.chart: {e}"));
            (name, json, text)
        })
        .collect();
    out.sort();
    out
}

fn load(name: &str) -> Song {
    Song::from_json(&fs::read_to_string(fixtures_dir().join(format!("{name}.jchart"))).unwrap())
        .unwrap()
}

/// Deterministic ids for parsing text: c0000000, c0000001, …
fn ids() -> impl FnMut() -> ChordId {
    let mut n = 0;
    move || {
        n += 1;
        ChordId::new(format!("c{:07}", n - 1))
    }
}

/// The song with everything the text format doesn't carry blanked out.
fn textual(song: &Song) -> Song {
    let mut s = song.clone();
    s.id = String::new();
    s.voicing_overrides.clear();
    s.extra.clear();
    s.meta.extra.clear();
    for section in s.sections.values_mut() {
        section.extra.clear();
        for ending in &mut section.endings {
            ending.extra.clear();
        }
        let bars = section
            .bars
            .iter_mut()
            .chain(section.endings.iter_mut().flat_map(|e| &mut e.bars));
        for bar in bars {
            bar.extra.clear();
            for chord in &mut bar.chords {
                chord.id = ChordId::new("");
                chord.extra.clear();
            }
        }
    }
    s
}

#[test]
fn there_are_at_least_six_fixtures() {
    let names: Vec<_> = fixtures().into_iter().map(|(n, _, _)| n).collect();
    assert!(names.len() >= 6, "{names:?}");
}

#[test]
fn json_loads_validates_and_saves_byte_identical() {
    for (name, json, _) in fixtures() {
        let song = Song::from_json(&json).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(song.validate().is_empty(), "{name}: {:#?}", song.validate());
        assert_eq!(song.to_json(), json, "{name}");
    }
}

#[test]
fn text_prints_canonically_and_matches_json() {
    for (name, json, text) in fixtures() {
        let from_text =
            Song::from_chart_text(&text, "", ids()).unwrap_or_else(|e| panic!("{name}: {e}"));
        let from_json = Song::from_json(&json).unwrap();
        assert_eq!(textual(&from_text), textual(&from_json), "{name}");
        assert_eq!(from_text.to_chart_text().unwrap(), text, "{name}");
        assert_eq!(from_json.to_chart_text().unwrap(), text, "{name}");
    }
}

#[test]
fn every_chord_symbol_parses() {
    for (name, json, _) in fixtures() {
        let song = Song::from_json(&json).unwrap();
        for chord in song.chord_events() {
            if let Err(e) = ChordSymbol::parse(&chord.symbol) {
                panic!("{name}: {:?}: {e}", chord.symbol);
            }
        }
    }
}

/// `(section, ending)` per played bar, run-length encoded, to check how endings play.
fn played_shape(song: &Song) -> Vec<(String, Option<usize>, usize)> {
    let mut out: Vec<(String, Option<usize>, usize)> = Vec::new();
    for p in song.played_bars() {
        match out.last_mut() {
            Some((s, e, n)) if s == p.section && *e == p.ending => *n += 1,
            _ => out.push((p.section.to_owned(), p.ending, 1)),
        }
    }
    out
}

#[test]
fn rhythm_changes_endings_play_aaba_with_last_ending_repeating() {
    let song = load("quick-changes");
    let a = |ending| ("A".to_owned(), Some(ending), 2);
    let shape = played_shape(&song);
    let expected = [
        ("A".to_owned(), None, 6),
        a(0),
        ("A".to_owned(), None, 6),
        a(1),
        ("B".to_owned(), None, 8),
        ("A".to_owned(), None, 6),
        a(1),
    ];
    assert_eq!(shape, expected);
    assert_eq!(song.played_bars().len(), 32);
}

#[test]
fn endings_of_different_lengths() {
    let song = load("two-roads");
    let shape = played_shape(&song);
    let expected = [
        ("I".to_owned(), None, 2),
        ("A".to_owned(), None, 8),
        ("A".to_owned(), Some(0), 2),
        ("A".to_owned(), None, 8),
        ("A".to_owned(), Some(1), 6),
        ("B".to_owned(), None, 8),
    ];
    assert_eq!(shape, expected);
}

#[test]
fn waltz_bars_hold_three_beats() {
    let song = load("lantern-waltz");
    assert_eq!(song.meta.time_signature, "3/4");
    for p in song.played_bars() {
        assert_eq!(p.bar.chords.iter().map(|c| c.beats).sum::<u32>(), 3);
    }
}

#[test]
fn applying_a_songs_own_text_changes_nothing() {
    for (name, json, _) in fixtures() {
        let song = Song::from_json(&json).unwrap();
        let text = song.to_chart_text().unwrap();
        let again = song
            .with_chart_text(&text, || panic!("{name}: no new chord expected"))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(again, song, "{name}");
    }
}

#[test]
fn every_fixture_chord_has_a_piano_voicing_and_a_guitar_fingering() {
    use guidetone_theory_core::{
        ChordSymbol, GuitarOptions, PianoOptions, guitar_fingerings, piano_voicings,
    };
    for (name, json, _) in fixtures() {
        let song = Song::from_json(&json).unwrap();
        for chord in song.chord_events() {
            let symbol: ChordSymbol = chord.symbol.parse().unwrap();
            let voicings = piano_voicings(&symbol, &PianoOptions::default(), None);
            assert!(
                !voicings.is_empty(),
                "{name}: no piano voicing for {}",
                chord.symbol
            );
            let fingerings = guitar_fingerings(&symbol, &GuitarOptions::default(), None);
            assert!(
                !fingerings.is_empty(),
                "{name}: no guitar fingering for {}",
                chord.symbol
            );
        }
    }
}

//! Harmonic analysis of the fixture songs. `cargo test -p guidetone-chart-model --test
//! analysis -- --nocapture print_fixture_analyses` prints every chart with its labels.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use guidetone_chart_model::{Label, Song, SongAnalysis, UnitKindName, song_analysis};

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn load(name: &str) -> Song {
    Song::from_json(&fs::read_to_string(fixtures_dir().join(format!("{name}.jchart"))).unwrap())
        .unwrap()
}

fn fixture_names() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(fixtures_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "jchart"))
        .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Chord id → its label.
fn labels(analysis: &SongAnalysis) -> BTreeMap<String, String> {
    analysis
        .chords
        .iter()
        .map(|c| {
            let label = match &c.analysis {
                Label::Chord { label, .. } => label.clone(),
                Label::Error { message } => format!("error: {message}"),
            };
            (c.chord_id.as_str().to_owned(), label)
        })
        .collect()
}

/// The song as chart lines with labels: `| Cm7 iv7 | F7 V7/bIII |`, a line per section
/// and ending.
fn render(song: &Song, analysis: &SongAnalysis) -> String {
    let labels = labels(analysis);
    let mut out = String::new();
    for section in &analysis.sections {
        let s = &song.sections[&section.section];
        out += &format!(
            "[{}] {} ({:.2})\n",
            section.section, section.key, section.confidence
        );
        let line = |bars: &[guidetone_chart_model::Bar]| {
            let cells: Vec<String> = bars
                .iter()
                .map(|b| {
                    b.chords
                        .iter()
                        .map(|c| format!("{} {}", c.symbol, labels[c.id.as_str()]))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .collect();
            format!("| {} |\n", cells.join(" | "))
        };
        out += &line(&s.bars);
        for (n, ending) in s.endings.iter().enumerate() {
            out += &format!("{}. {}", n + 1, line(&ending.bars));
        }
    }
    out
}

#[test]
fn print_fixture_analyses() {
    for name in fixture_names() {
        let song = load(&name);
        let analysis = song_analysis(&song);
        println!(
            "== {name} ({})\n{}",
            song.meta.key,
            render(&song, &analysis)
        );
        for unit in &analysis.units {
            let symbol = |id: &guidetone_chart_model::ChordId| {
                song.chord_events()
                    .find(|e| &e.id == id)
                    .unwrap()
                    .symbol
                    .clone()
            };
            let chords: Vec<String> = unit
                .ii
                .iter()
                .chain(&unit.v)
                .chain(&unit.i)
                .map(symbol)
                .collect();
            println!("   {:?} {} -> {}", unit.kind, chords.join(" "), unit.target);
        }
    }
}

#[test]
fn every_fixture_chord_gets_a_label() {
    for name in fixture_names() {
        let song = load(&name);
        let analysis = song_analysis(&song);
        assert_eq!(
            analysis.chords.len(),
            song.chord_events().count(),
            "{name}: one label per chord"
        );
        for chord in &analysis.chords {
            assert!(
                matches!(chord.analysis, Label::Chord { .. }),
                "{name}: {} got {:?}",
                chord.symbol,
                chord.analysis
            );
        }
        assert_eq!(analysis.sections.len(), song.sections.len(), "{name}");
    }
}

#[test]
fn autumn_leaves() {
    let song = load("autumn-leaves");
    let analysis = song_analysis(&song);
    for section in &analysis.sections {
        assert_eq!(section.key, "G minor", "section {}", section.section);
    }
    let text = render(&song, &analysis);
    assert!(
        text.contains(
            "[A] G minor (1.00)\n| Cm7 iv7 | F7 V7/bIII | Bbmaj7 bIIImaj7 | Ebmaj7 bVImaj7 \
             | Am7b5 iiø7 | D7b9 V7 | Gm6 i6 | Gm6 i6 |"
        ),
        "{text}"
    );
    let targets: Vec<(&UnitKindName, &str)> = analysis
        .units
        .iter()
        .filter(|u| u.ii.is_some() && u.i.is_some())
        .map(|u| (&u.kind, u.target.as_str()))
        .collect();
    assert!(
        targets.contains(&(&UnitKindName::Standard, "Bb major")),
        "{targets:?}"
    );
    assert!(
        targets.contains(&(&UnitKindName::Standard, "G minor")),
        "{targets:?}"
    );
}

fn section_keys(name: &str) -> Vec<String> {
    song_analysis(&load(name))
        .sections
        .iter()
        .map(|s| format!("{} {}", s.section, s.key))
        .collect()
}

#[test]
fn section_keys_follow_the_chart_unless_clearly_elsewhere() {
    assert_eq!(section_keys("tuesday-blues"), ["A F major"]);
    // The rhythm-changes bridge is secondary dominants in Bb, not a key of its own.
    assert_eq!(section_keys("quick-changes"), ["A Bb major", "B Bb major"]);
    // A two-bar ii–V intro is in the key it leads to.
    assert_eq!(section_keys("two-roads")[0], "I C major");
}

#[test]
fn the_blues_reads_as_a_blues() {
    let song = load("tuesday-blues");
    let text = render(&song, &song_analysis(&song));
    assert!(
        text.contains(
            "| F7 V7/IV | Bb7 IV7 | F7 I7 | Cm7 ii7/IV, F7 V7/IV \
             | Bb7 IV7 | Bdim7 #iv°7 | F7 I7 | D7b9 V7/ii \
             | Gm7 ii7 | C7 V7 | F7 I7, D7 V7/ii | Gm7 ii7, C7 V7 |"
        ),
        "{text}"
    );
}

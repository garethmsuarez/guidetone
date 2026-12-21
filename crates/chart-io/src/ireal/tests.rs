use std::path::PathBuf;

use guidetone_chart_model::{ChordId, Song};
use guidetone_theory_core::ChordSymbol;

use super::*;
use crate::test_ids::Counter;
use crate::{BarPlace, Importer};

fn fixture(path: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn import(input: &str) -> Import {
    IReal
        .import(input, &mut Counter::default())
        .expect("iReal data")
}

/// The song as played: each bar's chords as root, bass and notes (so spellings like
/// `Gø7`/`Gm7b5` don't matter), and beats.
fn played(song: &Song) -> Vec<Vec<(String, u32)>> {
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
fn shape(song: &Song) -> Vec<usize> {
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

fn chart_fixture(name: &str) -> Song {
    let mut n = 0;
    Song::from_chart_text(&fixture(&format!("{name}.chart")), "fixture", || {
        n += 1;
        ChordId::new(format!("f{n:07}"))
    })
    .expect("fixture parses")
}

#[test]
fn the_playlist_imports_as_the_fixture_tunes() {
    let html = fixture("ireal/fixtures.html");
    assert!(IReal.detects(&html));
    let import = import(&html);
    assert_eq!(import.collection.as_deref(), Some("Guidetone Fixtures"));
    assert_eq!(import.failed, []);
    let names = [
        "autumn-leaves",
        "harbor-lights",
        "lantern-waltz",
        "quick-changes",
        "two-roads",
    ];
    assert_eq!(import.songs.len(), names.len());
    for (imported, name) in import.songs.iter().zip(names) {
        let song = &imported.song;
        let expected = chart_fixture(name);
        assert_eq!(imported.notes, [], "{name}");
        assert_eq!(song.meta.title, expected.meta.title, "{name}");
        assert_eq!(song.meta.key, expected.meta.key, "{name}");
        assert_eq!(song.meta.style, expected.meta.style, "{name}");
        assert_eq!(song.meta.tempo, expected.meta.tempo, "{name}");
        assert_eq!(
            song.meta.time_signature, expected.meta.time_signature,
            "{name}"
        );
        assert_eq!(
            shape(song),
            shape(&expected),
            "{name}: form {:?}",
            song.form
        );
        assert_eq!(song.sections.len(), expected.sections.len(), "{name}");
        assert_eq!(played(song), played(&expected), "{name}");
        assert_eq!(song.validate(), [], "{name}");
    }
    let autumn = &import.songs[0].song;
    assert_eq!(autumn.meta.composer, "Joseph Kosma");
    assert_eq!(autumn.form, ["A", "A", "B", "C"]);
    let two_roads = &import.songs[4].song;
    assert_eq!(two_roads.form, ["Intro", "A", "A", "B"]);
    assert_eq!(two_roads.sections["A"].endings.len(), 2);
    // Ids are unique across the playlist, and so are song ids.
    let songs: Vec<&String> = import.songs.iter().map(|s| &s.song.id).collect();
    assert_eq!(songs, ["song-0", "song-1", "song-2", "song-3", "song-4"]);
}

#[test]
fn an_irealbook_link_imports_too() {
    let import = import(&fixture("ireal/tuesday-blues.txt"));
    assert_eq!(import.collection, None);
    let [imported] = &import.songs[..] else {
        panic!("one song: {import:?}");
    };
    let expected = chart_fixture("tuesday-blues");
    assert_eq!(imported.notes, []);
    assert_eq!(imported.song.meta.title, "Tuesday Blues");
    assert_eq!(imported.song.meta.key, "F major");
    assert_eq!(imported.song.form, ["A"]);
    assert_eq!(played(&imported.song), played(&expected));
}

/// A song in an `irealb://` link, with this chart (abbreviations allowed).
fn link(chart: &str) -> String {
    let song = format!(
        "Test, The=Doe Jane==Swing=A-==1r34LbKcu7{}=Jazz=0=3",
        obfuscation::scramble(chart)
    );
    let encoded: String = song
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    format!("irealb://{encoded}")
}

fn one(chart: &str) -> ImportedSong {
    let mut import = import(&link(chart));
    assert_eq!(import.failed, []);
    import.songs.remove(0)
}

fn bars(song: &Song, key: &str) -> Vec<String> {
    song.sections[key]
        .bars
        .iter()
        .map(|b| {
            b.chords
                .iter()
                .map(|c| format!("{}({})", c.symbol, c.beats))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

#[test]
fn meta_conventions() {
    let song = one("[C7XyQZ").song;
    assert_eq!(song.meta.title, "The Test");
    assert_eq!(song.meta.composer, "Jane Doe");
    assert_eq!(song.meta.key, "A minor");
    assert_eq!(song.meta.tempo, None, "0 means iReal's default");
    assert_eq!(song.meta.time_signature, "4/4");
    assert_eq!(
        composer_name("Jobim Antonio-Carlos"),
        "Antonio-Carlos Jobim"
    );
    assert_eq!(
        composer_name("Rodgers Richard Hart Lorenz"),
        "Rodgers Richard Hart Lorenz"
    );
    assert_eq!(key_name("Bb"), "Bb major");
    assert_eq!(key_name(""), "");
}

#[test]
fn repeats_and_empty_bars() {
    let song = one("[C7XyQ|XyQ|r|XyQ|n XyQ|D-7 n,G7,Z").song;
    assert_eq!(
        bars(&song, "A"),
        ["C7(4)", "", "C7(4)", "", "", "Dm7(3) G7(1)"],
        "an empty bar stays empty; `r` repeats two bars; N.C. alone is an empty bar"
    );
}

#[test]
fn notes_say_what_didnt_come_across() {
    let imported = one("[T44C7 <D.C. al Coda>XyQ|C7susadd3XyQ|T34D7 n Z Q");
    let notes: Vec<(Option<BarPlace>, &str)> = imported
        .notes
        .iter()
        .map(|n| (n.bar.clone(), n.message.as_str()))
        .collect();
    assert_eq!(
        notes,
        [
            (
                None,
                "Segno and coda signs aren’t imported: the form plays the bars as written."
            ),
            (None, "Bar 1: the text “D.C. al Coda” isn’t imported."),
            (
                None,
                "Bar 3: the time changes to 3/4. A song has one time signature here, so \
                 these bars don’t add up to the song’s."
            ),
            (
                None,
                "Bar 3: N.C. part-way through a bar isn’t kept; the chord before it goes on."
            ),
            (
                Some(BarPlace {
                    section: "A".into(),
                    ending: None,
                    index: 1
                }),
                "Can’t read “C7susadd3”: 'add' must be followed by 2, 4, 6, 9, 11 or 13 \
                 (at position 5)"
            ),
        ]
    );
    // The bars still came across.
    assert_eq!(
        bars(&imported.song, "A"),
        ["C7(4)", "C7susadd3(4)", "D7(3)"]
    );
}

#[test]
fn repeats_that_dont_fit_a_section_are_written_out() {
    // A repeat starting in A and ending in B: played A B A B.
    let imported = one("{*AC7XyQ|*BF7XyQ}");
    assert_eq!(imported.song.form, ["A", "B", "A", "B"]);
    assert_eq!(imported.song.sections.len(), 2);
    assert_eq!(
        imported.notes[0].message,
        "Repeats that don’t fit a section are written out as played."
    );
    // A section written out again with different bars gets its own key.
    let song = one("*A[C7XyQ]*B[F7XyQ]*A[G7XyQZ").song;
    assert_eq!(song.form, ["A", "B", "A2"]);
    assert_eq!(song.sections["A2"].label, "A");
}

#[test]
fn not_ireal() {
    assert!(!IReal.detects("title: Autumn Leaves"));
    assert!(IReal.import("hello", &mut Counter::default()).is_err());
    let import = import("irealb://Untitled%3Dnobody");
    assert_eq!(import.songs, []);
    assert_eq!(import.failed[0].message, "no chart found");
}

/// Exports `song` and reads it back.
fn round_trip(song: &Song) -> (crate::Export, ImportedSong) {
    use crate::Exporter;
    let export = IReal.export(song);
    let mut import = import(&export.text);
    assert_eq!(import.failed, [], "{}", export.text);
    assert_eq!(import.songs.len(), 1);
    (export, import.songs.remove(0))
}

#[test]
fn fixtures_round_trip() {
    let names = [
        "autumn-leaves",
        "harbor-lights",
        "lantern-waltz",
        "quick-changes",
        "tuesday-blues",
        "two-roads",
    ];
    for name in names {
        let song = chart_fixture(name);
        let (export, back) = round_trip(&song);
        assert_eq!(export.notes, [], "{name}");
        assert_eq!(back.notes, [], "{name}");
        let (a, b) = (&song.meta, &back.song.meta);
        assert_eq!(
            (
                &b.title,
                &b.composer,
                &b.key,
                &b.style,
                b.tempo,
                &b.time_signature
            ),
            (
                &a.title,
                &a.composer,
                &a.key,
                &a.style,
                a.tempo,
                &a.time_signature
            ),
            "{name}"
        );
        assert_eq!(played(&back.song), played(&song), "{name}");
        assert_eq!(
            shape(&back.song),
            shape(&song),
            "{name}: {:?}",
            back.song.form
        );
        assert_eq!(back.song.sections.len(), song.sections.len(), "{name}");
    }
}

#[test]
fn export_writes_repeats_and_endings_like_ireal() {
    use crate::Exporter;
    let song = chart_fixture("quick-changes");
    let text = IReal.export(&song).text;
    let decoded = percent_decode(text.strip_prefix("irealb://").unwrap());
    let fields: Vec<&str> = decoded.split('=').collect();
    assert_eq!(
        &fields[..6],
        [
            "Quick Changes",
            "Composer Unknown",
            "",
            "Up Tempo Swing",
            "Bb",
            ""
        ]
    );
    assert_eq!(fields[8], "240");
    let chart = obfuscation::unscramble(&fields[6][obfuscation::PREFIX.len()..]);
    assert_eq!(
        chart,
        "T44*A{Bb^7 G7 |C-7 F7 |D-7 G7 |C-7 F7 |F-7 Bb7 |Eb^7 Ab7 |N1D-7 G7 |C-7 F7 }\
         N2C-7 F7 |Bb6   ] *B[D7   | x  |G7   | x  |C7   | x  |F7   | x  ] \
         *A[Bb^7 G7 |C-7 F7 |D-7 G7 |C-7 F7 |F-7 Bb7 |Eb^7 Ab7 |C-7 F7 |Bb6   Z"
    );
}

#[test]
fn export_reports_what_it_cant_write() {
    use crate::Exporter;
    let mut n = 0;
    let song = Song::from_chart_text(
        "title: Odd\nkey: Q lydian\ntime: 11/8\nform: A E\n\n[A]\n| C(b5)(11) |\n\n[E: Coda]\n| H7(11) |\n",
        "odd",
        || {
            n += 1;
            ChordId::new(format!("c{n:07}"))
        },
    )
    .unwrap();
    let export = IReal.export(&song);
    let messages: Vec<String> = export.notes.iter().map(|n| n.message.clone()).collect();
    assert_eq!(
        messages,
        [
            "The key “Q lydian” can’t be written for iReal Pro; it is set to C.",
            "iReal Pro has no 11/8 time signature; the chart is written without one.",
            "iReal Pro has no way to write “b5” in “C(b5)”; it is written as C.",
            "iReal Pro has no rehearsal mark for section “Coda”; its name is written as text.",
            "“H7” can’t be read, so it is written as it stands.",
        ]
    );
    assert_eq!(
        export.notes[2].bar,
        Some(BarPlace {
            section: "A".into(),
            ending: None,
            index: 0
        })
    );
}

mod round_trip_props {
    use super::*;
    use guidetone_chart_model::{Bar, ChordEvent, Ending, Section};
    use proptest::prelude::*;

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
    fn song() -> impl Strategy<Value = Song> {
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

    proptest! {
        #[test]
        fn exported_songs_play_the_same_when_read_back(song in song()) {
            let (export, back) = round_trip(&song);
            prop_assert_eq!(&export.notes, &[]);
            prop_assert_eq!(played(&back.song), played(&song), "{}", export.text);
        }
    }
}

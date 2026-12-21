use guidetone_chart_model::{ChordId, Song};

use super::*;
use crate::test_ids::Counter;
use crate::test_support::{chart_fixture, fixture, played, shape};
use crate::{BarPlace, Importer};

fn import(input: &str) -> Import {
    IReal
        .import(input, &mut Counter::default())
        .expect("iReal data")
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
    use crate::test_support::random_song;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn exported_songs_play_the_same_when_read_back(song in random_song()) {
            let (export, back) = round_trip(&song);
            prop_assert_eq!(&export.notes, &[]);
            prop_assert_eq!(played(&back.song), played(&song), "{}", export.text);
        }
    }
}

#[test]
fn an_html_page_of_links_reads_back() {
    use crate::Exporter;
    let song = chart_fixture("autumn-leaves");
    let link = IReal.export(&song).text;
    let page = html_page("Autumn <Leaves>", &[(link, "Autumn Leaves".into())]);
    assert!(page.contains("<title>Autumn &lt;Leaves&gt;</title>"));
    let back = import(&page);
    assert_eq!(back.songs.len(), 1);
    assert_eq!(played(&back.songs[0].song), played(&song));
}

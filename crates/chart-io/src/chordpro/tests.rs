use guidetone_chart_model::Song;

use super::*;
use crate::test_ids::Counter;
use crate::test_support::{chart_fixture, fixture, played, random_song, shape};
use crate::{BarPlace, ImportedSong};

fn import(input: &str) -> Import {
    ChordPro
        .import(input, &mut Counter::default())
        .expect("ChordPro")
}

fn one(input: &str) -> ImportedSong {
    let mut import = import(input);
    assert_eq!(import.failed, []);
    assert_eq!(import.songs.len(), 1, "{import:?}");
    import.songs.remove(0)
}

/// Each bar of section `key` as `Sym(beats) …`.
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
fn detection() {
    assert!(ChordPro.detects(&fixture("chordpro/quick-changes.cho")));
    assert!(ChordPro.detects("{t: Something}\n[C]Hello"));
    assert!(!ChordPro.detects("title: Autumn Leaves\n| Cm7 | F7 |"));
    assert!(!ChordPro.detects("irealb://Autumn%20Leaves"));
    assert!(
        ChordPro
            .import("[C]just a line", &mut Counter::default())
            .is_err()
    );
}

#[test]
fn a_grid_with_repeats_and_endings() {
    let imported = one(&fixture("chordpro/quick-changes.cho"));
    let expected = chart_fixture("quick-changes");
    assert_eq!(imported.notes, []);
    let song = &imported.song;
    assert_eq!(song.meta.title, "Quick Changes");
    assert_eq!(song.meta.key, "Bb major");
    assert_eq!(song.meta.style, "Up Tempo Swing");
    assert_eq!(song.meta.tempo, Some(240));
    assert_eq!(song.form, ["A", "A", "Bridge", "A"]);
    assert_eq!(song.sections["A"].endings.len(), 2);
    assert_eq!(song.sections["Bridge"].label, "Bridge");
    assert_eq!(shape(song), shape(&expected));
    assert_eq!(played(song), played(&expected));
    assert_eq!(song.validate(), []);
}

#[test]
fn a_lyric_sheet_with_bar_lines() {
    let imported = one(&fixture("chordpro/tuesday-blues.cho"));
    let expected = chart_fixture("tuesday-blues");
    assert_eq!(imported.notes, [], "bar lines say how long chords last");
    let song = &imported.song;
    assert_eq!(song.form, ["Verse"]);
    assert_eq!(song.meta.key, "F major");
    assert_eq!(song.meta.tags, ["blues"]);
    assert_eq!(played(song), played(&expected));
}

#[test]
fn chords_without_bar_lines_get_a_bar_each() {
    let imported = one("{title: Guess}\n[C]Hello my [Am7]friend\n[*Rit.]and [N.C.]then [G7]gone\n");
    assert_eq!(
        bars(&imported.song, "A"),
        ["C(4)", "Am7(4)", "", "G7(4)"],
        "annotations are skipped; N.C. is an empty bar"
    );
    assert_eq!(
        imported.notes[0].message,
        "Lyric lines don’t say how long chords last: each chord without bar lines around \
         it was given a bar."
    );
}

#[test]
fn sections_choruses_and_paragraphs() {
    let text = "{title: Song}
{start_of_verse: Verse 1}
| [C]one | [F]two |
{end_of_verse}
{start_of_chorus}
| [G]three | [C]four |
{end_of_chorus}
{start_of_verse: Verse 1}
| [C]five | [F]six |
{end_of_verse}
{chorus}
{start_of_tab}
e|--3--|
{end_of_tab}

| [Am]seven |

| [Am]eight |
";
    let song = one(text).song;
    // The second Verse 1 plays the same chords, so it is the same section.
    assert_eq!(
        song.form,
        ["Verse1", "Chorus", "Verse1", "Chorus", "A", "A"]
    );
    assert_eq!(song.sections["Verse1"].label, "Verse 1");
    assert_eq!(bars(&song, "Chorus"), ["G(4)", "C(4)"]);
    assert_eq!(bars(&song, "A"), ["Am(4)"]);
}

#[test]
fn grid_cells() {
    let song = one("{time: 3/4}
{start_of_grid}
| C . . | D~E . . | %% | . . . | F . G |
{end_of_grid}")
    .song;
    assert_eq!(song.meta.time_signature, "3/4");
    assert_eq!(
        bars(&song, "A"),
        ["C(3)", "D(2) E(1)", "C(3)", "D(2) E(1)", "F(2) G(1)"],
        "`~` shares a cell; `%%` repeats two bars"
    );
}

#[test]
fn songs_in_one_file_and_reports() {
    let found = import(
        "{title: One}\n| [C]a | [Hm7]b |\n{new_song}\n{title: Two}\n| [G]c |\n{ns}\n{title: Empty}\nno chords\n",
    );
    assert_eq!(found.songs.len(), 2);
    assert_eq!(found.failed[0].title, "Empty");
    assert_eq!(found.failed[0].message, "no chords found");
    let notes = &found.songs[0].notes;
    assert_eq!(
        notes[0].bar,
        Some(BarPlace {
            section: "A".into(),
            ending: None,
            index: 1
        })
    );
    assert!(notes[0].message.starts_with("Can’t read “Hm7”"));
}

#[test]
fn export_writes_grids() {
    let song = chart_fixture("quick-changes");
    let export = ChordPro.export(&song);
    assert_eq!(export.notes, []);
    assert_eq!(
        export.text,
        "{title: Quick Changes}
{key: Bb}
{tempo: 240}
{time: 4/4}
{meta: style Up Tempo Swing}
{meta: tag rhythm changes}
{meta: tag fixture}

{start_of_grid label=\"A\"}
|: Bbmaj7 . G7 . | Cm7 . F7 . | Dm7 . G7 . | Cm7 . F7 . |
| Fm7 . Bb7 . | Ebmaj7 . Ab7 . |1 Dm7 . G7 . | Cm7 . F7 . :|
|2 Cm7 . F7 . | Bb6 . . . |
{end_of_grid}

{start_of_grid label=\"Bridge\"}
| D7 . . . | % | G7 . . . | % |
| C7 . . . | % | F7 . . . | % |
{end_of_grid}

{start_of_grid label=\"A\"}
| Bbmaj7 . G7 . | Cm7 . F7 . | Dm7 . G7 . | Cm7 . F7 . |
| Fm7 . Bb7 . | Ebmaj7 . Ab7 . | Cm7 . F7 . | Bb6 . . . |
{end_of_grid}
"
    );
}

#[test]
fn fixtures_round_trip() {
    for name in [
        "autumn-leaves",
        "harbor-lights",
        "lantern-waltz",
        "quick-changes",
        "tuesday-blues",
        "two-roads",
    ] {
        let song = chart_fixture(name);
        let export = ChordPro.export(&song);
        assert_eq!(export.notes, [], "{name}");
        let back = one(&export.text);
        assert_eq!(back.notes, [], "{name}");
        let (a, b) = (&song.meta, &back.song.meta);
        assert_eq!(
            (
                &b.title,
                &b.composer,
                &b.key,
                &b.style,
                b.tempo,
                &b.time_signature,
                &b.tags
            ),
            (
                &a.title,
                &a.composer,
                &a.key,
                &a.style,
                a.tempo,
                &a.time_signature,
                &a.tags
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
    }
}

mod round_trip_props {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn exported_songs_play_the_same_when_read_back(song in random_song()) {
            let export = ChordPro.export(&song);
            let back = one(&export.text);
            prop_assert_eq!(played(&back.song), played(&song), "{}", export.text);
        }
    }
}

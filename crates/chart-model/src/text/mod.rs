//! The chart text format: quick to type, easy to read in tests and diffs.
//!
//! ```text
//! title: Autumn Leaves
//! key: G minor
//! form: A A B C
//!
//! [A]
//! | Cm7 | F7 | Bbmaj7 | Ebmaj7 |
//! | Am7b5 | D7b9 | Gm6 | % |
//!
//! [B: Bridge]
//! | Am7b5 | D7b9 | Gm7 C7 | Fm7(3) Bb7(1) |
//! 1. | Ebmaj7 | % |
//! 2. | Ebmaj7 | Am7b5 D7b9 |
//! ```
//!
//! - **Headers** (`name: value`) come before the first section: `title`, `composer`,
//!   `key`, `style`, `tempo` (whole BPM), `time` (default `4/4`), `tags` (comma-separated)
//!   and `form` (space-separated section keys).
//! - **Sections** start with `[KEY]`, or `[KEY: label]` when the label differs from the
//!   key. Keys have no spaces, `:`, `[` or `]`.
//! - **Bar lines** start with `|`; bars are separated by `|`. A bar holds
//!   whitespace-separated chord symbols, which may not contain spaces. An empty bar
//!   (`|  |`) means no chord written.
//! - **Beats**: chords in a bar split the bar evenly; `Cm7(3) F7(1)` gives beats
//!   explicitly. A trailing `(digits)` is always beats, never part of the symbol. Chords
//!   without `(n)` share whatever the explicit ones leave.
//! - **`%`** alone in a bar repeats the previous bar. At the start of an ending it
//!   repeats the section's last bar before the endings.
//! - **Endings**: a line starting `1. |` begins the first ending, `2. |` the second, and
//!   so on, in order. Plain `|` lines after it continue that ending. (Endings play as
//!   described in [`Song::played_bars`](crate::Song::played_bars).)
//! - Lines starting with `#` are comments; blank lines are ignored.
//!
//! The format is **lossy**: it has no chord ids, voicing overrides or unknown fields.
//! Parsing creates fresh ids from a caller-supplied generator. Printing is canonical:
//! headers in a fixed order, empty ones left out, 4 bars per line, sections in form
//! order, a repeated bar printed as `%`, beats only when not an even split. So
//! `print(parse(print(song))) == print(song)`, and parsing a printed song gives back the
//! same song apart from ids and the lossy parts.

mod parse;
mod print;

use thiserror::Error;

use crate::time_signature::TimeSignatureError;

/// Bars per printed line.
pub const BARS_PER_LINE: usize = 4;

/// A chart text that could not be parsed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("line {line}: {kind}")]
pub struct ChartParseError {
    /// 1-based line number.
    pub line: usize,
    pub kind: ChartParseErrorKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ChartParseErrorKind {
    #[error("unknown header {0:?} (use title, composer, key, style, tempo, time, tags or form)")]
    UnknownHeader(String),
    #[error("header {0:?} appears more than once")]
    DuplicateHeader(String),
    #[error("headers must come before the first [section]")]
    HeaderAfterSection,
    #[error("tempo must be a whole number of BPM, not {0:?}")]
    BadTempo(String),
    #[error(transparent)]
    BadTimeSignature(#[from] TimeSignatureError),
    #[error("bad section header: use [A] or [A: label], with no spaces in the key")]
    BadSectionHeader,
    #[error("section [{0}] is defined twice")]
    DuplicateSection(String),
    #[error("bars must be inside a [section]")]
    BarsOutsideSection,
    #[error("expected ending {expected}., found {found}.")]
    EndingOutOfOrder { expected: usize, found: usize },
    #[error("'%' has no previous bar to repeat")]
    RepeatWithoutPrevious,
    #[error("'%' must be alone in its bar")]
    RepeatWithChords,
    #[error("beats must be a whole number of at least 1, as in Cm7(2): {0:?}")]
    BadBeats(String),
    #[error(
        "can't split {beats} beats evenly over {chords} chords; give beats explicitly, \
         as in Cm7(2) F7(2)"
    )]
    UnevenSplit { beats: u32, chords: usize },
    #[error("explicit beats leave none for the other chords in this {beats}-beat bar")]
    NoBeatsLeft { beats: u32 },
    #[error("expected a header (name: value), a [section] or a bar line starting with '|'")]
    UnexpectedLine,
}

/// A song that the text format cannot express without changing it.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{path}: {message}")]
pub struct ChartPrintError {
    /// JSON-style path of the offending value, e.g. `sections.A.bars[2].chords[0]`.
    pub path: String,
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::ChartParseErrorKind::*;
    use super::*;
    use crate::{Bar, ChordEvent, ChordId, Ending, Meta, Section, Song};
    use proptest::prelude::*;

    const AUTUMN_TEXT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/autumn-leaves.chart"
    ));
    const AUTUMN_JSON: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/autumn-leaves.jchart"
    ));

    /// Deterministic ids: c0000000, c0000001, …
    fn ids() -> impl FnMut() -> ChordId {
        let mut n = 0;
        move || {
            n += 1;
            ChordId::new(format!("c{:07}", n - 1))
        }
    }

    fn parse(text: &str) -> Result<Song, ChartParseError> {
        Song::from_chart_text(text, "song-id", ids())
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

    fn symbols(bar: &Bar) -> Vec<(&str, u32)> {
        bar.chords
            .iter()
            .map(|c| (c.symbol.as_str(), c.beats))
            .collect()
    }

    #[test]
    fn fixture_matches_json_and_prints_canonically() {
        let from_text = parse(AUTUMN_TEXT).unwrap();
        let from_json = Song::from_json(AUTUMN_JSON).unwrap();
        assert_eq!(textual(&from_text), textual(&from_json));
        assert_eq!(from_text.to_chart_text().unwrap(), AUTUMN_TEXT);
        assert_eq!(from_json.to_chart_text().unwrap(), AUTUMN_TEXT);
        assert!(
            from_text.validate().is_empty(),
            "{:#?}",
            from_text.validate()
        );
    }

    #[test]
    fn claude_md_example() {
        let song = parse(
            "title: Autumn Leaves\nkey: G minor\nform: A A B C\n\n[A]\n\
             | Cm7 | F7 | Bbmaj7 | Ebmaj7 |\n| Am7b5 | D7b9 | Gm6 | % |\n",
        )
        .unwrap();
        assert_eq!(song.meta.title, "Autumn Leaves");
        assert_eq!(song.form, ["A", "A", "B", "C"]);
        let bars = &song.sections["A"].bars;
        assert_eq!(bars.len(), 8);
        assert_eq!(symbols(&bars[7]), [("Gm6", 4)]);
        assert_ne!(
            bars[7].chords[0].id, bars[6].chords[0].id,
            "% gets fresh ids"
        );
    }

    #[test]
    fn beats() {
        let song = parse(
            "time: 3/4\n[A]\n| C F G | C(2) F | C(1) F(1) G(1) | C(2) |\n| C(5) | C(1) F G |",
        )
        .unwrap();
        let bars = &song.sections["A"].bars;
        assert_eq!(symbols(&bars[0]), [("C", 1), ("F", 1), ("G", 1)]);
        assert_eq!(symbols(&bars[1]), [("C", 2), ("F", 1)]);
        assert_eq!(symbols(&bars[2]), [("C", 1), ("F", 1), ("G", 1)]);
        assert_eq!(symbols(&bars[3]), [("C", 2)]);
        assert_eq!(symbols(&bars[4]), [("C", 5)]);
        assert_eq!(symbols(&bars[5]), [("C", 1), ("F", 1), ("G", 1)]);
    }

    #[test]
    fn parenthesized_symbols_are_not_beats() {
        let song = parse("[A]\n| C7(b9) | C7(b9,#11)(2) Fmaj7(#11)(2) | Cm(maj7) |").unwrap();
        let bars = &song.sections["A"].bars;
        assert_eq!(symbols(&bars[0]), [("C7(b9)", 4)]);
        assert_eq!(symbols(&bars[1]), [("C7(b9,#11)", 2), ("Fmaj7(#11)", 2)]);
        assert_eq!(symbols(&bars[2]), [("Cm(maj7)", 4)]);
    }

    #[test]
    fn sections_labels_endings_and_empty_bars() {
        let text = "\
# a comment
title: Test
form: A A B

[A: Head]
| C | Dm7 G7 |
|  | C |
1. | % | G7 |
2. | C |
   | % |

[B]
";
        let song = parse(text).unwrap();
        let a = &song.sections["A"];
        assert_eq!(a.label, "Head");
        assert_eq!(a.bars.len(), 4);
        assert!(a.bars[2].chords.is_empty());
        assert_eq!(a.endings.len(), 2);
        assert_eq!(
            symbols(&a.endings[0].bars[0]),
            [("C", 4)],
            "% repeats the last body bar"
        );
        assert_eq!(a.endings[1].bars.len(), 2);
        assert_eq!(song.sections["B"].label, "B");
        assert!(song.sections["B"].bars.is_empty());
        assert_eq!(
            song.to_chart_text().unwrap(),
            "\
title: Test
form: A A B

[A: Head]
| C | Dm7 G7 |  | C |
1. | C | G7 |
2. | C | % |

[B]
"
        );
    }

    #[test]
    fn all_headers() {
        let text = "\
title: Blue Bossa
composer: Kenny Dorham
key: C minor
style: Bossa Nova
tempo: 150
time: 3/4
tags: latin, standard
form: A
";
        let song = parse(text).unwrap();
        assert_eq!(
            song.meta,
            Meta {
                title: "Blue Bossa".into(),
                composer: "Kenny Dorham".into(),
                key: "C minor".into(),
                style: "Bossa Nova".into(),
                tempo: Some(150),
                time_signature: "3/4".into(),
                tags: vec!["latin".into(), "standard".into()],
                ..Meta::default()
            }
        );
        assert_eq!(song.to_chart_text().unwrap(), text);
    }

    #[test]
    fn parse_errors() {
        let cases: &[(&str, usize, ChartParseErrorKind)] = &[
            ("tittle: X", 1, UnknownHeader("tittle".into())),
            ("title: A\ntitle: B", 2, DuplicateHeader("title".into())),
            ("[A]\ntitle: X", 2, HeaderAfterSection),
            ("tempo: fast", 1, BadTempo("fast".into())),
            ("[A]\n[A]", 2, DuplicateSection("A".into())),
            ("[A B]", 1, BadSectionHeader),
            ("[]", 1, BadSectionHeader),
            ("[A", 1, BadSectionHeader),
            ("| C |", 1, BarsOutsideSection),
            (
                "[A]\n2. | C |",
                2,
                EndingOutOfOrder {
                    expected: 1,
                    found: 2,
                },
            ),
            ("[A]\n| % |", 2, RepeatWithoutPrevious),
            ("[A]\n1. | % |", 2, RepeatWithoutPrevious),
            ("[A]\n| C | % F |", 2, RepeatWithChords),
            ("[A]\n| C(0) |", 2, BadBeats("C(0)".into())),
            ("[A]\n| (2) |", 2, BadBeats("(2)".into())),
            (
                "[A]\n| C(99999999999) |",
                2,
                BadBeats("C(99999999999)".into()),
            ),
            (
                "[A]\n| C F G |",
                2,
                UnevenSplit {
                    beats: 4,
                    chords: 3,
                },
            ),
            ("[A]\n| C(4) F |", 2, NoBeatsLeft { beats: 4 }),
            ("[A]\nhello", 2, UnexpectedLine),
            ("title: X\n\nhello", 3, UnexpectedLine),
        ];
        for (text, line, kind) in cases {
            let err = parse(text).expect_err(text);
            assert_eq!((err.line, &err.kind), (*line, kind), "{text:?}: {err}");
        }
        assert!(matches!(
            parse("time: 4/3").unwrap_err().kind,
            BadTimeSignature(_)
        ));
        assert_eq!(
            parse("[A]\n| C F G |").unwrap_err().to_string(),
            "line 2: can't split 4 beats evenly over 3 chords; give beats explicitly, as in \
             Cm7(2) F7(2)"
        );
    }

    #[test]
    fn print_errors() {
        let chord = |symbol: &str| Bar {
            chords: vec![ChordEvent::new(ChordId::new("aaaaaaaa"), symbol, 4)],
            ..Bar::default()
        };
        let song_with = |f: &dyn Fn(&mut Song)| {
            let mut song = parse("[A]\n| C |").unwrap();
            f(&mut song);
            song.to_chart_text().unwrap_err().path
        };
        assert_eq!(
            song_with(&|s| s.meta.title = "two\nlines".into()),
            "meta.title"
        );
        assert_eq!(song_with(&|s| s.meta.key = " G".into()), "meta.key");
        assert_eq!(
            song_with(&|s| s.meta.time_signature = "4".into()),
            "meta.time_signature"
        );
        assert_eq!(
            song_with(&|s| s.meta.tags = vec!["a,b".into()]),
            "meta.tags[0]"
        );
        assert_eq!(song_with(&|s| s.form = vec!["A B".into()]), "form[0]");
        assert_eq!(
            song_with(&|s| s.sections.get_mut("A").unwrap().bars[0] = chord("C 7")),
            "sections.A.bars[0].chords[0]"
        );
        assert_eq!(
            song_with(&|s| s.sections.get_mut("A").unwrap().bars[0] = chord("C(9)")),
            "sections.A.bars[0].chords[0]"
        );
        assert_eq!(
            song_with(&|s| s.sections.get_mut("A").unwrap().label = "x]".into()),
            "sections.A.label"
        );
        assert_eq!(
            song_with(&|s| s
                .sections
                .get_mut("A")
                .unwrap()
                .endings
                .push(Ending::default())),
            "sections.A.endings[0]"
        );
        assert_eq!(
            song_with(&|s| {
                let a = s.sections.remove("A").unwrap();
                s.sections.insert("A:1".into(), a);
            }),
            "sections.A:1"
        );
    }

    #[test]
    fn section_order_follows_form_then_key() {
        let song = parse("form: B A\n[A]\n| C |\n[Z]\n| C |\n[B]\n| C |").unwrap();
        let text = song.to_chart_text().unwrap();
        let headers: Vec<_> = text.lines().filter(|l| l.starts_with('[')).collect();
        assert_eq!(headers, ["[B]", "[A]", "[Z]"]);
    }

    // --- properties ----------------------------------------------------------------

    fn bars(ts_beats: u32) -> impl Strategy<Value = Vec<Bar>> {
        let chord = (
            "[A-G][b#]?(m7|7|maj7|ø7|6/9|7\\(b9\\)|m\\(maj7\\))?",
            1..=6u32,
        );
        let bar = prop_oneof![
            // Even split.
            prop::sample::select(vec![1usize, 2, 4])
                .prop_flat_map(move |n| prop::collection::vec(chord.0, n..=n))
                .prop_filter_map("even split", move |syms| {
                    let n = syms.len() as u32;
                    (ts_beats % n == 0)
                        .then(|| syms.into_iter().map(|s| (s, ts_beats / n)).collect())
                }),
            // Explicit beats.
            prop::collection::vec(chord, 0..4),
        ]
        .prop_map(|chords: Vec<(String, u32)>| Bar {
            chords: chords
                .into_iter()
                .map(|(s, b)| ChordEvent::new(ChordId::new("x"), s, b))
                .collect(),
            ..Bar::default()
        });
        prop::collection::vec(bar, 0..10)
    }

    fn song() -> impl Strategy<Value = Song> {
        prop::sample::select(vec![(4u32, 4u32), (3, 4), (6, 8), (5, 4)]).prop_flat_map(
            |(beats, unit)| {
                let section = (
                    prop_oneof![
                        Just(None),
                        "[A-Za-z][A-Za-z ():]{0,6}[A-Za-z)]".prop_map(Some)
                    ],
                    bars(beats),
                    prop::collection::vec(
                        bars(beats).prop_filter("non-empty", |b| !b.is_empty()),
                        0..3,
                    ),
                );
                let meta = (
                    prop_oneof![Just(String::new()), "[A-Za-z][A-Za-z' ]{0,10}[a-z]"],
                    prop_oneof![Just(String::new()), "[A-G][b#]? (major|minor)"],
                    prop::option::of(40..400u32),
                    prop::collection::vec("[a-z][a-z ]{0,4}[a-z]", 0..3),
                );
                (
                    meta,
                    prop::collection::vec("[A-D]|Intro|Coda", 0..6),
                    prop::collection::btree_map("[A-D]|Intro|Coda", section, 0..4),
                )
                    .prop_map(
                        move |((title, key, tempo, tags), form, sections)| {
                            let mut song = Song::new("");
                            song.meta = Meta {
                                title,
                                key,
                                tempo,
                                tags,
                                time_signature: format!("{beats}/{unit}"),
                                ..Meta::default()
                            };
                            song.form = form;
                            song.sections = sections
                                .into_iter()
                                .map(|(k, (label, bars, endings))| {
                                    let section = Section {
                                        label: label.unwrap_or_else(|| k.clone()),
                                        bars,
                                        endings: endings
                                            .into_iter()
                                            .map(|bars| Ending {
                                                bars,
                                                ..Ending::default()
                                            })
                                            .collect(),
                                        ..Section::default()
                                    };
                                    (k, section)
                                })
                                .collect();
                            song
                        },
                    )
            },
        )
    }

    proptest! {
        #[test]
        fn printed_text_parses_back_to_the_same_song(song in song()) {
            let text = song.to_chart_text().unwrap();
            let parsed = parse(&text).unwrap();
            prop_assert_eq!(textual(&parsed), textual(&song), "{}", text);
            prop_assert_eq!(parsed.to_chart_text().unwrap(), text);
        }

        #[test]
        fn parser_never_panics(text in "\\PC{0,80}") {
            let _ = parse(&text);
        }

        #[test]
        fn parser_never_panics_on_chartlike_noise(
            text in "([a-z]{1,6}: [A-Za-z0-9 ,/]{0,8}\n|\\[[A-Z: ]{0,4}\\]?\n|[0-9]\\. |\\| [A-G%()0-9 b#m7|]{0,12}\n|#.{0,5}\n){0,8}"
        ) {
            let _ = parse(&text);
        }
    }
}

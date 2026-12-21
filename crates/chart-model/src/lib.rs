//! Song/Section/Bar/ChordEvent model, serde, schema migrations, chart text format.
//!
//! The `.jchart` JSON file is the source of truth for a song. This crate defines its
//! shape ([`Song`]), loads and saves it ([`Song::from_json`], [`Song::to_json`]),
//! upgrades old schema versions, validates documents ([`Song::validate`]) and expands the
//! form into playing order ([`Song::played_bars`]). Setlists (`.jset`) are
//! [`Setlist`]. It also reads and writes the chart
//! text format ([`Song::from_chart_text`], [`Song::to_chart_text`]).
//!
//! Pure Rust with no Tauri dependency and no randomness; must compile to
//! `wasm32-unknown-unknown`. Callers create song UUIDs and chord ids.

mod analysis;
mod form;
mod id;
mod json;
mod migrate;
mod pin;
mod setlist;
mod song;
mod suggestions;
mod text;
mod time_signature;
mod validate;
mod voicings;

pub use analysis::{
    ChordLabel, FunctionName, Label, SectionKey, SongAnalysis, UnitKindName, UnitView,
    song_analysis,
};
pub use form::PlayedBar;
pub use id::ChordId;
pub use json::LoadError;
pub use pin::{GuitarPin, PianoPin, VoicingPin};
pub use setlist::{CURRENT_SETLIST_SCHEMA_VERSION, Setlist, SetlistEntry};
pub use song::{Bar, ChordEvent, Ending, Extra, Meta, Section, Song};
pub use suggestions::{
    EditView, NextChordView, SuggestionView, song_next_chords, song_suggestions,
};
pub use text::{
    BARS_PER_LINE, BarCell, BarChord, ChartParseError, ChartParseErrorKind, ChartPrintError,
    format_bar_cell, is_section_key, parse_bar_cell,
};
pub use time_signature::{TimeSignature, TimeSignatureError};
pub use validate::{Issue, Severity};
pub use voicings::{
    BarreView, ChordDiagram, ChordVoicings, Diagram, GuitarView, PianoView, PinnedInfo,
    VoicingSettings, chord_voicings, song_diagrams,
};

/// The `schema_version` this build reads and writes. Every bump needs a migration step
/// in `migrate.rs`.
pub const CURRENT_SCHEMA_VERSION: u32 = 1;

/// Version of this crate, from `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::Value;

    #[test]
    fn version_is_set() {
        assert!(!VERSION.is_empty());
    }

    fn extra() -> impl Strategy<Value = Extra> {
        prop::collection::btree_map(
            "x_[a-z]{1,6}",
            prop_oneof![
                any::<bool>().prop_map(Value::from),
                any::<i64>().prop_map(Value::from),
                "[a-zA-Z0-9 ♭♯Δø]{0,8}".prop_map(Value::from),
                Just(Value::Null),
            ],
            0..3,
        )
    }

    fn chord() -> impl Strategy<Value = ChordEvent> {
        (
            "[a-z0-9]{8}",
            "[A-G][b#]?(m7|7|maj7|ø7|6/9)?",
            1..=8u32,
            extra(),
        )
            .prop_map(|(id, symbol, beats, extra)| ChordEvent {
                id: ChordId::new(id),
                symbol,
                beats,
                extra,
            })
    }

    fn bars() -> impl Strategy<Value = Vec<Bar>> {
        prop::collection::vec(
            (prop::collection::vec(chord(), 0..3), extra())
                .prop_map(|(chords, extra)| Bar { chords, extra }),
            0..4,
        )
    }

    fn song() -> impl Strategy<Value = Song> {
        let section = (
            ".{0,6}",
            bars(),
            prop::collection::vec((bars(), extra()), 0..3),
            extra(),
        )
            .prop_map(|(label, bars, endings, extra)| Section {
                label,
                bars,
                endings: endings
                    .into_iter()
                    .map(|(bars, extra)| Ending { bars, extra })
                    .collect(),
                extra,
            });
        let meta = (
            ".{0,10}",
            ".{0,10}",
            prop::option::of(40..400u32),
            "[1-9]/[248]",
            prop::collection::vec("[a-z]{1,5}", 0..3),
            extra(),
        )
            .prop_map(|(title, key, tempo, time_signature, tags, extra)| Meta {
                title,
                key,
                tempo,
                time_signature,
                tags,
                extra,
                ..Meta::default()
            });
        (
            "[0-9a-f-]{36}",
            meta,
            prop::collection::vec("[A-D]", 0..5),
            prop::collection::btree_map("[A-D]", section, 0..4),
            prop::collection::btree_map(
                "[a-z0-9]{8}".prop_map(ChordId::new),
                (prop::collection::vec(36u8..90, 1..5), extra()).prop_map(|(mut notes, extra)| {
                    notes.sort_unstable();
                    notes.dedup();
                    VoicingPin {
                        piano: Some(PianoPin {
                            notes,
                            template: None,
                            extra: Extra::new(),
                        }),
                        extra,
                        ..VoicingPin::default()
                    }
                }),
                0..2,
            ),
            extra(),
        )
            .prop_map(
                |(id, meta, form, sections, voicing_overrides, extra)| Song {
                    schema_version: CURRENT_SCHEMA_VERSION,
                    id,
                    meta,
                    form,
                    sections,
                    voicing_overrides,
                    extra,
                },
            )
    }

    proptest! {
        #[test]
        fn json_round_trips(song in song()) {
            let text = song.to_json();
            prop_assert_eq!(Song::from_json(&text).unwrap(), song.clone());
            prop_assert_eq!(Song::from_json(&text).unwrap().to_json(), text);
        }

        #[test]
        fn from_json_never_panics(text in "\\PC{0,64}") {
            let _ = Song::from_json(&text);
        }

        #[test]
        fn validate_and_played_bars_never_panic(song in song()) {
            let _ = song.validate();
            let _ = song.played_bars();
        }
    }
}

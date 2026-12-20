//! Loading and saving `.jchart` (JSON) documents, with schema migration on load.
//!
//! Load reads `schema_version` first. Files at an older version are upgraded step by
//! step in [`crate::migrate`] before being deserialized; files from a newer app are
//! refused rather than silently losing data.

use serde_json::Value;
use thiserror::Error;

use crate::song::Song;
use crate::{CURRENT_SCHEMA_VERSION, migrate};

#[derive(Debug, Error)]
pub enum LoadError {
    #[error("not valid JSON: {0}")]
    Json(#[source] serde_json::Error),
    #[error("schema_version is missing or not a positive integer")]
    MissingSchemaVersion,
    #[error(
        "this file has schema_version {found}, but this version of Guidetone only reads up to \
         {supported}; update Guidetone to open it"
    )]
    TooNew { found: u64, supported: u32 },
    #[error("could not upgrade from schema_version {from}: {message}")]
    Migration { from: u32, message: String },
    #[error("not a valid .jchart document: {0}")]
    Shape(#[source] serde_json::Error),
}

impl Song {
    /// Parses a `.jchart` document, migrating it to [`CURRENT_SCHEMA_VERSION`] if needed.
    /// Unknown fields are kept. Doesn't run [`validate`](Song::validate).
    pub fn from_json(text: &str) -> Result<Song, LoadError> {
        let mut value: Value = serde_json::from_str(text).map_err(LoadError::Json)?;
        let version = value
            .get("schema_version")
            .and_then(Value::as_u64)
            .filter(|&v| v >= 1)
            .ok_or(LoadError::MissingSchemaVersion)?;
        let version = u32::try_from(version)
            .ok()
            .filter(|&v| v <= CURRENT_SCHEMA_VERSION)
            .ok_or(LoadError::TooNew {
                found: version,
                supported: CURRENT_SCHEMA_VERSION,
            })?;
        migrate::to_current(&mut value, version)?;
        serde_json::from_value(value).map_err(LoadError::Shape)
    }

    /// The document as pretty-printed JSON (2-space indent, trailing newline). Map keys
    /// are sorted, so saving the same song twice gives identical bytes.
    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(self)
            .expect("a Song always serializes: all map keys are strings");
        text.push('\n');
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChordEvent, ChordId, Section};
    use serde_json::json;

    const AUTUMN_LEAVES: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/autumn-leaves.jchart"
    ));

    #[test]
    fn fixture_loads_validates_and_saves_byte_identical() {
        let song = Song::from_json(AUTUMN_LEAVES).unwrap();
        assert_eq!(song.meta.title, "Autumn Leaves");
        assert_eq!(song.form, ["A", "A", "B", "C"]);
        assert_eq!(song.sections["A"].bars[0].chords[0].symbol, "Cm7");
        assert!(song.validate().is_empty(), "{:#?}", song.validate());
        assert_eq!(song.to_json(), AUTUMN_LEAVES);
    }

    #[test]
    fn minimal_document_fills_defaults() {
        let song = Song::from_json(r#"{ "schema_version": 1, "id": "x" }"#).unwrap();
        assert_eq!(song.meta.time_signature, "4/4");
        assert!(song.form.is_empty() && song.sections.is_empty());
    }

    #[test]
    fn unknown_fields_survive_round_trip_at_every_level() {
        let doc = json!({
            "schema_version": 1,
            "id": "0d6e1f0c-3b7a-4f3e-9c55-2b1a8d7e6f40",
            "top_level_future": { "nested": [1, 2, 3] },
            "meta": {
                "title": "T", "composer": "", "key": "", "style": "",
                "time_signature": "3/4", "tags": [], "lyricist": "Someone"
            },
            "form": ["A"],
            "sections": {
                "A": {
                    "label": "A",
                    "color": "blue",
                    "bars": [{
                        "rehearsal_mark": "A1",
                        "chords": [{ "id": "aaaaaaaa", "symbol": "Cm7", "beats": 3, "accent": true }]
                    }],
                    "endings": [{ "bars": [], "volta_text": "1." }]
                }
            },
            "voicing_overrides": { "aaaaaaaa": { "piano": "rootless-a", "future": 1 } }
        });
        let song = Song::from_json(&doc.to_string()).unwrap();
        assert_eq!(
            song.extra["top_level_future"],
            json!({ "nested": [1, 2, 3] })
        );
        assert_eq!(song.meta.extra["lyricist"], "Someone");
        let section = &song.sections["A"];
        assert_eq!(section.extra["color"], "blue");
        assert_eq!(section.bars[0].extra["rehearsal_mark"], "A1");
        assert_eq!(section.bars[0].chords[0].extra["accent"], true);
        assert_eq!(section.endings[0].extra["volta_text"], "1.");

        let saved: Value = serde_json::from_str(&song.to_json()).unwrap();
        assert_eq!(saved, doc);
    }

    #[test]
    fn rejects_bad_versions() {
        assert!(matches!(
            Song::from_json(r#"{ "id": "x" }"#),
            Err(LoadError::MissingSchemaVersion)
        ));
        for v in ["0", "-1", "1.5", "\"1\"", "null"] {
            let doc = format!(r#"{{ "schema_version": {v}, "id": "x" }}"#);
            assert!(
                matches!(Song::from_json(&doc), Err(LoadError::MissingSchemaVersion)),
                "{v}"
            );
        }
        for v in ["2", "4294967296"] {
            let doc = format!(r#"{{ "schema_version": {v}, "id": "x" }}"#);
            let err = Song::from_json(&doc).unwrap_err();
            assert!(
                matches!(err, LoadError::TooNew { supported: 1, .. }),
                "{v}: {err}"
            );
        }
    }

    #[test]
    fn reports_syntax_and_shape_errors() {
        let err = Song::from_json("{ \"schema_version\": 1,\n  oops }").unwrap_err();
        assert!(matches!(err, LoadError::Json(_)));
        assert!(err.to_string().contains("line 2"), "{err}");

        let doc = r#"{ "schema_version": 1, "id": "x", "form": "A A B A" }"#;
        assert!(matches!(Song::from_json(doc), Err(LoadError::Shape(_))));
        let doc = r#"{ "schema_version": 1, "id": "x", "sections": { "A": { "label": "A",
            "bars": [{ "chords": [{ "id": "aaaaaaaa", "symbol": "C" }] }] } } }"#;
        let err = Song::from_json(doc).unwrap_err();
        assert!(err.to_string().contains("beats"), "{err}");
    }

    #[test]
    fn new_song_saves_and_reloads() {
        let mut song = Song::new("0d6e1f0c-3b7a-4f3e-9c55-2b1a8d7e6f40");
        song.form = vec!["A".into()];
        let mut section = Section {
            label: "A".into(),
            ..Section::default()
        };
        section.bars.push(crate::Bar {
            chords: vec![ChordEvent::new(ChordId::new("k3f9x2qa"), "F7", 4)],
            ..Default::default()
        });
        song.sections.insert("A".into(), section);
        assert_eq!(Song::from_json(&song.to_json()).unwrap(), song);
    }
}

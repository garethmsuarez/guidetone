//! Setlists: `.jset` JSON files listing songs by id.
//!
//! ```json
//! {
//!   "schema_version": 1,
//!   "id": "uuid-v4",
//!   "name": "Friday at the Lantern",
//!   "songs": [ { "song_id": "31a6e07b-d24b-4e9f-9b87-62423eef058d" } ]
//! }
//! ```
//!
//! Songs are referenced by their `id`, not their path, so renaming or moving a song file
//! doesn't break a setlist. Each entry is an object rather than a bare id so per-gig
//! details (a different key, a note) can be added later without a migration. Unknown
//! fields are kept, as in songs.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::json::LoadError;
use crate::song::Extra;

/// The `schema_version` of `.jset` files this build reads and writes. Separate from the
/// song schema; a bump needs a migration like songs do.
pub const CURRENT_SETLIST_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Setlist {
    pub schema_version: u32,
    /// UUID v4, created by the caller.
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// Songs in playing order. The same song may appear more than once.
    #[serde(default)]
    pub songs: Vec<SetlistEntry>,
    #[serde(flatten)]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub extra: Extra,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SetlistEntry {
    /// The `id` of the song (not its path).
    pub song_id: String,
    #[serde(flatten)]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub extra: Extra,
}

impl SetlistEntry {
    pub fn new(song_id: impl Into<String>) -> Self {
        Self {
            song_id: song_id.into(),
            extra: Extra::new(),
        }
    }
}

impl Setlist {
    /// An empty setlist at the current schema version.
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            schema_version: CURRENT_SETLIST_SCHEMA_VERSION,
            id: id.into(),
            name: name.into(),
            songs: Vec::new(),
            extra: Extra::new(),
        }
    }

    /// Parses a `.jset` document. Files from a newer schema are refused.
    pub fn from_json(text: &str) -> Result<Self, LoadError> {
        let value: Value = serde_json::from_str(text).map_err(LoadError::Json)?;
        let version = value
            .get("schema_version")
            .and_then(Value::as_u64)
            .filter(|&v| v >= 1)
            .ok_or(LoadError::MissingSchemaVersion)?;
        if version > u64::from(CURRENT_SETLIST_SCHEMA_VERSION) {
            return Err(LoadError::TooNew {
                found: version,
                supported: CURRENT_SETLIST_SCHEMA_VERSION,
            });
        }
        serde_json::from_value(value).map_err(LoadError::Shape)
    }

    /// Pretty-printed JSON with a trailing newline, like songs.
    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(self)
            .expect("a Setlist always serializes: all map keys are strings");
        text.push('\n');
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn round_trips_with_unknown_fields() {
        let doc = json!({
            "schema_version": 1,
            "id": "a1",
            "name": "Friday",
            "venue": "The Lantern",
            "songs": [
                { "song_id": "s1", "key": "Bb major" },
                { "song_id": "s2" },
                { "song_id": "s1" }
            ]
        });
        let setlist = Setlist::from_json(&doc.to_string()).unwrap();
        assert_eq!(setlist.name, "Friday");
        assert_eq!(setlist.extra["venue"], "The Lantern");
        assert_eq!(setlist.songs[0].extra["key"], "Bb major");
        assert_eq!(setlist.songs.len(), 3);
        let again: Value = serde_json::from_str(&setlist.to_json()).unwrap();
        assert_eq!(again, doc);
    }

    #[test]
    fn new_setlist_round_trips() {
        let mut setlist = Setlist::new("id", "Gig");
        setlist.songs.push(SetlistEntry::new("s1"));
        assert_eq!(Setlist::from_json(&setlist.to_json()).unwrap(), setlist);
    }

    #[test]
    fn refuses_bad_and_newer_files() {
        assert!(matches!(Setlist::from_json("{"), Err(LoadError::Json(_))));
        assert!(matches!(
            Setlist::from_json(r#"{ "id": "x" }"#),
            Err(LoadError::MissingSchemaVersion)
        ));
        assert!(matches!(
            Setlist::from_json(r#"{ "schema_version": 2, "id": "x" }"#),
            Err(LoadError::TooNew { found: 2, .. })
        ));
        assert!(matches!(
            Setlist::from_json(r#"{ "schema_version": 1, "songs": [] }"#),
            Err(LoadError::Shape(_))
        ));
    }
}

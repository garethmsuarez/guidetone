//! The song document: the in-memory form of a `.jchart` file.
//!
//! Every struct keeps fields it doesn't know in `extra`, so a file written by a newer
//! build (or edited by hand) survives a load/save round trip.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::CURRENT_SCHEMA_VERSION;
use crate::id::ChordId;

/// Unknown fields, preserved on round trip.
///
/// Left out of the generated TypeScript types: the keys still travel over IPC as
/// siblings of the known fields, and survive edits that copy objects (Immer), so the
/// frontend keeps them without seeing them; typos in known field names stay type errors.
pub type Extra = BTreeMap<String, Value>;

/// TypeScript shape of arbitrary JSON, for fields held as [`Value`]. specta's own
/// mapping of `Value` is refused by the exporter because a JSON number may be an `i64`;
/// JavaScript reads every JSON number as a `number` anyway.
#[cfg(feature = "specta")]
#[derive(Serialize, specta::Type)]
#[serde(untagged)]
#[allow(dead_code)] // never built: it only describes `Value` to specta
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Song {
    pub schema_version: u32,
    /// UUID v4, created by the caller (this crate does no randomness, to stay wasm-clean).
    pub id: String,
    #[serde(default)]
    pub meta: Meta,
    /// Section keys in playing order, e.g. `["A", "A", "B", "A"]`. Repeats never copy bars.
    #[serde(default)]
    pub form: Vec<String>,
    #[serde(default)]
    pub sections: BTreeMap<String, Section>,
    /// Per-chord voicing choices, keyed by chord-event id. Kept apart from the harmony so
    /// the chords can change without losing them. The value shape is not defined yet.
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(type = BTreeMap<ChordId, JsonValue>))]
    pub voicing_overrides: BTreeMap<ChordId, Value>,
    #[serde(flatten)]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub extra: Extra,
}

impl Song {
    /// An empty song at the current schema version.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            id: id.into(),
            meta: Meta::default(),
            form: Vec::new(),
            sections: BTreeMap::new(),
            voicing_overrides: BTreeMap::new(),
            extra: Extra::new(),
        }
    }

    /// Every bar in the document with its JSON-style path (`sections.A.bars[2]`,
    /// `sections.A.endings[0].bars[1]`), sections in key order.
    pub fn bars_with_paths(&self) -> Vec<(String, &Bar)> {
        let mut out = Vec::new();
        for (key, section) in &self.sections {
            for (i, bar) in section.bars.iter().enumerate() {
                out.push((format!("sections.{key}.bars[{i}]"), bar));
            }
            for (e, ending) in section.endings.iter().enumerate() {
                for (i, bar) in ending.bars.iter().enumerate() {
                    out.push((format!("sections.{key}.endings[{e}].bars[{i}]"), bar));
                }
            }
        }
        out
    }

    /// Every chord event in the document, in [`bars_with_paths`](Self::bars_with_paths) order.
    pub fn chord_events(&self) -> impl Iterator<Item = &ChordEvent> {
        self.sections.values().flat_map(|s| {
            s.bars
                .iter()
                .chain(s.endings.iter().flat_map(|e| &e.bars))
                .flat_map(|b| &b.chords)
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(default)]
pub struct Meta {
    pub title: String,
    pub composer: String,
    /// As written, e.g. `"G minor"`.
    pub key: String,
    pub style: String,
    /// Beats per minute.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tempo: Option<u32>,
    /// As written, e.g. `"4/4"`; see [`TimeSignature`](crate::TimeSignature).
    pub time_signature: String,
    pub tags: Vec<String>,
    #[serde(flatten)]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub extra: Extra,
}

impl Default for Meta {
    fn default() -> Self {
        Self {
            title: String::new(),
            composer: String::new(),
            key: String::new(),
            style: String::new(),
            tempo: None,
            time_signature: "4/4".to_owned(),
            tags: Vec::new(),
            extra: Extra::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Section {
    /// Display label; may differ from the map key (`"A (head)"`).
    pub label: String,
    #[serde(default)]
    pub bars: Vec<Bar>,
    /// The Nth time the form plays this section, it plays `bars` then `endings[N]`; when
    /// the form plays it more times than there are endings, the last ending repeats.
    #[serde(default)]
    pub endings: Vec<Ending>,
    #[serde(flatten)]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub extra: Extra,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Ending {
    #[serde(default)]
    pub bars: Vec<Bar>,
    #[serde(flatten)]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub extra: Extra,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Bar {
    /// Empty means a bar with no chord written (e.g. a sketch, or N.C.).
    #[serde(default)]
    pub chords: Vec<ChordEvent>,
    #[serde(flatten)]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub extra: Extra,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ChordEvent {
    /// Stable id; `voicing_overrides` refers to chords by it.
    pub id: ChordId,
    /// The symbol exactly as written. Parse it with `guidetone-theory-core`; never
    /// rewrite it here, so that parser improvements apply to old files.
    pub symbol: String,
    pub beats: u32,
    #[serde(flatten)]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub extra: Extra,
}

impl ChordEvent {
    pub fn new(id: ChordId, symbol: impl Into<String>, beats: u32) -> Self {
        Self {
            id,
            symbol: symbol.into(),
            beats,
            extra: Extra::new(),
        }
    }
}

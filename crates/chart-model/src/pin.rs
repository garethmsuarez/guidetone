//! Pinned voicings: the values of [`Song::voicing_overrides`](crate::Song), keyed by
//! chord id. A pin stores the exact notes chosen, so it stays as chosen even when the
//! voicing generator changes:
//!
//! ```json
//! {
//!   "piano": { "notes": [52, 57, 58, 62], "template": "rootless_a" },
//!   "guitar": { "frets": [null, 3, 5, 3, 4, null], "tuning": [40, 45, 50, 55, 59, 64], "capo": 0 }
//! }
//! ```
//!
//! Either instrument may be missing. Notes are MIDI numbers (middle C = 60); frets go
//! lowest string first, `null` for a muted string, counted from the capo.

use serde::{Deserialize, Serialize};

use crate::song::Extra;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct VoicingPin {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piano: Option<PianoPin>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guitar: Option<GuitarPin>,
    #[serde(flatten)]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub extra: Extra,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PianoPin {
    /// MIDI notes, lowest first.
    pub notes: Vec<u8>,
    /// The template it came from (`rootless_a`, `drop2`, …), for display only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    #[serde(flatten)]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub extra: Extra,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct GuitarPin {
    /// Per string, lowest first: `None` muted, else the fret above the capo.
    pub frets: Vec<Option<u8>>,
    /// Open-string MIDI notes the frets are for, lowest string first.
    pub tuning: Vec<u8>,
    #[serde(default)]
    pub capo: u8,
    #[serde(flatten)]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub extra: Extra,
}

impl VoicingPin {
    pub fn is_empty(&self) -> bool {
        self.piano.is_none() && self.guitar.is_none() && self.extra.is_empty()
    }

    /// What is wrong with the pin's data, as `(path suffix, message)`: empty or
    /// unordered notes, frets that don't match the tuning, nothing sounding.
    pub(crate) fn problems(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        if let Some(piano) = &self.piano {
            if piano.notes.is_empty() {
                out.push((
                    "piano.notes".into(),
                    "a pinned piano voicing has no notes".into(),
                ));
            } else if !piano.notes.windows(2).all(|w| w[0] < w[1])
                || piano.notes.iter().any(|&n| n > 127)
            {
                out.push((
                    "piano.notes".into(),
                    "pinned piano notes must rise and be MIDI notes (0–127)".into(),
                ));
            }
        }
        if let Some(guitar) = &self.guitar {
            if guitar.tuning.is_empty() || guitar.frets.len() != guitar.tuning.len() {
                out.push((
                    "guitar.frets".into(),
                    "a pinned fingering needs one fret (or null) per string of its tuning".into(),
                ));
            } else if guitar.frets.iter().all(Option::is_none) {
                out.push((
                    "guitar.frets".into(),
                    "a pinned fingering has no sounding string".into(),
                ));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn round_trips_with_unknown_fields() {
        let doc = json!({
            "piano": { "notes": [52, 57, 58, 62], "template": "rootless_a", "hand": "left" },
            "guitar": { "frets": [null, 3, 5, 3, 4, null], "tuning": [40, 45, 50, 55, 59, 64], "capo": 0 },
            "future": 1
        });
        let pin: VoicingPin = serde_json::from_value(doc.clone()).unwrap();
        assert_eq!(pin.piano.as_ref().unwrap().notes, [52, 57, 58, 62]);
        assert_eq!(pin.guitar.as_ref().unwrap().frets[1], Some(3));
        assert_eq!(serde_json::to_value(&pin).unwrap(), doc);
        assert!(pin.problems().is_empty());
    }

    #[test]
    fn reports_bad_data() {
        let pin = VoicingPin {
            piano: Some(PianoPin {
                notes: vec![60, 55],
                ..PianoPin::default()
            }),
            guitar: Some(GuitarPin {
                frets: vec![Some(1)],
                tuning: vec![40, 45],
                ..GuitarPin::default()
            }),
            ..VoicingPin::default()
        };
        let paths: Vec<String> = pin.problems().into_iter().map(|(p, _)| p).collect();
        assert_eq!(paths, ["piano.notes", "guitar.frets"]);
    }
}

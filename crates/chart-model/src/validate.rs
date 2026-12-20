//! Document validation, run before save.
//!
//! Errors are documents the app must not write (broken references, duplicate ids).
//! Warnings are worth showing but may be intended (a 3-beat bar in 4/4 as a pickup).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::CURRENT_SCHEMA_VERSION;
use crate::song::Song;
use crate::time_signature::TimeSignature;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

/// One problem, located by a JSON-style path such as `sections.A.bars[2].chords[0]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Issue {
    pub severity: Severity,
    pub path: String,
    pub message: String,
}

impl Song {
    /// All problems in the document; empty means valid.
    pub fn validate(&self) -> Vec<Issue> {
        let mut issues = Vec::new();
        let mut error = |path: String, message: String| {
            issues.push(Issue {
                severity: Severity::Error,
                path,
                message,
            });
        };

        if self.schema_version != CURRENT_SCHEMA_VERSION {
            error(
                "schema_version".into(),
                format!(
                    "is {}, expected {CURRENT_SCHEMA_VERSION}",
                    self.schema_version
                ),
            );
        }
        if self.id.trim().is_empty() {
            error("id".into(), "song id is empty".into());
        }
        let time_signature = match self.meta.time_signature.parse::<TimeSignature>() {
            Ok(ts) => Some(ts),
            Err(e) => {
                error("meta.time_signature".into(), e.to_string());
                None
            }
        };
        for (i, key) in self.form.iter().enumerate() {
            if !self.sections.contains_key(key) {
                error(format!("form[{i}]"), format!("no section with key {key:?}"));
            }
        }

        let mut seen = BTreeSet::new();
        let mut warnings = Vec::new();
        for (bar_path, bar) in self.bars_with_paths() {
            for (i, chord) in bar.chords.iter().enumerate() {
                let path = format!("{bar_path}.chords[{i}]");
                if chord.id.as_str().is_empty() {
                    error(path.clone(), "chord id is empty".into());
                } else if !seen.insert(&chord.id) {
                    error(
                        path.clone(),
                        format!("duplicate chord id {:?}", chord.id.as_str()),
                    );
                } else if !chord.id.is_well_formed() {
                    warnings.push((
                        path.clone(),
                        format!(
                            "chord id {:?} is not 8 characters of a-z0-9",
                            chord.id.as_str()
                        ),
                    ));
                }
                if chord.beats == 0 {
                    error(path, "chord has 0 beats".into());
                }
            }
            if let Some(ts) = time_signature {
                let total: u32 = bar.chords.iter().map(|c| c.beats).sum();
                if !bar.chords.is_empty() && total != ts.beats {
                    warnings.push((
                        bar_path,
                        format!(
                            "bar has {total} beats but the time signature {ts} has {}",
                            ts.beats
                        ),
                    ));
                }
            }
        }
        for (id, pin) in &self.voicing_overrides {
            for (path, message) in pin.problems() {
                error(format!("voicing_overrides.{id}.{path}"), message);
            }
            if !seen.contains(id) {
                warnings.push((
                    format!("voicing_overrides.{id}"),
                    "voicing override for a chord that no longer exists".into(),
                ));
            }
        }

        issues.extend(warnings.into_iter().map(|(path, message)| Issue {
            severity: Severity::Warning,
            path,
            message,
        }));
        issues
    }

    /// True if [`validate`](Self::validate) finds any [`Severity::Error`].
    pub fn has_errors(&self) -> bool {
        self.validate()
            .iter()
            .any(|i| i.severity == Severity::Error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bar, ChordEvent, ChordId, Ending, Section};

    fn bar(chords: &[(&str, &str, u32)]) -> Bar {
        Bar {
            chords: chords
                .iter()
                .map(|&(id, symbol, beats)| ChordEvent::new(ChordId::new(id), symbol, beats))
                .collect(),
            ..Bar::default()
        }
    }

    fn song(bars: Vec<Bar>) -> Song {
        let mut song = Song::new("0d6e1f0c-3b7a-4f3e-9c55-2b1a8d7e6f40");
        song.form = vec!["A".into()];
        song.sections.insert(
            "A".into(),
            Section {
                label: "A".into(),
                bars,
                ..Section::default()
            },
        );
        song
    }

    fn found(song: &Song) -> Vec<(Severity, String)> {
        song.validate()
            .into_iter()
            .map(|i| (i.severity, i.path))
            .collect()
    }

    #[test]
    fn valid_song_has_no_issues() {
        let s = song(vec![
            bar(&[("aaaaaaaa", "Cm7", 4)]),
            bar(&[("bbbbbbbb", "F7", 2), ("cccccccc", "Bb7", 2)]),
        ]);
        assert_eq!(s.validate(), []);
        assert!(!s.has_errors());
    }

    #[test]
    fn errors() {
        let mut s = song(vec![
            bar(&[("aaaaaaaa", "Cm7", 4)]),
            bar(&[("aaaaaaaa", "F7", 4)]),
            bar(&[("", "F7", 4)]),
            bar(&[("dddddddd", "F7", 0), ("eeeeeeee", "F7", 4)]),
        ]);
        s.form.push("Z".into());
        s.meta.time_signature = "4".into();
        s.id = " ".into();
        s.schema_version = 9;
        assert_eq!(
            found(&s),
            [
                (Severity::Error, "schema_version".into()),
                (Severity::Error, "id".into()),
                (Severity::Error, "meta.time_signature".into()),
                (Severity::Error, "form[1]".into()),
                (Severity::Error, "sections.A.bars[1].chords[0]".into()),
                (Severity::Error, "sections.A.bars[2].chords[0]".into()),
                (Severity::Error, "sections.A.bars[3].chords[0]".into()),
            ]
        );
        assert!(s.has_errors());
    }

    #[test]
    fn warnings() {
        let mut s = song(vec![
            bar(&[("aaaaaaaa", "Cm7", 3)]),
            bar(&[]),
            bar(&[("NotWellFormed", "F7", 4)]),
        ]);
        s.sections.get_mut("A").unwrap().endings.push(Ending {
            bars: vec![bar(&[("ffffffff", "G7", 2)])],
            ..Ending::default()
        });
        s.voicing_overrides
            .insert(ChordId::new("gone0000"), crate::VoicingPin::default());
        assert_eq!(
            found(&s),
            [
                (Severity::Warning, "sections.A.bars[0]".into()),
                (Severity::Warning, "sections.A.bars[2].chords[0]".into()),
                (Severity::Warning, "sections.A.endings[0].bars[0]".into()),
                (Severity::Warning, "voicing_overrides.gone0000".into()),
            ]
        );
        assert!(!s.has_errors());
    }

    #[test]
    fn malformed_pins_are_errors() {
        let mut s = song(vec![bar(&[("aaaaaaaa", "Cm7", 4)])]);
        s.voicing_overrides.insert(
            ChordId::new("aaaaaaaa"),
            crate::VoicingPin {
                piano: Some(crate::PianoPin {
                    notes: vec![],
                    ..crate::PianoPin::default()
                }),
                ..crate::VoicingPin::default()
            },
        );
        assert_eq!(
            found(&s),
            [(
                Severity::Error,
                "voicing_overrides.aaaaaaaa.piano.notes".into()
            )]
        );
    }

    #[test]
    fn duplicate_ids_across_sections_and_endings() {
        let mut s = song(vec![bar(&[("aaaaaaaa", "Cm7", 4)])]);
        s.sections.get_mut("A").unwrap().endings.push(Ending {
            bars: vec![bar(&[("aaaaaaaa", "G7", 4)])],
            ..Ending::default()
        });
        assert_eq!(
            found(&s),
            [(
                Severity::Error,
                "sections.A.endings[0].bars[0].chords[0]".into()
            )]
        );
    }
}

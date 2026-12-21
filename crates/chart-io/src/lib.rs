//! Import/export: iReal Pro and ChordPro (MusicXML to come).
//!
//! Each format is an [`Importer`], an [`Exporter`] or both. An import never fails as a
//! whole because of a chord or bar it can't read: those become [`Note`]s in the song's
//! report, next to the bar they are in. Only input that isn't the format at all, or a
//! song with no chart, fails.
//!
//! Pure and wasm-clean: ids come from the caller ([`Ids`]), since this crate does no
//! randomness.

pub mod chordpro;
pub mod ireal;

mod sections;

use guidetone_chart_model::{ChordId, Song};
use serde::Serialize;
use thiserror::Error;

pub use chordpro::ChordPro;
pub use ireal::IReal;

/// Version of this crate, from `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where imported songs and chords get their ids.
pub trait Ids {
    /// A new song id (a UUID v4 in the app).
    fn song_id(&mut self) -> String;
    /// A new chord id, unique within the song ([`ChordId::from_random_bytes`] in the app).
    fn chord_id(&mut self) -> ChordId;
}

/// A format songs can be read from.
pub trait Importer {
    /// The format's name, for menus and messages: `iReal Pro`.
    fn name(&self) -> &'static str;
    /// True if `input` looks like this format (cheap; doesn't parse it all).
    fn detects(&self, input: &str) -> bool;
    /// Reads every song in `input`.
    fn import(&self, input: &str, ids: &mut dyn Ids) -> Result<Import, ImportError>;
}

/// A format a song can be written to.
pub trait Exporter {
    /// The format's name, for menus and messages: `iReal Pro`.
    fn name(&self) -> &'static str;
    /// The song in this format, with notes on what couldn't be written.
    fn export(&self, song: &Song) -> Export;
}

/// An exported song: its text, and anything the format couldn't carry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Export {
    pub text: String,
    pub notes: Vec<Note>,
}

/// What an import found.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Import {
    /// The playlist or book name, if the input had one.
    pub collection: Option<String>,
    /// Songs read, each with its report, in input order.
    pub songs: Vec<ImportedSong>,
    /// Songs that couldn't be read at all.
    pub failed: Vec<FailedSong>,
}

/// A song read, and what didn't come across.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ImportedSong {
    pub song: Song,
    /// Chords that don't parse, and anything left out. Empty when it all came across.
    pub notes: Vec<Note>,
}

/// One thing to tell the user about an imported song.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Note {
    /// The bar it is about, once the song has its sections; `None` for the whole song.
    pub bar: Option<BarPlace>,
    pub message: String,
}

/// A bar of the imported song, as the app's `BarRef` names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct BarPlace {
    pub section: String,
    /// Index into the section's endings, or `None` for its own bars.
    pub ending: Option<u32>,
    pub index: u32,
}

/// A song that couldn't be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct FailedSong {
    /// Its title, if that much could be read.
    pub title: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ImportError {
    #[error("this isn't {format} data")]
    NotThisFormat { format: &'static str },
    #[error(
        "this isn't a format Guidetone can import (it reads iReal Pro links and playlists, \
         and ChordPro)"
    )]
    Unrecognized,
}

/// Adds a note for every chord that doesn't parse, at its bar.
pub(crate) fn chord_notes(song: &Song) -> Vec<Note> {
    let mut notes = Vec::new();
    for (key, section) in &song.sections {
        let lists = std::iter::once((None, &section.bars)).chain(
            section
                .endings
                .iter()
                .enumerate()
                .map(|(i, e)| (Some(index_u32(i)), &e.bars)),
        );
        for (ending, bars) in lists {
            for (index, bar) in bars.iter().enumerate() {
                for chord in &bar.chords {
                    if let Err(e) = guidetone_theory_core::ChordSymbol::parse(&chord.symbol) {
                        notes.push(Note {
                            bar: Some(BarPlace {
                                section: key.clone(),
                                ending,
                                index: index_u32(index),
                            }),
                            message: format!("Can’t read “{}”: {e}", chord.symbol),
                        });
                    }
                }
            }
        }
    }
    notes
}

/// An index as it crosses to TypeScript (no `usize` there). Songs are nowhere near 2³².
fn index_u32(i: usize) -> u32 {
    u32::try_from(i).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod test_support;

#[cfg(test)]
pub(crate) mod test_ids {
    use super::*;

    /// Deterministic ids: songs `song-0`, …; chords `c0000000`, ….
    #[derive(Default)]
    pub struct Counter {
        songs: usize,
        chords: usize,
    }

    impl Ids for Counter {
        fn song_id(&mut self) -> String {
            self.songs += 1;
            format!("song-{}", self.songs - 1)
        }
        fn chord_id(&mut self) -> ChordId {
            self.chords += 1;
            ChordId::new(format!("c{:07}", self.chords - 1))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_set() {
        assert!(!VERSION.is_empty());
    }
}

//! ChordPro (`.cho`, `.chordpro`, `.chopro`, `.crd`): lyrics with chords in brackets,
//! directives in braces, and (ChordPro 6) chord grids.
//!
//! Reading ([`read`]) takes the chords from grids and from lyric lines; the lyrics
//! themselves have nowhere to go in a chord chart and are left out. Writing ([`write`])
//! makes one grid per stretch of the form, which reads back the same.
//!
//! Directives read and written: `title` (`t`), `composer`, `key` (`Gm`, `Bb`), `tempo`,
//! `time`, `meta: style …`, `meta: tag …`; sections `start_of_verse` / `chorus` /
//! `bridge` / `grid` (and the short `sov`, `soc`, …, with a label as the value or
//! `label="…"`), `chorus` to play the last chorus again, and `new_song` (`ns`) between
//! songs in one file.

mod read;
mod write;

use guidetone_chart_model::Song;

use crate::{Export, Exporter, Ids, Import, ImportError, Importer};

/// The ChordPro importer and exporter.
#[derive(Debug, Clone, Copy, Default)]
pub struct ChordPro;

impl Importer for ChordPro {
    fn name(&self) -> &'static str {
        "ChordPro"
    }

    fn detects(&self, input: &str) -> bool {
        read::detects(input)
    }

    fn import(&self, input: &str, ids: &mut dyn Ids) -> Result<Import, ImportError> {
        if !self.detects(input) {
            return Err(ImportError::NotThisFormat {
                format: Importer::name(self),
            });
        }
        Ok(read::import(input, ids))
    }
}

impl Exporter for ChordPro {
    fn name(&self) -> &'static str {
        "ChordPro"
    }

    fn export(&self, song: &Song) -> Export {
        write::export(song)
    }
}

#[cfg(test)]
mod tests;

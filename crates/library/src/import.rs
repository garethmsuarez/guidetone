//! Reading songs from other apps' formats, with real ids.

use std::collections::HashSet;

use guidetone_chart_io::{ChordPro, IReal, Ids, Import, ImportError, Importer};
use guidetone_chart_model::ChordId;

/// Fresh ids: UUID v4 songs, random chord ids never repeated within one import.
#[derive(Debug, Default)]
pub struct RandomIds {
    issued: HashSet<ChordId>,
}

impl Ids for RandomIds {
    fn song_id(&mut self) -> String {
        uuid::Uuid::new_v4().to_string()
    }

    fn chord_id(&mut self) -> ChordId {
        loop {
            let bytes = uuid::Uuid::new_v4().into_bytes();
            let mut first = [0; ChordId::LEN];
            first.copy_from_slice(&bytes[..ChordId::LEN]);
            let id = ChordId::from_random_bytes(first);
            if self.issued.insert(id.clone()) {
                return id;
            }
        }
    }
}

/// Every format we can import from, tried in order (an iReal link inside other text
/// wins).
fn importers() -> [&'static dyn Importer; 2] {
    [&IReal, &ChordPro]
}

/// Reads `input` (a pasted link or a file's text) with the first importer that
/// recognises it.
pub fn read_import(input: &str) -> Result<Import, ImportError> {
    let importer = importers()
        .into_iter()
        .find(|i| i.detects(input))
        .ok_or(ImportError::Unrecognized)?;
    importer.import(input, &mut RandomIds::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_ireal_with_well_formed_unique_ids() {
        let html = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/ireal/fixtures.html"
        ))
        .unwrap();
        let import = read_import(&html).unwrap();
        assert_eq!(import.songs.len(), 5);
        let mut seen = HashSet::new();
        for imported in &import.songs {
            assert!(uuid::Uuid::parse_str(&imported.song.id).is_ok());
            for chord in imported.song.chord_events() {
                assert!(chord.id.is_well_formed());
                assert!(seen.insert(chord.id.clone()), "{} repeated", chord.id);
            }
            assert_eq!(imported.song.validate(), []);
        }
    }

    #[test]
    fn reads_chordpro() {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/chordpro/quick-changes.cho"
        ))
        .unwrap();
        let import = read_import(&text).unwrap();
        assert_eq!(import.songs[0].song.meta.title, "Quick Changes");
    }

    #[test]
    fn unrecognized_input() {
        assert_eq!(
            read_import("title: Autumn Leaves"),
            Err(ImportError::Unrecognized)
        );
    }
}

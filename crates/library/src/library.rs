//! A song folder plus its index: the entry point the app uses.

use std::path::{Path, PathBuf};

use guidetone_chart_model::{Issue, Song};
use thiserror::Error;

use crate::index::{Index, IndexError, RefreshReport, SongSummary};
use crate::songs::{SongFileError, load_song, save_song};

#[derive(Debug, Error)]
pub enum LibraryError {
    #[error(transparent)]
    File(#[from] SongFileError),
    #[error(transparent)]
    Index(#[from] IndexError),
}

/// The user's song folder (`root`) and the index that caches it.
pub struct Library {
    root: PathBuf,
    index: Index,
}

impl Library {
    /// Opens the library at `root` with its index database at `index_path` (normally in
    /// the app data dir, not inside `root`). Call [`refresh`](Self::refresh) to sync.
    pub fn open(root: impl Into<PathBuf>, index_path: &Path) -> Result<Self, LibraryError> {
        Ok(Self {
            root: root.into(),
            index: Index::open(index_path)?,
        })
    }

    /// Like [`open`](Self::open) with an in-memory index.
    pub fn open_in_memory(root: impl Into<PathBuf>) -> Result<Self, LibraryError> {
        Ok(Self {
            root: root.into(),
            index: Index::open_in_memory()?,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Rescans the folder and updates the index; see [`Index::refresh`].
    pub fn refresh(&mut self) -> Result<RefreshReport, LibraryError> {
        Ok(self.index.refresh(&self.root)?)
    }

    pub fn songs(&self) -> Result<Vec<SongSummary>, LibraryError> {
        Ok(self.index.songs()?)
    }

    pub fn search(&self, query: &str) -> Result<Vec<SongSummary>, LibraryError> {
        Ok(self.index.search(query)?)
    }

    pub fn load(&self, path: &Path) -> Result<Song, LibraryError> {
        Ok(load_song(path)?)
    }

    /// Validates and atomically writes `song`, then updates the index if `path` is inside
    /// the library folder. Returns validation warnings. The file is the source of truth:
    /// if the index update fails after a successful write, the error is returned but the
    /// song is saved, and the next refresh repairs the index.
    pub fn save(&mut self, path: &Path, song: &Song) -> Result<Vec<Issue>, LibraryError> {
        let warnings = save_song(path, song)?;
        if path.starts_with(&self.root) {
            self.index.update_from_song(path, song)?;
        }
        Ok(warnings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AUTUMN: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/autumn-leaves.jchart"
    ));

    #[test]
    fn save_updates_the_index_immediately() {
        let dir = tempfile::tempdir().unwrap();
        let mut library = Library::open_in_memory(dir.path()).unwrap();
        let path = dir.path().join("autumn.jchart");
        let mut song = Song::from_json(AUTUMN).unwrap();
        song.meta.title = "Les Feuilles mortes".into();

        assert_eq!(library.save(&path, &song).unwrap(), []);
        assert_eq!(library.search("feuilles").unwrap()[0].path, path);
        assert_eq!(library.load(&path).unwrap(), song);

        // The index entry matches the file, so a refresh sees nothing to do.
        let report = library.refresh().unwrap();
        assert_eq!((report.added, report.updated, report.unchanged), (0, 0, 1));
    }

    #[test]
    fn save_outside_the_library_is_not_indexed() {
        let lib_dir = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let mut library = Library::open_in_memory(lib_dir.path()).unwrap();
        let path = elsewhere.path().join("export.jchart");
        library
            .save(&path, &Song::from_json(AUTUMN).unwrap())
            .unwrap();
        assert!(path.exists());
        assert!(library.songs().unwrap().is_empty());
    }

    #[test]
    fn index_file_lives_where_asked() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("data").join("index.sqlite");
        std::fs::create_dir(db.parent().unwrap()).unwrap();
        let mut library = Library::open(dir.path().join("songs"), &db).unwrap();
        std::fs::create_dir(library.root()).unwrap();
        library.refresh().unwrap();
        assert!(db.exists());
    }
}

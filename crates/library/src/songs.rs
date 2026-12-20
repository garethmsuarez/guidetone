//! Reading and writing `.jchart` song and `.jset` setlist files.

use std::fs;
use std::path::{Path, PathBuf};

use guidetone_chart_model::{Issue, LoadError, Setlist, Severity, Song};
use thiserror::Error;

use crate::atomic::write_atomic;

/// A song or setlist file that couldn't be read or written.
#[derive(Debug, Error)]
pub enum FileError {
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{}: {source}", path.display())]
    Load {
        path: PathBuf,
        #[source]
        source: LoadError,
    },
    /// Validation found errors; nothing was written.
    #[error("{}: not saved: {}", path.display(), summary(issues))]
    Invalid { path: PathBuf, issues: Vec<Issue> },
}

fn summary(issues: &[Issue]) -> String {
    issues
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| format!("{}: {}", i.path, i.message))
        .collect::<Vec<_>>()
        .join("; ")
}

/// Reads a `.jchart` file, migrating old schema versions in memory (the file on disk is
/// only upgraded when the song is next saved).
pub fn load_song(path: &Path) -> Result<Song, FileError> {
    let text = fs::read_to_string(path).map_err(|source| FileError::Io {
        path: path.to_owned(),
        source,
    })?;
    Song::from_json(&text).map_err(|source| FileError::Load {
        path: path.to_owned(),
        source,
    })
}

/// Validates `song` and writes it to `path` atomically. Refuses (writing nothing) if
/// validation finds errors; returns the warnings otherwise.
pub fn save_song(path: &Path, song: &Song) -> Result<Vec<Issue>, FileError> {
    let issues = song.validate();
    if issues.iter().any(|i| i.severity == Severity::Error) {
        return Err(FileError::Invalid {
            path: path.to_owned(),
            issues,
        });
    }
    write_atomic(path, song.to_json().as_bytes()).map_err(|source| FileError::Io {
        path: path.to_owned(),
        source,
    })?;
    Ok(issues)
}

/// Reads a `.jset` file.
pub fn load_setlist(path: &Path) -> Result<Setlist, FileError> {
    let text = fs::read_to_string(path).map_err(|source| FileError::Io {
        path: path.to_owned(),
        source,
    })?;
    Setlist::from_json(&text).map_err(|source| FileError::Load {
        path: path.to_owned(),
        source,
    })
}

/// Writes `setlist` to `path` atomically.
pub fn save_setlist(path: &Path, setlist: &Setlist) -> Result<(), FileError> {
    write_atomic(path, setlist.to_json().as_bytes()).map_err(|source| FileError::Io {
        path: path.to_owned(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) const AUTUMN: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/autumn-leaves.jchart"
    ));

    #[test]
    fn save_then_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jchart");
        let song = Song::from_json(AUTUMN).unwrap();
        assert_eq!(save_song(&path, &song).unwrap(), []);
        assert_eq!(fs::read_to_string(&path).unwrap(), AUTUMN);
        assert_eq!(load_song(&path).unwrap(), song);
    }

    #[test]
    fn invalid_song_is_not_written() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jchart");
        fs::write(&path, "previous").unwrap();
        let mut song = Song::from_json(AUTUMN).unwrap();
        song.form.push("Z".into());
        let err = save_song(&path, &song).unwrap_err();
        assert!(matches!(err, FileError::Invalid { .. }));
        assert!(
            err.to_string()
                .contains("form[4]: no section with key \"Z\""),
            "{err}"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "previous");
    }

    #[test]
    fn warnings_are_returned_and_file_written() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jchart");
        let mut song = Song::from_json(AUTUMN).unwrap();
        song.sections.get_mut("A").unwrap().bars[0].chords[0].beats = 3;
        let warnings = save_song(&path, &song).unwrap();
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].severity, Severity::Warning);
        assert!(path.exists());
    }

    #[test]
    fn load_errors_name_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.jchart");
        fs::write(&path, "{ nope").unwrap();
        let err = load_song(&path).unwrap_err();
        assert!(matches!(err, FileError::Load { .. }));
        assert!(err.to_string().contains("bad.jchart"), "{err}");
        let missing = load_song(&dir.path().join("missing.jchart")).unwrap_err();
        assert!(matches!(missing, FileError::Io { .. }));
    }
}

//! A song folder plus its index: the entry point the app uses.
//!
//! Every method that takes a path accepts only files inside the library folder with the
//! right extension (see [`Library::check_path`]), so a caller can't be steered into
//! reading, writing or trashing arbitrary files. [`load_song`] and [`save_song`] remain
//! for deliberate access elsewhere (export, import).

use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Component, Path, PathBuf};

use guidetone_chart_model::{Issue, Section, Setlist, Song};
use serde::Serialize;
use thiserror::Error;

use crate::index::{Facets, Index, IndexError, RefreshReport, SongFilters, SongSummary};
use crate::scan::{SETLIST_EXTENSION, SONG_EXTENSION, has_extension, scan};
use crate::songs::{FileError, load_setlist, load_song, save_setlist, save_song};

#[derive(Debug, Error)]
pub enum LibraryError {
    #[error(transparent)]
    File(#[from] FileError),
    #[error(transparent)]
    Index(#[from] IndexError),
    #[error(
        "{} is not a .{extension} file inside the library folder {}",
        path.display(),
        root.display()
    )]
    OutsideLibrary {
        path: PathBuf,
        root: PathBuf,
        extension: &'static str,
    },
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

/// One `.jset` file found in the library folder.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SetlistFile {
    pub path: PathBuf,
    /// `None` if the file couldn't be loaded; see `error`.
    pub setlist: Option<Setlist>,
    pub error: Option<String>,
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

    /// See [`Index::list`].
    pub fn list(
        &self,
        query: &str,
        filters: &SongFilters,
    ) -> Result<Vec<SongSummary>, LibraryError> {
        Ok(self.index.list(query, filters)?)
    }

    /// See [`Index::facets`].
    pub fn facets(&self) -> Result<Facets, LibraryError> {
        Ok(self.index.facets()?)
    }

    /// Checks that `path` names a `.{extension}` file inside the library folder:
    /// absolute, with no `..` parts, under `root`, not `root` itself. The file
    /// need not exist.
    pub fn check_path(&self, path: &Path, extension: &'static str) -> Result<(), LibraryError> {
        let ok = path.is_absolute()
            && path.starts_with(&self.root)
            && path != self.root
            && !path
                .components()
                .any(|c| matches!(c, Component::CurDir | Component::ParentDir))
            && has_extension(path, extension);
        if ok {
            Ok(())
        } else {
            Err(LibraryError::OutsideLibrary {
                path: path.to_owned(),
                root: self.root.clone(),
                extension,
            })
        }
    }

    pub fn load(&self, path: &Path) -> Result<Song, LibraryError> {
        self.check_path(path, SONG_EXTENSION)?;
        Ok(load_song(path)?)
    }

    /// Validates and atomically writes `song`, then updates the index. Returns
    /// validation warnings. The file is the source of truth: if the index update fails
    /// after a successful write, the error is returned but the song is saved, and the
    /// next refresh repairs the index.
    pub fn save(&mut self, path: &Path, song: &Song) -> Result<Vec<Issue>, LibraryError> {
        self.check_path(path, SONG_EXTENSION)?;
        let warnings = save_song(path, song)?;
        self.index.update_from_song(path, song)?;
        Ok(warnings)
    }

    /// Creates a new song file in the library folder, named after `title`
    /// (`my-tune.jchart`, or `my-tune-2.jchart` if taken), and indexes it. The song has a
    /// fresh UUID, the title, and one empty section `A` played once.
    pub fn new_song(&mut self, title: &str) -> Result<(PathBuf, Song), LibraryError> {
        let title = title.trim();
        let mut song = Song::new(uuid::Uuid::new_v4().to_string());
        song.meta.title = if title.is_empty() { "Untitled" } else { title }.to_owned();
        song.form = vec!["A".to_owned()];
        song.sections.insert(
            "A".to_owned(),
            Section {
                label: "A".to_owned(),
                ..Section::default()
            },
        );
        let path = self.add_song(&song, None)?;
        Ok((path, song))
    }

    /// Saves `song` as a new file named after its title, in the library folder or in
    /// its subfolder `folder` (named like a file: `Jazz Standards` → `jazz-standards/`,
    /// created if need be), and indexes it. Used for new and imported songs.
    pub fn add_song(&mut self, song: &Song, folder: Option<&str>) -> Result<PathBuf, LibraryError> {
        let dir = match folder.map(str::trim).filter(|f| !f.is_empty()) {
            Some(folder) => {
                let dir = self.root.join(file_stem_for(folder));
                fs::create_dir_all(&dir).map_err(|source| LibraryError::Io {
                    path: dir.clone(),
                    source,
                })?;
                dir
            }
            None => self.root.clone(),
        };
        let path = reserve_file(&dir, &song.meta.title, SONG_EXTENSION)?;
        if let Err(e) = self.save(&path, song) {
            discard_reserved(&path);
            return Err(e);
        }
        Ok(path)
    }

    /// Moves the song file to the system trash and drops it from the index.
    pub fn delete(&mut self, path: &Path) -> Result<(), LibraryError> {
        self.delete_with(path, trash_file)
    }

    /// Like [`delete`](Self::delete) with a caller-supplied way of removing the file
    /// (tests use this to avoid filling the real trash).
    pub fn delete_with(
        &mut self,
        path: &Path,
        remove: impl FnOnce(&Path) -> io::Result<()>,
    ) -> Result<(), LibraryError> {
        self.check_path(path, SONG_EXTENSION)?;
        if !path.is_file() {
            return Err(LibraryError::Io {
                path: path.to_owned(),
                source: io::Error::new(io::ErrorKind::NotFound, "no such song file"),
            });
        }
        remove(path).map_err(|source| LibraryError::Io {
            path: path.to_owned(),
            source,
        })?;
        self.index.remove(path)?;
        Ok(())
    }

    /// Every `.jset` file in the library folder, sorted by path. Files that can't be
    /// read are listed with their error.
    pub fn setlists(&self) -> Result<Vec<SetlistFile>, LibraryError> {
        let found = scan(&self.root).map_err(|source| LibraryError::Io {
            path: self.root.clone(),
            source,
        })?;
        Ok(found
            .setlists
            .into_iter()
            .map(|path| match load_setlist(&path) {
                Ok(setlist) => SetlistFile {
                    path,
                    setlist: Some(setlist),
                    error: None,
                },
                Err(e) => SetlistFile {
                    path,
                    setlist: None,
                    error: Some(e.to_string()),
                },
            })
            .collect())
    }

    /// Writes `setlist` atomically and returns its path. With `path` `None`, creates a
    /// new file named after the setlist; an empty `id` is then replaced by a fresh UUID.
    pub fn save_setlist(
        &mut self,
        path: Option<&Path>,
        setlist: &Setlist,
    ) -> Result<(PathBuf, Setlist), LibraryError> {
        let mut setlist = setlist.clone();
        let path = match path {
            Some(path) => {
                self.check_path(path, SETLIST_EXTENSION)?;
                path.to_owned()
            }
            None => {
                if setlist.id.is_empty() {
                    setlist.id = uuid::Uuid::new_v4().to_string();
                }
                let name = if setlist.name.trim().is_empty() {
                    "Untitled setlist"
                } else {
                    setlist.name.trim()
                };
                let path = reserve_file(&self.root, name, SETLIST_EXTENSION)?;
                if let Err(e) = save_setlist(&path, &setlist) {
                    discard_reserved(&path);
                    return Err(e.into());
                }
                return Ok((path, setlist));
            }
        };
        save_setlist(&path, &setlist)?;
        Ok((path, setlist))
    }
}

/// Creates an empty file `dir/<stem>.<extension>` with a stem from `title` that isn't
/// taken yet (`<stem>-2`, …), so two concurrent creates can't pick the same name.
fn reserve_file(dir: &Path, title: &str, extension: &str) -> Result<PathBuf, LibraryError> {
    let stem = file_stem_for(title);
    for n in 1.. {
        let name = if n == 1 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem}-{n}.{extension}")
        };
        let path = dir.join(name);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return Ok(path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(source) => return Err(LibraryError::Io { path, source }),
        }
    }
    unreachable!("the loop only ends by returning")
}

/// The system trash. `trash` is marked unmaintained upstream; this is the only call site,
/// so swapping it out stays a one-function change.
fn trash_file(path: &Path) -> io::Result<()> {
    trash::delete(path).map_err(io::Error::other)
}

/// A file-name stem for `title`: lowercase ASCII letters and digits with single dashes
/// between words (`"Blue in Green (alt)"` → `blue-in-green-alt`). Other characters are
/// dropped; an empty result becomes `untitled`.
fn file_stem_for(title: &str) -> String {
    let mut stem = String::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            stem.push(c.to_ascii_lowercase());
        } else if (c.is_whitespace() || matches!(c, '-' | '_' | '/' | '.'))
            && !stem.is_empty()
            && !stem.ends_with('-')
        {
            stem.push('-');
        }
    }
    let stem = stem.trim_end_matches('-');
    let stem: String = stem.chars().take(60).collect();
    if stem.is_empty() {
        "untitled".to_owned()
    } else {
        stem
    }
}

/// Removes an empty file left by [`reserve_file`] when the write after it
/// failed. Errors are ignored: the next save or a refresh reports the file anyway.
fn discard_reserved(path: &Path) {
    if fs::metadata(path).is_ok_and(|m| m.len() == 0) {
        let _ = fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_stems() {
        for (title, stem) in [
            ("Blue in Green (alt)", "blue-in-green-alt"),
            ("  Two  Roads ", "two-roads"),
            ("Tuesday/Blues", "tuesday-blues"),
            ("Ça Va", "a-va"),
            ("♭♯", "untitled"),
            ("", "untitled"),
        ] {
            assert_eq!(file_stem_for(title), stem, "{title:?}");
        }
    }

    #[test]
    fn path_checks() {
        let library = Library::open_in_memory("/songs").unwrap();
        for ok in ["/songs/a.jchart", "/songs/sub/B.JCHART"] {
            assert!(
                library.check_path(Path::new(ok), SONG_EXTENSION).is_ok(),
                "{ok}"
            );
        }
        for bad in [
            "/songs",
            "/songs/a.json",
            "/songs/a.jset",
            "/elsewhere/a.jchart",
            "/songs/../etc/a.jchart",
            "/songs/sub/../../etc/a.jchart",
            "songs/a.jchart",
            "/songsx/a.jchart",
        ] {
            assert!(
                library.check_path(Path::new(bad), SONG_EXTENSION).is_err(),
                "{bad}"
            );
        }
        assert!(
            library
                .check_path(Path::new("/songs/gig.jset"), SETLIST_EXTENSION)
                .is_ok()
        );
    }
}

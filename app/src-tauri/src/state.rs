//! The open library, shared by every command and the folder watcher.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use guidetone_library::{AppConfig, DEFAULT_DEBOUNCE, Library, LibraryError, Watcher, watch};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, Runtime};
use tauri_specta::Event;

use crate::error::CommandError;

/// The library folder that is open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct LibraryInfo {
    pub root: PathBuf,
}

/// Sent after files in the library folder changed outside the app and the index caught
/// up. The UI should re-run its song and setlist queries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type, Event)]
pub struct LibraryChanged {
    pub root: PathBuf,
}

struct Open {
    library: Library,
    /// `None` if the folder couldn't be watched; the library still works, it just
    /// won't notice outside edits until it's reopened.
    _watcher: Option<Watcher>,
}

pub struct AppState {
    open: Mutex<Option<Open>>,
    /// `settings.json` in the app config dir.
    config_path: PathBuf,
    /// The SQLite index in the app data dir. One file serves whichever folder is open:
    /// switching folders refreshes it, which drops the old folder's entries.
    index_path: PathBuf,
}

impl AppState {
    pub fn new(config_path: PathBuf, index_path: PathBuf) -> Self {
        Self {
            open: Mutex::new(None),
            config_path,
            index_path,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Option<Open>> {
        // A panic mid-command can't leave the library half-updated in a way that
        // matters: the files are the truth and a refresh repairs the index.
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `f` on the open library.
    pub fn with_library<T>(
        &self,
        f: impl FnOnce(&mut Library) -> Result<T, LibraryError>,
    ) -> Result<T, CommandError> {
        let mut open = self.lock();
        let open = open.as_mut().ok_or(CommandError::NoLibrary)?;
        Ok(f(&mut open.library)?)
    }

    pub fn current(&self) -> Option<LibraryInfo> {
        self.lock().as_ref().map(|o| LibraryInfo {
            root: o.library.root().to_owned(),
        })
    }

    /// The library folder remembered from last time, if any.
    pub fn remembered_folder(&self) -> Option<PathBuf> {
        match AppConfig::load(&self.config_path) {
            Ok(config) => config.library_folder,
            Err(e) => {
                eprintln!("guidetone: {e}; starting without a library folder");
                None
            }
        }
    }

    /// Opens `root` as the library: indexes it, starts watching it, makes it current
    /// (closing any previous one) and, if `remember`, saves it in the settings.
    pub fn open_folder<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        root: &Path,
        remember: bool,
    ) -> Result<LibraryInfo, CommandError> {
        if !root.is_dir() {
            return Err(CommandError::failed(format!(
                "{} is not a folder",
                root.display()
            )));
        }
        if let Some(dir) = self.index_path.parent() {
            std::fs::create_dir_all(dir).map_err(CommandError::failed)?;
        }
        let mut library = Library::open(root, &self.index_path)?;
        library.refresh()?;
        let watcher = start_watcher(app, root);

        let previous = self.lock().replace(Open {
            library,
            _watcher: watcher,
        });
        drop(previous); // stops the old watcher, outside the lock

        if remember {
            let mut config = AppConfig::load(&self.config_path).unwrap_or_default();
            config.library_folder = Some(root.to_owned());
            if let Err(e) = config.save(&self.config_path) {
                eprintln!("guidetone: couldn't remember the library folder: {e}");
            }
        }
        Ok(LibraryInfo {
            root: root.to_owned(),
        })
    }

    /// Called by the watcher: refreshes the index if `root` is still the open folder.
    fn refresh_if_current(&self, root: &Path) -> bool {
        let mut open = self.lock();
        let Some(open) = open.as_mut().filter(|o| o.library.root() == root) else {
            return false;
        };
        if let Err(e) = open.library.refresh() {
            eprintln!("guidetone: refreshing the library index failed: {e}");
        }
        true
    }
}

fn start_watcher<R: Runtime>(app: &AppHandle<R>, root: &Path) -> Option<Watcher> {
    let app = app.clone();
    let watched = root.to_owned();
    let result = watch(root, DEFAULT_DEBOUNCE, move |change| {
        if let guidetone_library::Change::Error(e) = &change {
            eprintln!("guidetone: watching {}: {e}", watched.display());
        }
        if app.state::<AppState>().refresh_if_current(&watched) {
            let event = LibraryChanged {
                root: watched.clone(),
            };
            if let Err(e) = event.emit(&app) {
                eprintln!("guidetone: couldn't send library-changed: {e}");
            }
        }
    });
    match result {
        Ok(watcher) => Some(watcher),
        Err(e) => {
            eprintln!("guidetone: {e}; outside edits won't show until the folder is reopened");
            None
        }
    }
}

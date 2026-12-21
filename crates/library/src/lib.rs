//! Song library: file scanning, SQLite index, file watching, atomic save, setlists and
//! app settings.
//!
//! Song files (`*.jchart`) are the source of truth. The SQLite index is a disposable,
//! rebuildable cache of their metadata for listing and search. Saving validates the
//! song, writes the file atomically, then updates the index.
//!
//! [`Library`] is the entry point; the pieces ([`write_atomic`], [`scan`], [`Index`],
//! [`load_song`], [`save_song`]) are public for tests and tools. [`watch`] reports
//! outside changes to the folder; [`AppConfig`] remembers which folder is the library.

mod atomic;
mod config;
mod import;
mod index;
mod library;
mod scan;
mod songs;
mod watch;

pub use atomic::write_atomic;
pub use config::{AppConfig, CONFIG_FILE_NAME, ConfigError};
pub use import::{RandomIds, read_import};
pub use index::{Facets, Index, IndexError, RefreshReport, SongFilters, SongSummary};
pub use library::{Library, LibraryError, SetlistFile};
pub use scan::{SETLIST_EXTENSION, SONG_EXTENSION, Scan, is_setlist_file, is_song_file, scan};
pub use songs::{FileError, load_setlist, load_song, save_setlist, save_song};
pub use watch::{Change, DEFAULT_DEBOUNCE, WatchError, Watcher, watch};

/// Version of this crate, from `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_set() {
        assert!(!VERSION.is_empty());
    }
}

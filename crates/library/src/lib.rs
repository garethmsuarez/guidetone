//! Song library: file scanning, SQLite index, file watching, atomic save.
//!
//! Song files (`*.jchart`) are the source of truth. The SQLite index is a disposable,
//! rebuildable cache of their metadata for listing and search. Saving validates the
//! song, writes the file atomically, then updates the index.
//!
//! [`Library`] is the entry point; the pieces ([`write_atomic`], [`scan`], [`Index`],
//! [`load_song`], [`save_song`]) are public for tests and tools.

mod atomic;
mod index;
mod library;
mod scan;
mod songs;

pub use atomic::write_atomic;
pub use index::{Index, IndexError, RefreshReport, SongSummary};
pub use library::{Library, LibraryError};
pub use scan::{SONG_EXTENSION, Scan, is_song_file, scan};
pub use songs::{SongFileError, load_song, save_song};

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

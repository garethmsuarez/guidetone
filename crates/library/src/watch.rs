//! Watching the library folder for changes made outside the app.
//!
//! The watcher only says *that* something changed. The caller then runs
//! [`Library::refresh`](crate::Library::refresh), which re-reads only files whose
//! modification time or size changed. That also covers renames, moves and missed events,
//! and makes the app's own saves (already indexed) no-ops.

use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use notify_debouncer_mini::notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{DebounceEventResult, DebouncedEventBatch, Debouncer, new_debouncer};
use thiserror::Error;

use crate::scan::{SETLIST_EXTENSION, SONG_EXTENSION, has_extension};

/// How long the folder must be quiet before a change is reported. Editors and sync
/// tools often write a file in several steps.
pub const DEFAULT_DEBOUNCE: Duration = Duration::from_millis(300);

#[derive(Debug, Error)]
#[error("can't watch {}: {source}", path.display())]
pub struct WatchError {
    pub path: PathBuf,
    #[source]
    pub source: notify_debouncer_mini::notify::Error,
}

/// What the watcher reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// These song, setlist or folder paths changed (created, modified or removed).
    Paths(Vec<PathBuf>),
    /// Events were missed; assume anything may have changed.
    Rescan,
    /// The watcher hit an error; it keeps running.
    Error(String),
}

/// Watches a folder until dropped.
pub struct Watcher {
    _debouncer: Debouncer<RecommendedWatcher>,
}

/// Starts watching `root` recursively. `on_change` runs on the watcher's own thread
/// once the folder has been quiet for `debounce`. Changes to hidden entries (such as
/// in-progress atomic-save temp files) and to other file types are ignored.
pub fn watch(
    root: &Path,
    debounce: Duration,
    mut on_change: impl FnMut(Change) + Send + 'static,
) -> Result<Watcher, WatchError> {
    let root_for_filter = root.to_owned();
    let mut debouncer = new_debouncer(debounce, move |result: DebounceEventResult| {
        let change = match result {
            Ok(DebouncedEventBatch::Events(events)) => {
                let mut paths: Vec<PathBuf> = events
                    .into_iter()
                    .map(|e| e.path)
                    .filter(|p| is_relevant(&root_for_filter, p))
                    .collect();
                paths.sort();
                paths.dedup();
                if paths.is_empty() {
                    return;
                }
                Change::Paths(paths)
            }
            Ok(DebouncedEventBatch::Rescan) => Change::Rescan,
            Ok(_) => return,
            Err(e) => Change::Error(e.to_string()),
        };
        on_change(change);
    })
    .map_err(|source| WatchError {
        path: root.to_owned(),
        source,
    })?;
    debouncer
        .watcher()
        .watch(root, RecursiveMode::Recursive)
        .map_err(|source| WatchError {
            path: root.to_owned(),
            source,
        })?;
    Ok(Watcher {
        _debouncer: debouncer,
    })
}

/// A song or setlist file, or something without an extension (likely a folder, which
/// may have been moved or deleted with songs in it), and nothing hidden.
fn is_relevant(root: &Path, path: &Path) -> bool {
    let relative = path.strip_prefix(root).unwrap_or(path);
    let hidden = relative.components().any(|c| match c {
        Component::Normal(name) => name.to_string_lossy().starts_with('.'),
        _ => false,
    });
    !hidden
        && (path.extension().is_none()
            || has_extension(path, SONG_EXTENSION)
            || has_extension(path, SETLIST_EXTENSION))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relevance() {
        let root = Path::new("/lib");
        for p in [
            "/lib/a.jchart",
            "/lib/sub/B.JSET",
            "/lib/sub",
            "/lib/x/y.jchart",
        ] {
            assert!(is_relevant(root, Path::new(p)), "{p}");
        }
        for p in [
            "/lib/.a.jchart.tmp-1-0",
            "/lib/.git/x.jchart",
            "/lib/notes.txt",
            "/lib/a.jchart.swp",
        ] {
            assert!(!is_relevant(root, Path::new(p)), "{p}");
        }
    }
}

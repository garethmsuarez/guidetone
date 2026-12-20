//! Finding song and setlist files under a library folder.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// File extension of song files (matched case-insensitively).
pub const SONG_EXTENSION: &str = "jchart";

/// File extension of setlist files (matched case-insensitively).
pub const SETLIST_EXTENSION: &str = "jset";

/// Result of walking a folder.
#[derive(Debug, Default)]
pub struct Scan {
    /// Song files, sorted.
    pub files: Vec<PathBuf>,
    /// Setlist files, sorted.
    pub setlists: Vec<PathBuf>,
    /// Subfolders that couldn't be read; the scan carries on without them.
    pub errors: Vec<(PathBuf, io::Error)>,
}

/// Recursively finds `*.jchart` and `*.jset` files under `root`. Skips hidden entries (names starting
/// with `.`, which includes in-progress atomic-save temp files) and doesn't follow
/// symlinked folders, so link loops can't hang the scan. Fails only if `root` itself
/// can't be read.
pub fn scan(root: &Path) -> io::Result<Scan> {
    let mut out = Scan::default();
    let mut pending = vec![root.to_owned()];
    let mut first = true;
    while let Some(dir) = pending.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if first => return Err(e),
            Err(e) => {
                out.errors.push((dir, e));
                continue;
            }
        };
        first = false;
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    out.errors.push((dir.clone(), e));
                    continue;
                }
            };
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let path = entry.path();
            match entry.file_type() {
                Ok(t) if t.is_dir() => pending.push(path),
                Ok(_) if is_song_file(&path) => out.files.push(path),
                Ok(_) if is_setlist_file(&path) => out.setlists.push(path),
                Ok(_) => {}
                Err(e) => out.errors.push((path, e)),
            }
        }
    }
    out.files.sort();
    out.setlists.sort();
    Ok(out)
}

/// True for paths ending in `.jchart` (any case). Symlinks to files count.
pub fn is_song_file(path: &Path) -> bool {
    has_extension(path, SONG_EXTENSION) && !path.is_dir()
}

/// True for paths ending in `.jset` (any case). Symlinks to files count.
pub fn is_setlist_file(path: &Path) -> bool {
    has_extension(path, SETLIST_EXTENSION) && !path.is_dir()
}

pub(crate) fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relative(root: &Path, scan: &Scan) -> Vec<String> {
        scan.files
            .iter()
            .map(|p| p.strip_prefix(root).unwrap().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn finds_nested_song_and_setlist_files_only() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for p in ["standards/blues", ".git", "drafts", "gigs"] {
            fs::create_dir_all(root.join(p)).unwrap();
        }
        for f in [
            "a.jchart",
            "B.JCHART",
            "notes.txt",
            "gigs/friday.jset",
            ".hidden.jset",
            "standards/blues/c.jchart",
            "drafts/d.jchart",
            ".hidden.jchart",
            ".a.jchart.tmp-1-0",
            ".git/e.jchart",
        ] {
            fs::write(root.join(f), "{}").unwrap();
        }
        let scan = scan(root).unwrap();
        assert_eq!(
            relative(root, &scan),
            [
                "B.JCHART",
                "a.jchart",
                "drafts/d.jchart",
                "standards/blues/c.jchart"
            ]
        );
        assert_eq!(scan.setlists, [root.join("gigs/friday.jset")]);
        assert!(scan.errors.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn does_not_follow_folder_symlinks() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("sub")).unwrap();
        fs::write(root.join("sub/a.jchart"), "{}").unwrap();
        std::os::unix::fs::symlink(root, root.join("sub/loop")).unwrap();
        std::os::unix::fs::symlink(root.join("sub/a.jchart"), root.join("link.jchart")).unwrap();
        let scan = scan(root).unwrap();
        assert_eq!(relative(root, &scan), ["link.jchart", "sub/a.jchart"]);
    }

    #[test]
    fn missing_root_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        assert!(scan(&dir.path().join("nope")).is_err());
    }
}

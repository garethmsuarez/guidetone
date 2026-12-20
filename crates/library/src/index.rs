//! The SQLite index: a disposable cache of song metadata for listing and search.
//!
//! The `.jchart` files are the source of truth. The index can be deleted at any time and
//! rebuilt with [`Index::refresh`]; [`Index::open`] does exactly that when the database
//! is from another schema version or unreadable.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use guidetone_chart_model::Song;
use rusqlite::{Connection, OptionalExtension, Transaction, params, params_from_iter};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::scan::scan;
use crate::songs::load_song;

/// Bump when the tables change; older index files are then dropped and rebuilt.
const INDEX_SCHEMA_VERSION: i32 = 1;

const SCHEMA: &str = "
    CREATE TABLE songs (
        path           TEXT PRIMARY KEY,
        mtime_ns       INTEGER NOT NULL,
        size           INTEGER NOT NULL,
        song_id        TEXT,
        title          TEXT NOT NULL DEFAULT '',
        composer       TEXT NOT NULL DEFAULT '',
        key            TEXT NOT NULL DEFAULT '',
        style          TEXT NOT NULL DEFAULT '',
        tempo          INTEGER,
        time_signature TEXT NOT NULL DEFAULT '',
        error          TEXT
    );
    CREATE TABLE tags (
        path TEXT NOT NULL REFERENCES songs(path) ON DELETE CASCADE,
        tag  TEXT NOT NULL,
        PRIMARY KEY (path, tag)
    );
    CREATE INDEX songs_title ON songs(title COLLATE NOCASE);
";

#[derive(Debug, Error)]
pub enum IndexError {
    #[error("song index: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("song index: {}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("song index: {} is not valid UTF-8 and can't be indexed", path.display())]
    NonUtf8Path { path: PathBuf },
}

/// One indexed song file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SongSummary {
    pub path: PathBuf,
    /// `None` when the file couldn't be loaded; see `error`.
    pub song_id: Option<String>,
    pub title: String,
    pub composer: String,
    pub key: String,
    pub style: String,
    pub tempo: Option<u32>,
    pub time_signature: String,
    pub tags: Vec<String>,
    /// Why the file couldn't be loaded, if it couldn't. Broken files stay listed so the
    /// user can see and fix them.
    pub error: Option<String>,
}

/// Narrows [`Index::list`] beyond the free-text query. Every field that is set must
/// match (case-insensitively for ASCII); the default matches everything.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(default)]
pub struct SongFilters {
    /// The song's key, exactly as written (`"G minor"`).
    pub key: Option<String>,
    pub style: Option<String>,
    /// The song must have every one of these tags.
    pub tags: Vec<String>,
}

/// The distinct values in the index, for filter menus: one entry per value ignoring
/// case, sorted case-insensitively; empty values are left out.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Facets {
    pub keys: Vec<String>,
    pub styles: Vec<String>,
    pub tags: Vec<String>,
}

/// What [`Index::refresh`] did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RefreshReport {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub unchanged: usize,
    /// Files indexed with a load error, and folders or files that couldn't be read.
    pub problems: Vec<(PathBuf, String)>,
}

pub struct Index {
    conn: Connection,
}

impl Index {
    /// Opens (or creates) the index at `path`. A database from another schema version, or
    /// one SQLite can't read, is deleted and recreated empty; call
    /// [`refresh`](Self::refresh) to fill it.
    pub fn open(path: &Path) -> Result<Self, IndexError> {
        match Self::try_open(path) {
            Ok(Some(index)) => Ok(index),
            Ok(None) | Err(IndexError::Sqlite(_)) => {
                for suffix in ["", "-wal", "-shm", "-journal"] {
                    let mut file = path.as_os_str().to_owned();
                    file.push(suffix);
                    match fs::remove_file(&file) {
                        Ok(()) => {}
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                        Err(source) => {
                            return Err(IndexError::Io {
                                path: file.into(),
                                source,
                            });
                        }
                    }
                }
                Self::try_open(path)?
                    .ok_or_else(|| IndexError::Sqlite(rusqlite::Error::InvalidQuery))
            }
            Err(e) => Err(e),
        }
    }

    /// An index that lives only in memory (tests, or a library without a data dir).
    pub fn open_in_memory() -> Result<Self, IndexError> {
        Self::setup(Connection::open_in_memory()?).map(|i| i.expect("fresh database"))
    }

    /// `Ok(None)` means the file is a database from another schema version.
    fn try_open(path: &Path) -> Result<Option<Self>, IndexError> {
        Self::setup(Connection::open(path)?)
    }

    fn setup(conn: Connection) -> Result<Option<Self>, IndexError> {
        conn.pragma_update(None, "foreign_keys", true)?;
        let version: i32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version == 0 {
            conn.pragma_update(None, "journal_mode", "WAL")?;
            conn.execute_batch(SCHEMA)?;
            conn.pragma_update(None, "user_version", INDEX_SCHEMA_VERSION)?;
        } else if version != INDEX_SCHEMA_VERSION {
            return Ok(None);
        }
        Ok(Some(Self { conn }))
    }

    /// Brings the index in line with the song files under `root`: new and changed files
    /// (by modification time and size) are loaded and indexed, unchanged ones are
    /// skipped, and entries whose files are gone are removed. Runs in one transaction.
    pub fn refresh(&mut self, root: &Path) -> Result<RefreshReport, IndexError> {
        let found = scan(root).map_err(|source| IndexError::Io {
            path: root.to_owned(),
            source,
        })?;
        let mut report = RefreshReport {
            problems: found
                .errors
                .into_iter()
                .map(|(p, e)| (p, e.to_string()))
                .collect(),
            ..RefreshReport::default()
        };

        let tx = self.conn.transaction()?;
        let known: BTreeMap<String, (i64, i64)> = {
            let mut stmt = tx.prepare("SELECT path, mtime_ns, size FROM songs")?;
            stmt.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?
                .collect::<Result<_, _>>()?
        };

        let mut seen = BTreeSet::new();
        for path in found.files {
            let Some(key) = path.to_str().map(str::to_owned) else {
                report
                    .problems
                    .push((path, "path is not valid UTF-8; skipped".into()));
                continue;
            };
            let stamp = match file_stamp(&path) {
                Ok(stamp) => stamp,
                Err(e) => {
                    report.problems.push((path, e.to_string()));
                    continue;
                }
            };
            seen.insert(key.clone());
            match known.get(&key) {
                Some(&old) if old == stamp => {
                    report.unchanged += 1;
                    continue;
                }
                Some(_) => report.updated += 1,
                None => report.added += 1,
            }
            let loaded = load_song(&path).map_err(|e| e.to_string());
            if let Err(message) = &loaded {
                report.problems.push((path.clone(), message.clone()));
            }
            write_entry(&tx, &key, stamp, loaded.as_ref().map_err(String::as_str))?;
        }

        for gone in known.keys().filter(|k| !seen.contains(*k)) {
            tx.execute("DELETE FROM songs WHERE path = ?1", [gone])?;
            report.removed += 1;
        }
        tx.commit()?;
        Ok(report)
    }

    /// Records `song`, just saved to `path`, without re-reading the file.
    pub fn update_from_song(&mut self, path: &Path, song: &Song) -> Result<(), IndexError> {
        let key = utf8(path)?;
        let stamp = file_stamp(path).map_err(|source| IndexError::Io {
            path: path.to_owned(),
            source,
        })?;
        let tx = self.conn.transaction()?;
        write_entry(&tx, key, stamp, Ok(song))?;
        tx.commit()?;
        Ok(())
    }

    /// Drops the entry for `path`, if any.
    pub fn remove(&mut self, path: &Path) -> Result<(), IndexError> {
        self.conn
            .execute("DELETE FROM songs WHERE path = ?1", [utf8(path)?])?;
        Ok(())
    }

    /// The entry for `path`, if indexed.
    pub fn get(&self, path: &Path) -> Result<Option<SongSummary>, IndexError> {
        let row = self
            .conn
            .query_row(
                &format!("{SELECT_SUMMARY} WHERE path = ?1"),
                [utf8(path)?],
                summary_from_row,
            )
            .optional()?;
        row.map(|s| self.with_tags(s)).transpose()
    }

    /// All songs, by title (case-insensitive), then path.
    pub fn songs(&self) -> Result<Vec<SongSummary>, IndexError> {
        self.search("")
    }

    /// Songs whose title, composer, key, style or a tag contains `query`
    /// (case-insensitive for ASCII). An empty query matches everything.
    pub fn search(&self, query: &str) -> Result<Vec<SongSummary>, IndexError> {
        self.list(query, &SongFilters::default())
    }

    /// Songs matching both the free-text `query` (as in [`search`](Self::search)) and
    /// `filters`, by title (case-insensitive), then path.
    pub fn list(&self, query: &str, filters: &SongFilters) -> Result<Vec<SongSummary>, IndexError> {
        let mut sql = format!(
            "{SELECT_SUMMARY}
             WHERE (title LIKE ?1 ESCAPE '\\' OR composer LIKE ?1 ESCAPE '\\'
                OR key LIKE ?1 ESCAPE '\\' OR style LIKE ?1 ESCAPE '\\'
                OR EXISTS (SELECT 1 FROM tags t WHERE t.path = songs.path
                           AND t.tag LIKE ?1 ESCAPE '\\'))"
        );
        let mut args = vec![format!("%{}%", escape_like(query))];
        let mut arg = |value: &str| {
            args.push(value.to_owned());
            args.len()
        };
        if let Some(key) = &filters.key {
            sql += &format!(" AND key = ?{} COLLATE NOCASE", arg(key));
        }
        if let Some(style) = &filters.style {
            sql += &format!(" AND style = ?{} COLLATE NOCASE", arg(style));
        }
        for tag in &filters.tags {
            sql += &format!(
                " AND EXISTS (SELECT 1 FROM tags t WHERE t.path = songs.path
                              AND t.tag = ?{} COLLATE NOCASE)",
                arg(tag)
            );
        }
        sql += " ORDER BY title COLLATE NOCASE, path";
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt
            .query_map(params_from_iter(&args), summary_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter().map(|s| self.with_tags(s)).collect()
    }

    /// Distinct keys, styles and tags across the indexed songs (case-insensitively).
    pub fn facets(&self) -> Result<Facets, IndexError> {
        let distinct = |sql: &str| -> Result<Vec<String>, IndexError> {
            let mut stmt = self.conn.prepare(sql)?;
            let values = stmt
                .query_map([], |r| r.get(0))?
                .collect::<Result<_, _>>()?;
            Ok(values)
        };
        // One entry per value ignoring case (the filters ignore it too); MIN picks a
        // stable spelling.
        let sql = |column: &str, table: &str| {
            format!(
                "SELECT MIN({column}) FROM {table} WHERE {column} != ''
                 GROUP BY {column} COLLATE NOCASE ORDER BY 1 COLLATE NOCASE"
            )
        };
        Ok(Facets {
            keys: distinct(&sql("key", "songs"))?,
            styles: distinct(&sql("style", "songs"))?,
            tags: distinct(&sql("tag", "tags"))?,
        })
    }

    /// Paths of the songs with this `id`, sorted. Usually one; a copied file gives two.
    pub fn paths_for_song_id(&self, song_id: &str) -> Result<Vec<PathBuf>, IndexError> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT path FROM songs WHERE song_id = ?1 ORDER BY path")?;
        let paths = stmt
            .query_map([song_id], |r| r.get::<_, String>(0))?
            .map(|p| p.map(PathBuf::from))
            .collect::<Result<_, _>>()?;
        Ok(paths)
    }

    fn with_tags(&self, mut summary: SongSummary) -> Result<SongSummary, IndexError> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT tag FROM tags WHERE path = ?1 ORDER BY rowid")?;
        summary.tags = stmt
            .query_map([summary.path.to_str()], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(summary)
    }
}

const SELECT_SUMMARY: &str = "SELECT path, song_id, title, composer, key, style, tempo,
    time_signature, error FROM songs";

fn summary_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<SongSummary> {
    Ok(SongSummary {
        path: PathBuf::from(r.get::<_, String>(0)?),
        song_id: r.get(1)?,
        title: r.get(2)?,
        composer: r.get(3)?,
        key: r.get(4)?,
        style: r.get(5)?,
        tempo: r.get(6)?,
        time_signature: r.get(7)?,
        tags: Vec::new(),
        error: r.get(8)?,
    })
}

/// Replaces the entry for `path` (tags cascade on the delete).
fn write_entry(
    tx: &Transaction<'_>,
    path: &str,
    (mtime_ns, size): (i64, i64),
    song: Result<&Song, &str>,
) -> rusqlite::Result<()> {
    tx.execute("DELETE FROM songs WHERE path = ?1", [path])?;
    match song {
        Ok(song) => {
            let m = &song.meta;
            tx.execute(
                "INSERT INTO songs (path, mtime_ns, size, song_id, title, composer, key, style,
                                    tempo, time_signature)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    path,
                    mtime_ns,
                    size,
                    song.id,
                    m.title,
                    m.composer,
                    m.key,
                    m.style,
                    m.tempo,
                    m.time_signature
                ],
            )?;
            let mut stmt =
                tx.prepare_cached("INSERT OR IGNORE INTO tags (path, tag) VALUES (?1, ?2)")?;
            for tag in &m.tags {
                stmt.execute([path, tag])?;
            }
        }
        Err(message) => {
            tx.execute(
                "INSERT INTO songs (path, mtime_ns, size, error) VALUES (?1, ?2, ?3, ?4)",
                params![path, mtime_ns, size, message],
            )?;
        }
    }
    Ok(())
}

/// Modification time (ns since the Unix epoch) and size: a cheap "has it changed" check.
fn file_stamp(path: &Path) -> std::io::Result<(i64, i64)> {
    let meta = fs::metadata(path)?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX));
    Ok((mtime, i64::try_from(meta.len()).unwrap_or(i64::MAX)))
}

fn utf8(path: &Path) -> Result<&str, IndexError> {
    path.to_str().ok_or_else(|| IndexError::NonUtf8Path {
        path: path.to_owned(),
    })
}

fn escape_like(query: &str) -> String {
    let mut out = String::with_capacity(query.len());
    for c in query.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::time::{Duration, SystemTime};

    const AUTUMN: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/autumn-leaves.jchart"
    ));

    fn song(title: &str, composer: &str, tags: &[&str]) -> String {
        let mut song = Song::from_json(AUTUMN).unwrap();
        song.meta.title = title.into();
        song.meta.composer = composer.into();
        song.meta.tags = tags.iter().map(|t| (*t).to_owned()).collect();
        song.to_json()
    }

    /// Writes a file and gives it a distinct mtime, so change detection doesn't depend
    /// on the filesystem's timestamp resolution.
    fn write(path: &Path, contents: &str, age_secs: u64) {
        fs::write(path, contents).unwrap();
        let t = SystemTime::now() - Duration::from_secs(age_secs);
        File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(t)
            .unwrap();
    }

    fn titles(songs: &[SongSummary]) -> Vec<&str> {
        songs.iter().map(|s| s.title.as_str()).collect()
    }

    #[test]
    fn refresh_adds_updates_removes_and_skips_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut index = Index::open_in_memory().unwrap();

        write(
            &root.join("a.jchart"),
            &song("Autumn Leaves", "Kosma", &["standard"]),
            100,
        );
        write(
            &root.join("b.jchart"),
            &song("Blue Bossa", "Dorham", &["latin"]),
            100,
        );
        let report = index.refresh(root).unwrap();
        assert_eq!(
            (
                report.added,
                report.updated,
                report.removed,
                report.unchanged
            ),
            (2, 0, 0, 0)
        );
        assert_eq!(
            titles(&index.songs().unwrap()),
            ["Autumn Leaves", "Blue Bossa"]
        );

        write(
            &root.join("b.jchart"),
            &song("Blue Bossa (alt)", "Dorham", &[]),
            50,
        );
        fs::remove_file(root.join("a.jchart")).unwrap();
        write(&root.join("c.jchart"), &song("Cherokee", "Noble", &[]), 100);
        let report = index.refresh(root).unwrap();
        assert_eq!(
            (
                report.added,
                report.updated,
                report.removed,
                report.unchanged
            ),
            (1, 1, 1, 0)
        );
        assert_eq!(
            titles(&index.songs().unwrap()),
            ["Blue Bossa (alt)", "Cherokee"]
        );
        assert!(
            index
                .get(&root.join("b.jchart"))
                .unwrap()
                .unwrap()
                .tags
                .is_empty()
        );

        let report = index.refresh(root).unwrap();
        assert_eq!(
            (
                report.added,
                report.updated,
                report.removed,
                report.unchanged
            ),
            (0, 0, 0, 2)
        );
        assert!(report.problems.is_empty());
    }

    #[test]
    fn broken_files_are_listed_with_their_error() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("bad.jchart"), "{ not json", 100);
        let mut index = Index::open_in_memory().unwrap();
        let report = index.refresh(dir.path()).unwrap();
        assert_eq!(report.added, 1);
        assert_eq!(report.problems.len(), 1);
        let entry = &index.songs().unwrap()[0];
        assert_eq!(entry.song_id, None);
        assert!(
            entry.error.as_deref().unwrap().contains("not valid JSON"),
            "{entry:?}"
        );
    }

    #[test]
    fn filters_and_facets() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut index = Index::open_in_memory().unwrap();
        let with = |title: &str, key: &str, style: &str, tags: &[&str]| {
            let mut song = Song::from_json(AUTUMN).unwrap();
            song.meta.title = title.into();
            song.meta.key = key.into();
            song.meta.style = style.into();
            song.meta.tags = tags.iter().map(|t| (*t).to_owned()).collect();
            song.to_json()
        };
        write(
            &root.join("a.jchart"),
            &with("Alpha", "G minor", "Swing", &["Gig", "blues"]),
            9,
        );
        write(
            &root.join("b.jchart"),
            &with("Beta", "g MINOR", "Ballad", &["gig"]),
            9,
        );
        write(
            &root.join("c.jchart"),
            &with("Gamma", "F major", "Swing", &["blues"]),
            9,
        );
        write(&root.join("d.jchart"), &with("Delta", "", "", &[]), 9);
        index.refresh(root).unwrap();

        let list = |query: &str, key: Option<&str>, style: Option<&str>, tags: &[&str]| {
            let filters = SongFilters {
                key: key.map(str::to_owned),
                style: style.map(str::to_owned),
                tags: tags.iter().map(|t| (*t).to_owned()).collect(),
            };
            titles(&index.list(query, &filters).unwrap())
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            list("", None, None, &[]),
            ["Alpha", "Beta", "Delta", "Gamma"]
        );
        assert_eq!(list("", Some("G Minor"), None, &[]), ["Alpha", "Beta"]);
        assert_eq!(list("", None, Some("swing"), &[]), ["Alpha", "Gamma"]);
        assert_eq!(list("", None, None, &["GIG"]), ["Alpha", "Beta"]);
        assert_eq!(list("", None, None, &["gig", "blues"]), ["Alpha"]);
        assert_eq!(
            list("", None, Some("Swing"), &["blues"]),
            ["Alpha", "Gamma"]
        );
        assert_eq!(list("gam", None, Some("Swing"), &[]), ["Gamma"]);
        assert_eq!(
            list("", Some("G"), None, &[]),
            Vec::<String>::new(),
            "exact key"
        );

        let facets = index.facets().unwrap();
        assert_eq!(facets.keys, ["F major", "G minor"]);
        assert_eq!(facets.styles, ["Ballad", "Swing"]);
        assert_eq!(facets.tags, ["blues", "Gig"]);
    }

    #[test]
    fn paths_for_song_id() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut index = Index::open_in_memory().unwrap();
        write(&root.join("a.jchart"), AUTUMN, 9);
        write(&root.join("copy.jchart"), AUTUMN, 9);
        index.refresh(root).unwrap();
        let id = Song::from_json(AUTUMN).unwrap().id;
        assert_eq!(
            index.paths_for_song_id(&id).unwrap(),
            [root.join("a.jchart"), root.join("copy.jchart")]
        );
        assert!(index.paths_for_song_id("nope").unwrap().is_empty());
    }

    #[test]
    fn search() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(
            &root.join("a.jchart"),
            &song("Autumn Leaves", "Joseph Kosma", &["standard"]),
            100,
        );
        write(
            &root.join("b.jchart"),
            &song("Blue Bossa", "Kenny Dorham", &["latin", "standard"]),
            100,
        );
        write(
            &root.join("c.jchart"),
            &song("100% Swing_Tune", "Nobody", &[]),
            100,
        );
        let mut index = Index::open_in_memory().unwrap();
        index.refresh(root).unwrap();

        let find = |q: &str| titles(&index.search(q).unwrap()).join(", ");
        assert_eq!(find("autumn"), "Autumn Leaves");
        assert_eq!(find("DORHAM"), "Blue Bossa");
        assert_eq!(find("latin"), "Blue Bossa");
        assert_eq!(find("standard"), "Autumn Leaves, Blue Bossa");
        assert_eq!(
            find("g minor"),
            "100% Swing_Tune, Autumn Leaves, Blue Bossa"
        );
        assert_eq!(find("%"), "100% Swing_Tune");
        assert_eq!(find("g_t"), "100% Swing_Tune");
        assert_eq!(find("zzz"), "");
        let blue = index.get(&root.join("b.jchart")).unwrap().unwrap();
        assert_eq!(blue.tags, ["latin", "standard"]);
        assert_eq!(blue.composer, "Kenny Dorham");
        assert_eq!(blue.tempo, Some(160));
    }

    #[test]
    fn update_and_remove_single_entries() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jchart");
        let mut s = Song::from_json(AUTUMN).unwrap();
        fs::write(&path, s.to_json()).unwrap();
        let mut index = Index::open_in_memory().unwrap();
        index.update_from_song(&path, &s).unwrap();
        s.meta.title = "Renamed".into();
        index.update_from_song(&path, &s).unwrap();
        assert_eq!(titles(&index.songs().unwrap()), ["Renamed"]);
        index.remove(&path).unwrap();
        assert!(index.songs().unwrap().is_empty());
        assert_eq!(index.get(&path).unwrap(), None);
    }

    #[test]
    fn open_persists_and_rebuilds_stale_or_corrupt_databases() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("index.sqlite");
        let songs = dir.path().join("songs");
        fs::create_dir(&songs).unwrap();
        write(&songs.join("a.jchart"), AUTUMN, 100);

        Index::open(&db).unwrap().refresh(&songs).unwrap();
        assert_eq!(
            Index::open(&db).unwrap().songs().unwrap().len(),
            1,
            "persists"
        );

        // Another schema version: dropped and recreated empty.
        Connection::open(&db)
            .unwrap()
            .pragma_update(None, "user_version", 99)
            .unwrap();
        assert!(Index::open(&db).unwrap().songs().unwrap().is_empty());

        // Not a database at all.
        drop(fs::remove_file(db.with_extension("sqlite-wal")));
        drop(fs::remove_file(db.with_extension("sqlite-shm")));
        fs::write(
            &db,
            b"this is not sqlite, just some bytes that are long enough to matter",
        )
        .unwrap();
        let mut index = Index::open(&db).unwrap();
        assert_eq!(index.refresh(&songs).unwrap().added, 1);
    }

    #[test]
    fn like_escaping() {
        assert_eq!(escape_like(r"50%_a\b"), r"50\%\_a\\b");
    }
}

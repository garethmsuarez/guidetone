//! The library end to end, in a temp folder seeded with the repo's fixtures.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use guidetone_chart_model::{Setlist, SetlistEntry, Song};
use guidetone_library::{
    AppConfig, Change, Library, LibraryError, SongFilters, SongSummary, read_import, watch,
};

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// A temp library folder holding a copy of every `.jchart` fixture, plus a library on it
/// with its index file in a separate temp "app data" folder.
struct Setup {
    songs: tempfile::TempDir,
    _data: tempfile::TempDir,
    library: Library,
}

fn setup() -> Setup {
    let songs = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    for entry in fs::read_dir(fixtures_dir()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "jchart") {
            fs::copy(&path, songs.path().join(path.file_name().unwrap())).unwrap();
        }
    }
    let mut library = Library::open(songs.path(), &data.path().join("index.sqlite")).unwrap();
    library.refresh().unwrap();
    Setup {
        songs,
        _data: data,
        library,
    }
}

fn titles(songs: &[SongSummary]) -> Vec<String> {
    songs.iter().map(|s| s.title.clone()).collect()
}

fn filters(key: Option<&str>, tags: &[&str]) -> SongFilters {
    SongFilters {
        key: key.map(str::to_owned),
        style: None,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
    }
}

#[test]
fn fixtures_are_listed_and_searchable() {
    let s = setup();
    let all = s.library.songs().unwrap();
    assert_eq!(
        titles(&all),
        [
            "Autumn Leaves",
            "Harbor Lights at Dawn",
            "Lantern Waltz",
            "Quick Changes",
            "Tuesday Blues",
            "Two Roads"
        ]
    );
    assert!(all.iter().all(|s| s.error.is_none() && s.song_id.is_some()));

    let lib = &s.library;
    let none = SongFilters::default();
    assert_eq!(
        titles(&lib.list("lantern", &none).unwrap()),
        ["Lantern Waltz"]
    );
    assert_eq!(
        titles(&lib.list("minor", &none).unwrap()),
        ["Autumn Leaves", "Lantern Waltz"],
        "free text matches the key"
    );
    assert_eq!(
        titles(&lib.list("", &filters(Some("bb major"), &[])).unwrap()),
        ["Quick Changes"]
    );
    assert_eq!(
        titles(&lib.list("", &filters(None, &["ballad"])).unwrap()),
        ["Harbor Lights at Dawn"]
    );
    assert_eq!(
        titles(&lib.list("", &filters(None, &["fixture", "minor"])).unwrap()),
        ["Lantern Waltz"]
    );

    let facets = lib.facets().unwrap();
    assert!(facets.keys.contains(&"D minor".to_owned()));
    assert!(facets.tags.contains(&"rhythm changes".to_owned()));
}

#[test]
fn save_updates_the_index_and_refuses_paths_outside() {
    let mut s = setup();
    let path = s.songs.path().join("two-roads.jchart");
    let mut song = s.library.load(&path).unwrap();
    song.meta.title = "Three Roads".into();
    assert_eq!(s.library.save(&path, &song).unwrap(), []);
    assert_eq!(titles(&s.library.search("three").unwrap()), ["Three Roads"]);
    assert_eq!(s.library.load(&path).unwrap(), song);
    let report = s.library.refresh().unwrap();
    assert_eq!((report.added, report.updated, report.unchanged), (0, 0, 6));

    let elsewhere = tempfile::tempdir().unwrap();
    for bad in [
        elsewhere.path().join("x.jchart"),
        s.songs.path().join("../x.jchart"),
        s.songs.path().join("x.json"),
    ] {
        assert!(matches!(
            s.library.save(&bad, &song),
            Err(LibraryError::OutsideLibrary { .. })
        ));
        assert!(!bad.exists());
    }
}

#[test]
fn new_songs_get_unique_files_and_are_indexed() {
    let mut s = setup();
    let (a, song_a) = s.library.new_song("Blue Note Avenue").unwrap();
    let (b, song_b) = s.library.new_song("Blue Note Avenue").unwrap();
    let (c, _) = s.library.new_song("   ").unwrap();
    assert_eq!(a, s.songs.path().join("blue-note-avenue.jchart"));
    assert_eq!(b, s.songs.path().join("blue-note-avenue-2.jchart"));
    assert_eq!(c, s.songs.path().join("untitled.jchart"));
    assert_ne!(song_a.id, song_b.id);
    assert!(song_a.validate().is_empty(), "{:#?}", song_a.validate());
    assert_eq!(
        Song::from_json(&fs::read_to_string(&a).unwrap()).unwrap(),
        song_a
    );
    assert_eq!(s.library.search("blue note").unwrap().len(), 2);
    assert_eq!(s.library.search("untitled").unwrap().len(), 1);
}

#[test]
fn an_imported_playlist_goes_into_its_own_folder() {
    let mut s = setup();
    let html = fs::read_to_string(fixtures_dir().join("ireal/fixtures.html")).unwrap();
    let import = read_import(&html).unwrap();
    let folder = import.collection.as_deref();
    assert_eq!(folder, Some("Guidetone Fixtures"));
    let paths: Vec<PathBuf> = import
        .songs
        .iter()
        .map(|i| s.library.add_song(&i.song, folder).unwrap())
        .collect();
    let dir = s.songs.path().join("guidetone-fixtures");
    assert_eq!(paths[0], dir.join("autumn-leaves.jchart"));
    assert!(paths.iter().all(|p| p.starts_with(&dir)));
    // Indexed alongside the copies already in the library, and found again on refresh.
    assert_eq!(s.library.search("autumn leaves").unwrap().len(), 2);
    s.library.refresh().unwrap();
    assert_eq!(s.library.search("autumn leaves").unwrap().len(), 2);
    assert_eq!(
        s.library.load(&paths[4]).unwrap(),
        import.songs[4].song,
        "saved as imported"
    );
    // Importing again doesn't overwrite.
    let again = s.library.add_song(&import.songs[0].song, folder).unwrap();
    assert_eq!(again, dir.join("autumn-leaves-2.jchart"));
}

#[test]
fn delete_removes_the_file_and_its_entry() {
    let mut s = setup();
    let path = s.songs.path().join("tuesday-blues.jchart");
    let mut removed = None;
    s.library
        .delete_with(&path, |p| {
            removed = Some(p.to_owned());
            fs::remove_file(p)
        })
        .unwrap();
    assert_eq!(removed.as_deref(), Some(path.as_path()));
    assert!(!path.exists());
    assert!(s.library.search("tuesday").unwrap().is_empty());

    // Gone, outside, or wrong type: refused before anything is removed.
    let never = |_: &Path| -> std::io::Result<()> { panic!("must not be called") };
    assert!(s.library.delete_with(&path, never).is_err());
    assert!(
        s.library
            .delete_with(Path::new("/etc/passwd"), never)
            .is_err()
    );
}

/// Uses the real system trash, so it's ignored by default:
/// `cargo test -p guidetone-library --test library -- --ignored`.
#[test]
#[ignore = "moves a file to the real system trash"]
fn delete_moves_to_the_system_trash() {
    let mut s = setup();
    let path = s.songs.path().join("two-roads.jchart");
    s.library.delete(&path).unwrap();
    assert!(!path.exists());
    assert!(s.library.search("two roads").unwrap().is_empty());
}

#[test]
fn setlists_are_created_listed_and_updated() {
    let mut s = setup();
    let ids: Vec<String> = s
        .library
        .songs()
        .unwrap()
        .into_iter()
        .filter_map(|s| s.song_id)
        .take(3)
        .collect();
    let mut draft = Setlist::new("", "Friday at the Lantern");
    draft.songs = ids.iter().map(SetlistEntry::new).collect();

    let (path, saved) = s.library.save_setlist(None, &draft).unwrap();
    assert_eq!(path, s.songs.path().join("friday-at-the-lantern.jset"));
    assert_eq!(saved.id.len(), 36, "a UUID was assigned");

    let mut edited = saved.clone();
    edited.songs.reverse();
    let (same_path, _) = s.library.save_setlist(Some(&path), &edited).unwrap();
    assert_eq!(same_path, path);

    fs::create_dir(s.songs.path().join("gigs")).unwrap();
    fs::write(s.songs.path().join("gigs/broken.jset"), "{ nope").unwrap();

    let listed = s.library.setlists().unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].setlist.as_ref(), Some(&edited));
    assert!(listed[1].setlist.is_none());
    assert!(listed[1].error.as_deref().unwrap().contains("broken.jset"));

    // Entries resolve back to song files through the index.
    let first = &edited.songs[0].song_id;
    assert_eq!(
        s.library
            .list("", &SongFilters::default())
            .unwrap()
            .iter()
            .filter(|x| x.song_id.as_ref() == Some(first))
            .count(),
        1
    );

    assert!(matches!(
        s.library
            .save_setlist(Some(&s.songs.path().join("x.jchart")), &edited),
        Err(LibraryError::OutsideLibrary { .. })
    ));
}

#[test]
fn external_edits_are_seen_by_the_watcher_and_refresh() {
    let mut s = setup();
    let (tx, rx) = mpsc::channel();
    let _watcher = watch(s.songs.path(), Duration::from_millis(100), move |change| {
        let _ = tx.send(change);
    })
    .unwrap();

    // Another program rewrites a song and drops in a new one.
    let path = s.songs.path().join("quick-changes.jchart");
    let mut song = Song::from_json(&fs::read_to_string(&path).unwrap()).unwrap();
    song.meta.title = "Quicker Changes".into();
    fs::write(&path, song.to_json()).unwrap();
    fs::copy(&path, s.songs.path().join("copy.jchart")).unwrap();
    fs::write(s.songs.path().join("notes.txt"), "ignored").unwrap();

    let mut seen = Vec::new();
    while !(seen.contains(&path) && seen.contains(&s.songs.path().join("copy.jchart"))) {
        match rx
            .recv_timeout(Duration::from_secs(10))
            .expect("watcher reported nothing")
        {
            Change::Paths(paths) => seen.extend(paths),
            Change::Rescan => break,
            Change::Error(e) => panic!("{e}"),
        }
    }
    assert!(!seen.iter().any(|p| p.ends_with("notes.txt")), "{seen:?}");

    let report = s.library.refresh().unwrap();
    assert_eq!((report.added, report.updated), (1, 1));
    assert_eq!(s.library.search("quicker").unwrap().len(), 2);
}

#[test]
fn the_library_folder_is_remembered() {
    let config_dir = tempfile::tempdir().unwrap();
    let path = config_dir.path().join("guidetone/settings.json");
    assert_eq!(AppConfig::load(&path).unwrap().library_folder, None);
    let config = AppConfig {
        library_folder: Some("/music/charts".into()),
        ..AppConfig::default()
    };
    config.save(&path).unwrap();
    assert_eq!(
        AppConfig::load(&path).unwrap().library_folder,
        Some(PathBuf::from("/music/charts"))
    );
}

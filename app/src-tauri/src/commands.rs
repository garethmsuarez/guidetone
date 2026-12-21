//! Tauri commands: thin wrappers that call the library crate and map errors. No
//! business logic lives here.

use std::fs;
use std::path::PathBuf;

use guidetone_chart_io::{ChordPro, Export, Exporter, IReal, Import};
use guidetone_chart_model::{
    BarCell, BarChord, ChordDiagram, ChordId, ChordVoicings, Issue, NextChordView, Setlist, Song,
    SongAnalysis, SuggestionView, TimeSignature, VoicingSettings, format_bar_cell, parse_bar_cell,
};
use guidetone_library::{Facets, SetlistFile, SongFilters, SongSummary};
use guidetone_theory_core::{ChordParts, ChordSymbol};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::error::CommandError;
use crate::state::{AppState, LibraryInfo};

/// Versions of the app shell and every guidetone crate it links.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PingResponse {
    pub app: String,
    pub theory_core: String,
    pub chart_model: String,
    pub chart_io: String,
    pub library: String,
}

/// Health check: returns the version of each linked crate.
#[tauri::command]
pub fn ping() -> PingResponse {
    PingResponse {
        app: env!("CARGO_PKG_VERSION").to_owned(),
        theory_core: guidetone_theory_core::VERSION.to_owned(),
        chart_model: guidetone_chart_model::VERSION.to_owned(),
        chart_io: guidetone_chart_io::VERSION.to_owned(),
        library: guidetone_library::VERSION.to_owned(),
    }
}

/// The open library folder, if one has been chosen.
#[tauri::command]
pub fn current_library(state: State<'_, AppState>) -> Option<LibraryInfo> {
    state.current()
}

/// Asks the user for a folder and opens it as the library (remembered for next launch).
/// `null` if they cancel.
#[tauri::command]
pub async fn choose_library_folder(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<LibraryInfo>, CommandError> {
    let dialog = app.dialog().file().set_title("Choose your song folder");
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_folder())
        .await
        .map_err(CommandError::failed)?;
    let Some(picked) = picked else {
        return Ok(None);
    };
    let root = picked.into_path().map_err(CommandError::failed)?;
    state.open_folder(&app, &root, true).map(Some)
}

/// Songs matching the free-text `query` and `filters`, sorted by title.
#[tauri::command]
pub fn list_songs(
    state: State<'_, AppState>,
    query: String,
    filters: SongFilters,
) -> Result<Vec<SongSummary>, CommandError> {
    state.with_library(|l| l.list(&query, &filters))
}

/// Distinct keys, styles and tags, for filter menus.
#[tauri::command]
pub fn library_facets(state: State<'_, AppState>) -> Result<Facets, CommandError> {
    state.with_library(|l| l.facets())
}

#[tauri::command]
pub fn load_song(state: State<'_, AppState>, path: PathBuf) -> Result<Song, CommandError> {
    state.with_library(|l| l.load(&path))
}

/// Validates and saves the song, then updates the index. Returns warnings; errors
/// refuse the save (`kind: "invalid"`).
#[tauri::command]
pub fn save_song(
    state: State<'_, AppState>,
    path: PathBuf,
    song: Song,
) -> Result<Vec<Issue>, CommandError> {
    state.with_library(|l| l.save(&path, &song))
}

/// A song created by [`new_song`].
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
pub struct NewSong {
    pub path: PathBuf,
    pub song: Song,
}

/// Creates a song file in the library folder, named after `title`.
#[tauri::command]
pub fn new_song(state: State<'_, AppState>, title: String) -> Result<NewSong, CommandError> {
    state
        .with_library(|l| l.new_song(&title))
        .map(|(path, song)| NewSong { path, song })
}

/// Moves the song file to the system trash.
#[tauri::command]
pub fn delete_song(state: State<'_, AppState>, path: PathBuf) -> Result<(), CommandError> {
    state.with_library(|l| l.delete(&path))
}

#[tauri::command]
pub fn list_setlists(state: State<'_, AppState>) -> Result<Vec<SetlistFile>, CommandError> {
    state.with_library(|l| l.setlists())
}

/// A setlist as saved by [`save_setlist`].
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
pub struct SavedSetlist {
    pub path: PathBuf,
    pub setlist: Setlist,
}

/// Saves a setlist. With `path` `null`, creates a new `.jset` named after it (and gives
/// it an id if `id` is empty).
#[tauri::command]
pub fn save_setlist(
    state: State<'_, AppState>,
    path: Option<PathBuf>,
    setlist: Setlist,
) -> Result<SavedSetlist, CommandError> {
    state
        .with_library(|l| l.save_setlist(path.as_deref(), &setlist))
        .map(|(path, setlist)| SavedSetlist { path, setlist })
}

/// A chord symbol, parsed. Failing to parse is an expected answer, not a command error:
/// the chart shows such symbols as written, marked invalid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ParsedChord {
    Ok {
        parts: Box<ChordParts>,
        /// The symbol in canonical spelling (`Cm7b5`, `C7b9#11`).
        canonical: String,
    },
    Error {
        message: String,
        /// Index of the offending character (in chars, not bytes).
        position: u32,
    },
}

fn parse(symbol: &str) -> ParsedChord {
    match ChordSymbol::parse(symbol) {
        Ok(chord) => {
            let parts = chord.parts();
            ParsedChord::Ok {
                canonical: parts.canonical(),
                parts: Box::new(parts),
            }
        }
        Err(e) => ParsedChord::Error {
            message: e.kind.to_string(),
            // A chord symbol is never 4 billion characters long.
            position: u32::try_from(e.position).unwrap_or(u32::MAX),
        },
    }
}

/// Parses one chord symbol (live validation while typing).
#[tauri::command]
pub fn parse_chord(symbol: String) -> ParsedChord {
    parse(&symbol)
}

/// Parses many chord symbols at once (rendering a chart), in the same order.
#[tauri::command]
pub fn parse_chords(symbols: Vec<String>) -> Vec<ParsedChord> {
    symbols.iter().map(|s| parse(s)).collect()
}

/// One bar of typed chart text, read with the text format's rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ParsedBar {
    Ok { cell: BarCell },
    Error { message: String },
}

fn time_signature(text: &str) -> Result<TimeSignature, String> {
    text.parse().map_err(|e| format!("time signature: {e}"))
}

/// Reads one bar as typed in the editor (`Cm7 F7`, `Cm7(3) F7(1)`, `%`) in the song's
/// time signature. Problems are an expected answer while typing, not a command error.
#[tauri::command]
pub fn parse_bar(text: String, time_signature: String) -> ParsedBar {
    let result = self::time_signature(&time_signature)
        .and_then(|time| parse_bar_cell(&text, time).map_err(|e| e.to_string()));
    match result {
        Ok(cell) => ParsedBar::Ok { cell },
        Err(message) => ParsedBar::Error { message },
    }
}

/// The text the editor shows for a bar's chords (beats only when not an even split).
#[tauri::command]
pub fn format_bar(chords: Vec<BarChord>, time_signature: String) -> Result<String, CommandError> {
    let time = self::time_signature(&time_signature).map_err(CommandError::failed)?;
    format_bar_cell(&chords, time).map_err(CommandError::failed)
}

/// The song as chart text, for editing as text.
#[tauri::command]
pub fn song_to_text(song: Song) -> Result<String, CommandError> {
    song.to_chart_text().map_err(CommandError::failed)
}

/// Edited text applied to a song.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum TextApplied {
    Ok {
        song: Box<Song>,
    },
    /// The text can't be read: `line` counts from 1.
    Error {
        line: u32,
        message: String,
    },
}

/// A fresh random chord id.
fn random_chord_id() -> ChordId {
    let bytes = uuid::Uuid::new_v4().into_bytes();
    let mut eight = [0; ChordId::LEN];
    eight.copy_from_slice(&bytes[..ChordId::LEN]);
    ChordId::from_random_bytes(eight)
}

/// Reads `text` as the new content of `song`, keeping its id, unknown fields, voicing
/// overrides and the ids of chords that still line up. Problems with the text are an
/// expected answer while typing, not a command error.
#[tauri::command]
pub fn song_from_text(song: Song, text: String) -> TextApplied {
    match song.with_chart_text(&text, random_chord_id) {
        Ok(song) => TextApplied::Ok {
            song: Box::new(song),
        },
        Err(e) => TextApplied::Error {
            line: u32::try_from(e.line).unwrap_or(u32::MAX),
            message: e.kind.to_string(),
        },
    }
}

/// Ranked voicings for one chord of the open song, leading from the chord before it in
/// playing order, with the chord's pin (if any) listed and checked. Async, so the search
/// runs off the main thread.
#[tauri::command]
pub async fn chord_voicings(
    song: Song,
    chord_id: ChordId,
    settings: VoicingSettings,
) -> ChordVoicings {
    guidetone_chart_model::chord_voicings(&song, &chord_id, &settings)
}

/// The voicing the chart shows for every chord, in playing order: its pin, else the best
/// voicing leading from the chord before.
#[tauri::command]
pub async fn song_diagrams(song: Song, settings: VoicingSettings) -> Vec<ChordDiagram> {
    guidetone_chart_model::song_diagrams(&song, &settings)
}

/// The harmonic analysis of the open song: a key per section, a roman numeral and
/// function per chord, and its ii–V(–I) units.
#[tauri::command]
pub async fn analyze_song(song: Song) -> SongAnalysis {
    guidetone_chart_model::song_analysis(&song)
}

/// Reharmonization suggestions for the selected chords of the open song (usually one
/// bar's). Derived data: nothing changes until the app applies one as an edit.
#[tauri::command]
pub async fn suggest_substitutions(song: Song, selection: Vec<ChordId>) -> Vec<SuggestionView> {
    guidetone_chart_model::song_suggestions(&song, &selection)
}

/// Chords that could follow the chord `after` in the open song, from what it does there.
#[tauri::command]
pub async fn suggest_next_chords(song: Song, after: ChordId) -> Vec<NextChordView> {
    guidetone_chart_model::song_next_chords(&song, &after)
}

/// A file picked for import: its name and text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct ImportSource {
    pub name: String,
    pub text: String,
}

/// Bigger files than this aren't read (iReal's whole jazz playlist is a few MB).
const MAX_IMPORT_BYTES: u64 = 64 * 1024 * 1024;

/// Asks the user for a file to import (an iReal Pro playlist page or saved link, or a
/// ChordPro file) and reads it. `null` if they cancel.
#[tauri::command]
pub async fn read_import_file(app: AppHandle) -> Result<Option<ImportSource>, CommandError> {
    let dialog = app.dialog().file().set_title("Import songs").add_filter(
        "iReal Pro or ChordPro",
        &[
            "html", "htm", "txt", "cho", "chordpro", "chopro", "crd", "pro",
        ],
    );
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_file())
        .await
        .map_err(CommandError::failed)?;
    let Some(picked) = picked else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(CommandError::failed)?;
    let size = fs::metadata(&path).map_err(CommandError::failed)?.len();
    if size > MAX_IMPORT_BYTES {
        return Err(CommandError::failed(format!(
            "{} is too big to import ({} MB)",
            path.display(),
            size / (1024 * 1024)
        )));
    }
    let bytes = fs::read(&path).map_err(CommandError::failed)?;
    Ok(Some(ImportSource {
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        text: String::from_utf8_lossy(&bytes).into_owned(),
    }))
}

/// Reads songs from `text` (a pasted link or a file's text) without saving them: each
/// song with its report, songs that couldn't be read, and the playlist name.
#[tauri::command]
pub async fn preview_import(text: String) -> Result<Import, CommandError> {
    guidetone_library::read_import(&text).map_err(CommandError::failed)
}

/// One song saved by [`import_songs`], or why it wasn't.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct ImportedFile {
    pub title: String,
    pub path: Option<PathBuf>,
    pub error: Option<String>,
}

/// Saves imported songs as new files, in the library folder or its subfolder `folder`.
/// A song that fails doesn't stop the rest.
#[tauri::command]
pub fn import_songs(
    state: State<'_, AppState>,
    songs: Vec<Song>,
    folder: Option<String>,
) -> Result<Vec<ImportedFile>, CommandError> {
    state.with_library(|l| {
        Ok(songs
            .iter()
            .map(|song| {
                let saved = l.add_song(song, folder.as_deref());
                ImportedFile {
                    title: song.meta.title.clone(),
                    error: saved.as_ref().err().map(ToString::to_string),
                    path: saved.ok(),
                }
            })
            .collect())
    })
}

/// A format songs can be exported to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    /// An `irealb://` link (saved as an HTML page holding it).
    Ireal,
    /// ChordPro text with chord grids (saved as `.cho`).
    Chordpro,
}

fn export_with(song: &Song, format: ExportFormat) -> Export {
    match format {
        ExportFormat::Ireal => IReal.export(song),
        ExportFormat::Chordpro => ChordPro.export(song),
    }
}

/// The song in `format`, with notes on anything the format can't hold.
#[tauri::command]
pub fn export_song(song: Song, format: ExportFormat) -> Export {
    export_with(&song, format)
}

/// Asks where to save the song in `format`, and writes it there. `null` if the user
/// cancels.
#[tauri::command]
pub async fn save_export(
    app: AppHandle,
    song: Song,
    format: ExportFormat,
) -> Result<Option<PathBuf>, CommandError> {
    let export = export_with(&song, format);
    let title = if song.meta.title.trim().is_empty() {
        "Untitled".to_owned()
    } else {
        song.meta.title.trim().to_owned()
    };
    let (contents, extension, kind) = match format {
        ExportFormat::Ireal => (
            guidetone_chart_io::ireal::html_page(&title, &[(export.text, title.clone())]),
            "html",
            "iReal Pro page",
        ),
        ExportFormat::Chordpro => (export.text, "cho", "ChordPro"),
    };
    let file_name: String = title
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':') {
                '-'
            } else {
                c
            }
        })
        .collect();
    let dialog = app
        .dialog()
        .file()
        .set_title("Export song")
        .set_file_name(format!("{file_name}.{extension}"))
        .add_filter(kind, &[extension]);
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.blocking_save_file())
        .await
        .map_err(CommandError::failed)?;
    let Some(picked) = picked else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(CommandError::failed)?;
    guidetone_library::write_atomic(&path, contents.as_bytes()).map_err(CommandError::failed)?;
    Ok(Some(path))
}

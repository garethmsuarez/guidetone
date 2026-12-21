//! Guidetone Tauri shell. Commands here validate input, call a crate, and map errors;
//! they contain no business logic.

mod commands;
mod error;
mod state;

use tauri::Manager;
use tauri_specta::{Builder, ErrorHandlingMode, collect_commands, collect_events};

pub use commands::PingResponse;
pub use error::CommandError;
pub use state::{LibraryChanged, LibraryInfo};

use state::AppState;

/// Absolute path of the generated TypeScript bindings (`app/src/generated/bindings.ts`).
pub const BINDINGS_PATH: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/../src/generated/bindings.ts");

/// The single list of IPC commands and events, shared by the runtime and the bindings
/// exporter. Failing commands return `{ status: "error", error: CommandError }` in TS
/// rather than rejecting, so errors are typed.
pub fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .error_handling(ErrorHandlingMode::Result)
        .commands(collect_commands![
            commands::ping,
            commands::current_library,
            commands::choose_library_folder,
            commands::list_songs,
            commands::library_facets,
            commands::load_song,
            commands::save_song,
            commands::new_song,
            commands::delete_song,
            commands::list_setlists,
            commands::save_setlist,
            commands::parse_chord,
            commands::parse_chords,
            commands::parse_bar,
            commands::format_bar,
            commands::song_to_text,
            commands::song_from_text,
            commands::chord_voicings,
            commands::song_diagrams,
            commands::analyze_song,
            commands::suggest_substitutions,
            commands::suggest_next_chords,
            commands::read_import_file,
            commands::preview_import,
            commands::import_songs,
            commands::export_song,
            commands::save_export,
        ])
        .events(collect_events![LibraryChanged])
}

/// Writes `app/src/generated/bindings.ts` from the Rust command and type definitions.
pub fn export_bindings() {
    specta_builder()
        .export(
            specta_typescript::Typescript::default().header("// @ts-nocheck\n/* eslint-disable */"),
            BINDINGS_PATH,
        )
        .expect("failed to export TypeScript bindings");
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = specta_builder();

    #[cfg(debug_assertions)]
    export_bindings();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app)?;
            let paths = app.path();
            let state = AppState::new(
                paths
                    .app_config_dir()?
                    .join(guidetone_library::CONFIG_FILE_NAME),
                paths.app_data_dir()?.join("index.sqlite"),
            );
            if let Some(root) = state.remembered_folder() {
                // A folder that has gone (unplugged drive) is skipped but stays
                // remembered, so it opens again once it's back.
                if let Err(e) = state.open_folder(app.handle(), &root, false) {
                    eprintln!("guidetone: can't open {}: {e}", root.display());
                }
            }
            app.manage(state);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Guidetone");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_reports_all_crate_versions() {
        let r = commands::ping();
        for v in [
            &r.app,
            &r.theory_core,
            &r.chart_model,
            &r.chart_io,
            &r.library,
        ] {
            assert!(!v.is_empty());
        }
    }

    #[test]
    fn library_errors_map_to_command_errors() {
        let library = guidetone_library::Library::open_in_memory("/songs").unwrap();
        let err = library
            .load(std::path::Path::new("/etc/passwd"))
            .unwrap_err();
        assert!(matches!(
            CommandError::from(err),
            CommandError::OutsideLibrary { .. }
        ));
    }

    #[test]
    fn parse_chords_reports_parts_and_errors() {
        let parsed = commands::parse_chords(vec!["Bbmaj7#11".into(), "H7".into()]);
        match &parsed[0] {
            commands::ParsedChord::Ok { parts, canonical } => {
                assert_eq!(parts.root, "Bb");
                assert_eq!(canonical, "Bbmaj7#11");
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            parsed[1],
            commands::ParsedChord::Error { position: 0, .. }
        ));
    }

    #[test]
    fn bars_parse_and_format_with_the_text_rules() {
        assert!(matches!(
            commands::parse_bar("Cm7(2) F7".into(), "3/4".into()),
            commands::ParsedBar::Ok { .. }
        ));
        let commands::ParsedBar::Error { message } =
            commands::parse_bar("A B C".into(), "4/4".into())
        else {
            panic!("uneven split must fail");
        };
        assert!(message.contains("evenly"), "{message}");
        let chords = vec![
            guidetone_chart_model::BarChord {
                symbol: "Cm7".into(),
                beats: 3,
            },
            guidetone_chart_model::BarChord {
                symbol: "F7".into(),
                beats: 1,
            },
        ];
        assert_eq!(
            commands::format_bar(chords, "4/4".into()).unwrap(),
            "Cm7(3) F7(1)"
        );
    }

    #[test]
    fn text_round_trips_through_the_commands() {
        let text = "title: T\nform: A\n\n[A]\n| Cm7 | F7 |\n";
        let empty = guidetone_chart_model::Song::new("song-id");
        let commands::TextApplied::Ok { song } = commands::song_from_text(empty, text.into())
        else {
            panic!("text must read");
        };
        assert_eq!(song.id, "song-id");
        assert!(song.chord_events().all(|c| c.id.is_well_formed()));
        assert_eq!(commands::song_to_text(*song.clone()).unwrap(), text);

        let commands::TextApplied::Error { line, .. } =
            commands::song_from_text(*song, "title: T\n[A]\n| A B C |\n".into())
        else {
            panic!("uneven bar must fail");
        };
        assert_eq!(line, 3);
    }

    /// Regenerates the TS bindings; CI fails if the committed file is stale.
    #[test]
    fn export_ts_bindings() {
        export_bindings();
    }
}

//! Guidetone Tauri shell. Commands here validate input, call a crate, and map errors;
//! they contain no business logic.

use serde::Serialize;
use specta::Type;
use tauri_specta::{Builder, collect_commands};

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
fn ping() -> PingResponse {
    PingResponse {
        app: env!("CARGO_PKG_VERSION").to_owned(),
        theory_core: guidetone_theory_core::VERSION.to_owned(),
        chart_model: guidetone_chart_model::VERSION.to_owned(),
        chart_io: guidetone_chart_io::VERSION.to_owned(),
        library: guidetone_library::VERSION.to_owned(),
    }
}

/// Absolute path of the generated TypeScript bindings (`app/src/generated/bindings.ts`).
pub const BINDINGS_PATH: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/../src/generated/bindings.ts");

/// The single list of IPC commands, shared by the runtime and the bindings exporter.
/// Model types no command uses yet are listed with `.typ` so the frontend has them.
pub fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .commands(collect_commands![ping])
        .typ::<guidetone_chart_model::Song>()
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
        .invoke_handler(builder.invoke_handler())
        .run(tauri::generate_context!())
        .expect("error while running Guidetone");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_reports_all_crate_versions() {
        let r = ping();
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

    /// Regenerates the TS bindings; CI fails if the committed file is stale.
    #[test]
    fn export_ts_bindings() {
        export_bindings();
    }
}

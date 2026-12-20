//! App settings that live outside the library folder (the app config dir).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use guidetone_chart_model::Extra;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::atomic::write_atomic;

/// File name of the settings file inside the app config dir.
pub const CONFIG_FILE_NAME: &str = "settings.json";

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("settings {}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("settings {}: not valid: {source}", path.display())]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
}

/// Settings stored as JSON. Unknown fields are kept, so an older build doesn't erase
/// settings added by a newer one.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    /// The song folder chosen by the user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library_folder: Option<PathBuf>,
    #[serde(flatten)]
    pub extra: Extra,
}

impl AppConfig {
    /// Reads the settings file; a missing file gives the defaults.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(source) => {
                return Err(ConfigError::Io {
                    path: path.to_owned(),
                    source,
                });
            }
        };
        serde_json::from_str(&text).map_err(|source| ConfigError::Json {
            path: path.to_owned(),
            source,
        })
    }

    /// Writes the settings file atomically, creating its folder if needed.
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        let io_err = |source| ConfigError::Io {
            path: path.to_owned(),
            source,
        };
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(io_err)?;
        }
        let mut text = serde_json::to_string_pretty(self).expect("settings always serialize");
        text.push('\n');
        write_atomic(path, text.as_bytes()).map_err(io_err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_gives_defaults_and_save_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/settings.json");
        assert_eq!(AppConfig::load(&path).unwrap(), AppConfig::default());

        let config = AppConfig {
            library_folder: Some("/songs".into()),
            ..AppConfig::default()
        };
        config.save(&path).unwrap();
        assert_eq!(AppConfig::load(&path).unwrap(), config);
    }

    #[test]
    fn keeps_unknown_settings_and_reports_bad_json() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, r#"{ "library_folder": "/a", "theme": "dark" }"#).unwrap();
        let mut config = AppConfig::load(&path).unwrap();
        config.library_folder = Some("/b".into());
        config.save(&path).unwrap();
        let again = AppConfig::load(&path).unwrap();
        assert_eq!(again.extra["theme"], "dark");
        assert_eq!(again.library_folder, Some(PathBuf::from("/b")));

        fs::write(&path, "{").unwrap();
        assert!(matches!(
            AppConfig::load(&path),
            Err(ConfigError::Json { .. })
        ));
    }
}

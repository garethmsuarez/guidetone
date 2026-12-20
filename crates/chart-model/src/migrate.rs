//! Schema migrations for `.jchart` documents.
//!
//! Migrations work on raw JSON (`serde_json::Value`), so each step only needs to know
//! the old and new shapes, never older Rust types.
//!
//! To bump the schema:
//! 1. Increase [`CURRENT_SCHEMA_VERSION`](crate::CURRENT_SCHEMA_VERSION). [`MIGRATIONS`]
//!    then fails to compile until it has one more entry.
//! 2. Write `fn migrate_vN_to_vN1(doc: &mut Value) -> Result<(), String>` here and add it
//!    to the end of [`MIGRATIONS`]. Don't touch `schema_version`; [`to_current`] does that.
//! 3. Add tests: a fixture at the old version upgrades to the expected new document, and
//!    unknown fields survive the step.

use serde_json::Value;

use crate::CURRENT_SCHEMA_VERSION;
use crate::json::LoadError;

/// One upgrade step; the error message is shown to the user.
type Step = fn(&mut Value) -> Result<(), String>;

/// `MIGRATIONS[i]` upgrades a document from version `i + 1` to `i + 2`.
const MIGRATIONS: [Step; (CURRENT_SCHEMA_VERSION - 1) as usize] = [];

/// Upgrades `doc` from version `from` (1 ≤ `from` ≤ current) to the current version.
pub(crate) fn to_current(doc: &mut Value, from: u32) -> Result<(), LoadError> {
    debug_assert!((1..=CURRENT_SCHEMA_VERSION).contains(&from));
    for version in from..CURRENT_SCHEMA_VERSION {
        let step = MIGRATIONS[(version - 1) as usize];
        step(doc).map_err(|message| LoadError::Migration {
            from: version,
            message,
        })?;
        doc["schema_version"] = (version + 1).into();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_step_per_version() {
        assert_eq!(MIGRATIONS.len() as u32, CURRENT_SCHEMA_VERSION - 1);
    }

    #[test]
    fn current_version_is_untouched() {
        let mut doc = serde_json::json!({ "schema_version": CURRENT_SCHEMA_VERSION, "x": 1 });
        let before = doc.clone();
        to_current(&mut doc, CURRENT_SCHEMA_VERSION).unwrap();
        assert_eq!(doc, before);
    }
}

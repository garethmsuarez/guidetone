//! Music theory: chord parsing, pitch sets, harmonic analysis, voicings, fingerings,
//! substitutions.
//!
//! Pure Rust with no Tauri dependency; must compile to `wasm32-unknown-unknown`.

pub mod analysis;
pub mod chord;
pub mod interval;
pub mod pitch;
pub mod suggest;
pub mod voicing;

#[cfg(test)]
mod test_support;

pub use analysis::{
    Analysis, AnalysisChord, ChordAnalysis, Function, IiVUnit, Key, KeyEstimate, KeyParseError,
    Mode, RomanNumeral, UnitKind, analyze, estimate_key,
};
pub use chord::{ChordParts, ChordSymbol, ParseError, ParseErrorKind};
pub use interval::Interval;
pub use pitch::{Letter, NoteName, PitchClass, PitchClassSet};
pub use suggest::{
    Context, Edit, NextChord, Replacement, Rule, Suggestion, next_chords, rule, rules, suggest,
};
pub use voicing::guitar::{
    Barre, GuitarFingering, GuitarOptions, Role, STANDARD_TUNING, fingering_from_frets,
    guitar_fingerings,
};
pub use voicing::piano::{PianoOptions, PianoTemplate, PianoVoicing, piano_voicings};
pub use voicing::{NotesCheck, check_notes};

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

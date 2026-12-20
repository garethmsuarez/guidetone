//! Voicings: which actual notes to play for a chord.
//!
//! [`Palette`] says what a chord may contain (its tones plus the tensions its function
//! allows); [`piano`] builds piano voicings from templates. Notes are MIDI numbers
//! (middle C = 60).

pub mod lead;
pub mod palette;
pub mod piano;

pub use lead::voice_leading_distance;
pub use palette::Palette;

/// Middle C.
pub const MIDDLE_C: u8 = 60;

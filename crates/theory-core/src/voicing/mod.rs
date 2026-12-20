//! Voicings: which actual notes to play for a chord.
//!
//! [`Palette`] says what a chord may contain (its tones plus the tensions its function
//! allows); [`piano`] builds piano voicings from templates and [`guitar`] searches the
//! fretboard for fingerings. Notes are MIDI numbers
//! (middle C = 60).

pub mod guitar;
pub mod lead;
pub mod palette;
pub mod piano;

pub use lead::voice_leading_distance;
pub use palette::Palette;

/// Middle C.
pub const MIDDLE_C: u8 = 60;

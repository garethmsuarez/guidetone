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

use crate::chord::ChordSymbol;
use crate::interval::Interval;
use crate::pitch::NoteName;

/// Middle C.
pub const MIDDLE_C: u8 = 60;

/// What a set of notes is in a chord, and what (if anything) is wrong with it as a
/// voicing of that chord. Used to show a pinned voicing and to tell whether it still
/// fits after the chord was respelled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotesCheck {
    /// What each note is (parallel to the notes). A note the chord doesn't allow is
    /// named by its distance from the root (`b2` as `b9`, 6 semitones as `#11`).
    pub tones: Vec<Interval>,
    /// Each note spelled from the root.
    pub names: Vec<NoteName>,
    /// Plain sentences, empty when the notes fit: "has E, which C7#9 doesn't allow",
    /// "has no 3rd".
    pub problems: Vec<String>,
}

/// Checks `notes` (MIDI) as a voicing of `chord`: every note must be a chord tone, an
/// allowed tension or the slash bass; the 3rd and 7th must be there when the chord has
/// them; a slash bass must be lowest.
pub fn check_notes(chord: &ChordSymbol, notes: &[u8]) -> NotesCheck {
    let palette = Palette::new(chord);
    let mut problems = Vec::new();
    let mut tones = Vec::with_capacity(notes.len());
    for &note in notes {
        let pc = note % 12;
        let known = palette
            .allowed()
            .chain(palette.bass)
            .find(|&t| palette.pitch_class(t) == pc);
        let tone = known.unwrap_or_else(|| {
            let semis = (pc + 12 - palette.root.pitch_class().value()) % 12;
            BY_SEMITONE[usize::from(semis)]
        });
        if known.is_none() {
            problems.push(format!(
                "has {}, which {chord} doesn’t allow",
                palette.name(tone)
            ));
        }
        tones.push(tone);
    }
    let has = |t: Interval| notes.iter().any(|&n| n % 12 == palette.pitch_class(t));
    for (role, name) in [(palette.third, "3rd"), (palette.seventh, "7th")] {
        if let Some(t) = role
            && !has(t)
        {
            let name = if t.number() == 6 { "6th" } else { name };
            problems.push(format!("has no {name}"));
        }
    }
    if let (Some(bass), Some(&lowest)) = (palette.bass, notes.iter().min())
        && lowest % 12 != palette.pitch_class(bass)
    {
        problems.push(format!("doesn’t have {} in the bass", palette.name(bass)));
    }
    problems.dedup();
    NotesCheck {
        names: tones.iter().map(|&t| palette.name(t)).collect(),
        tones,
        problems,
    }
}

/// A name for each distance from the root, as lead sheets spell tensions.
const BY_SEMITONE: [Interval; 12] = [
    Interval::new(1, 0),
    Interval::new(9, -1),
    Interval::new(9, 0),
    Interval::new(3, -1),
    Interval::new(3, 0),
    Interval::new(11, 0),
    Interval::new(11, 1),
    Interval::new(5, 0),
    Interval::new(13, -1),
    Interval::new(13, 0),
    Interval::new(7, -1),
    Interval::new(7, 0),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn check(symbol: &str, notes: &[u8]) -> Vec<String> {
        check_notes(&symbol.parse().unwrap(), notes).problems
    }

    #[test]
    fn checks_notes_against_the_chord() {
        // C7 rootless A (E A Bb D) fits C7, C9 and C13.
        for s in ["C7", "C9", "C13"] {
            assert_eq!(check(s, &[52, 57, 58, 62]), Vec::<String>::new(), "{s}");
        }
        // …but not C7#9 (natural 9 written as #9) or Cmaj7 (Bb; its 13, A, is fine).
        assert_eq!(
            check("C7#9", &[52, 57, 58, 62]),
            ["has D, which C7#9 doesn’t allow"]
        );
        assert_eq!(
            check("Cmaj7", &[52, 57, 58, 62]),
            ["has Bb, which Cmaj7 doesn’t allow", "has no 7th"]
        );
        assert_eq!(check("C7/E", &[48, 52, 58]), ["doesn’t have E in the bass"]);
        assert_eq!(check("C6", &[48, 52, 55]), ["has no 6th"]);
        let c = check_notes(&"C7".parse().unwrap(), &[52, 57, 58, 62]);
        let tones: Vec<String> = c.tones.iter().map(ToString::to_string).collect();
        assert_eq!(tones, ["3", "13", "b7", "9"]);
    }
}

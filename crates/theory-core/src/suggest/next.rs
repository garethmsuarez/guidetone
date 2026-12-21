//! Suggest next chord: what usually follows a chord, by what it does where it stands.
//!
//! - A dominant 7th resolves (down a 5th, or down a half step for a tritone sub), keeps
//!   the cycle going as another dominant, or goes deceptively to the target's vi (bVI in
//!   minor).
//! - A ii goes to its V7 (`7b9` after a half-diminished ii) or the V's tritone sub.
//! - A major tonic moves to ii, vi, IV or VI7 (V7/ii); a minor tonic to iiø, iv, bVI or V7.
//! - A major chord on another degree moves to the minor iv, the #iv°7 or the key's V7.
//! - A diminished 7th resolves up a half step.
//! - Anything else: the key's I and ii.

use crate::analysis::family::Family;
use crate::analysis::key::semitones_above;
use crate::analysis::roman::RomanNumeral;
use crate::analysis::{Analysis, AnalysisChord, Function, Key, Mode};
use crate::chord::ChordSymbol;
use crate::interval::Interval;
use crate::pitch::NoteName;

use super::chord;

/// A chord to follow with, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextChord {
    pub symbol: ChordSymbol,
    /// A few words: `resolves down a 5th`.
    pub reason: &'static str,
}

/// Chords that could follow `chords[index]`, most usual first, without repeats.
/// `analysis` is [`analyze`](crate::analyze) of `chords`.
pub fn next_chords(chords: &[AnalysisChord], analysis: &Analysis, index: usize) -> Vec<NextChord> {
    let Some(current) = chords.get(index) else {
        return Vec::new();
    };
    let Some(analysed) = analysis.chords.get(index) else {
        return Vec::new();
    };
    let root = current.symbol.root;
    let key = current.key;
    let family = Family::of(&current.symbol);
    let up = |n: u8, a: i8| root.transpose(Interval::new(n, a));
    let mut out: Vec<NextChord> = Vec::new();
    let mut add = |root: NoteName, suffix: &str, reason: &'static str| {
        let symbol = chord(root, suffix);
        if !out.iter().any(|n| n.symbol == symbol) {
            out.push(NextChord { symbol, reason });
        }
    };

    if family.is_dominant() {
        let (target, reason) = if matches!(analysed.function, Function::TritoneSub { .. }) {
            (up(7, 0), "resolves down a half step")
        } else {
            (up(4, 0), "resolves down a 5th")
        };
        // Major or minor: the ii–V's target says, else the key's own chord there.
        let local = analysed.local_key;
        let minor = if local.tonic.pitch_class() == target.pitch_class() {
            local.mode == Mode::Minor
        } else {
            !RomanNumeral::target(key, target, None).upper
        };
        let home = semitones_above(key.tonic, target.pitch_class()) == 0;
        let suffix = match (home, minor) {
            (true, _) => tonic_suffix(minor),
            (false, true) => "m7",
            (false, false) => "maj7",
        };
        add(target, suffix, reason);
        add(target, "7", "keeps the cycle of dominants going");
        if minor {
            add(
                target.transpose(Interval::new(6, -1)),
                "maj7",
                "deceptive: to bVI",
            );
        } else {
            add(
                target.transpose(Interval::new(6, 0)),
                "m7",
                "deceptive: to vi",
            );
        }
        return out;
    }

    let degree = semitones_above(key.tonic, root.pitch_class());
    let is_key_tonic = degree == 0
        && match key.mode {
            Mode::Major => family.is_stable_major(),
            Mode::Minor => family.is_stable_minor(),
        };
    match family {
        _ if is_key_tonic && key.mode == Mode::Major => {
            add(up(2, 0), "m7", "to the ii");
            add(up(6, 0), "m7", "to the vi");
            add(up(4, 0), "maj7", "to the IV");
            add(up(6, 0), "7", "V7/ii, heading for the ii");
        }
        _ if is_key_tonic => {
            add(up(2, 0), "m7b5", "to the iiø");
            add(up(4, 0), "m7", "to the iv");
            add(up(6, -1), "maj7", "to the bVI");
            add(up(5, 0), "7b9", "to the V7");
        }
        Family::Minor7 | Family::Minor6 | Family::Minor | Family::HalfDim => {
            let suffix = if family == Family::HalfDim {
                "7b9"
            } else {
                "7"
            };
            add(up(4, 0), suffix, "the ii's V7");
            add(up(8, -1), "7", "tritone sub of the ii's V7");
        }
        Family::Major | Family::Major6 | Family::Maj7 => {
            add(root, "m6", "minor iv, borrowed");
            add(up(1, 1), "dim7", "passing up a half step");
            add(
                key.tonic.transpose(Interval::new(5, 0)),
                "7",
                "on to the key's V7",
            );
        }
        Family::Dim | Family::Dim7 => {
            add(up(2, -1), "m7", "resolves up a half step");
            add(up(2, -1), "maj7", "resolves up a half step");
        }
        _ => {}
    }
    home(&mut add, key);
    out
}

/// The key's own I and ii, as a fallback.
fn home(add: &mut impl FnMut(NoteName, &str, &'static str), key: Key) {
    let minor = key.mode == Mode::Minor;
    add(key.tonic, tonic_suffix(minor), "home: the I");
    add(
        key.tonic.transpose(Interval::new(2, 0)),
        if minor { "m7b5" } else { "m7" },
        "the key's ii",
    );
}

fn tonic_suffix(minor: bool) -> &'static str {
    if minor { "m6" } else { "maj7" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::analyze;
    use crate::suggest::test_support::passage;

    /// What could follow the last chord of `progression`, as `symbol (reason)`.
    fn next(key: &str, progression: &str) -> Vec<String> {
        let chords = passage(key, progression);
        let analysis = analyze(&chords, false);
        next_chords(&chords, &analysis, chords.len() - 1)
            .into_iter()
            .map(|n| n.symbol.to_string())
            .collect()
    }

    #[test]
    fn a_v7_resolves() {
        assert_eq!(next("C", "Dm7 G7"), ["Cmaj7", "C7", "Am7"]);
        assert_eq!(next("G minor", "Am7b5 D7b9"), ["Gm6", "G7", "Ebmaj7"]);
        // A secondary dominant resolves to the key's chord there.
        assert_eq!(next("C", "Cmaj7 A7"), ["Dm7", "D7", "Bbmaj7"]);
        assert_eq!(next("C", "Cmaj7 D7"), ["Gmaj7", "G7", "Em7"]);
    }

    #[test]
    fn a_tritone_sub_resolves_down_a_half_step() {
        assert_eq!(next("C", "Dm7 Db7")[0], "Cmaj7");
    }

    #[test]
    fn a_ii_goes_to_its_v() {
        assert_eq!(next("C", "Cmaj7 Dm7")[..2], ["G7", "Db7"]);
        assert_eq!(next("C", "Cmaj7 Bm7b5")[0], "E7b9");
    }

    #[test]
    fn tonics_move_away() {
        assert_eq!(next("C", "Cmaj7"), ["Dm7", "Am7", "Fmaj7", "A7", "Cmaj7"]);
        assert_eq!(
            next("A minor", "Am6"),
            ["Bm7b5", "Dm7", "Fmaj7", "E7b9", "Am6"]
        );
    }

    #[test]
    fn other_major_chords_and_diminished() {
        assert_eq!(next("C", "Fmaj7")[..3], ["Fm6", "F#dim7", "G7"]);
        assert_eq!(next("C", "C#dim7")[..2], ["Dm7", "Dmaj7"]);
    }

    #[test]
    fn falls_back_to_the_key() {
        assert_eq!(next("Eb", "E5"), ["Ebmaj7", "Fm7"]);
        assert!(next_chords(&[], &analyze(&[], false), 0).is_empty());
    }
}

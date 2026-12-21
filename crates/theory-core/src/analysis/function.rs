//! What each chord does in its key.

use super::AnalysisChord;
use super::family::Family;
use super::key::{Mode, semitones_above};
use super::roman::{Diatonic, RomanNumeral, degree_function, diatonic, is_target_root};
use super::units::{DominantRun, IiVUnit, Resolution, UnitKind, next_index};
use crate::interval::Interval;

/// A chord's harmonic function.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Function {
    /// I, iii, vi in major; i, bIII in minor; also I7 in a blues.
    Tonic,
    /// ii, IV in major; iiø, iv, bVI in minor.
    Predominant,
    /// V, vii; or a V7 heading home.
    Dominant,
    /// A dominant 7th pointing at another chord of the key: `A7` in C is `V7/ii`. Labelled
    /// by where it goes, or else by the chord a 5th below.
    SecondaryDominant { target: RomanNumeral },
    /// A dominant 7th a half step above where it goes: `Db7` to `C` is `subV7/I`.
    TritoneSub { target: RomanNumeral },
    /// bVII7 into the major tonic.
    BackdoorDominant,
    /// The ii of a ii–V into another chord of the key, when the key doesn't have it:
    /// `Gm7` in `Gm7 C7 Fmaj7` in C is `ii7/IV`.
    RelatedII { target: RomanNumeral },
    /// A chord a ii–V or V resolves to that the key doesn't have (`Fmaj7` in Bb).
    Tonicized,
    /// A diminished chord moving by half step.
    PassingDiminished,
    /// From the parallel key: iv, bVImaj7, bVII7 in major; IV, I in minor.
    Borrowed,
    /// Chromatic: none of the above.
    Unknown,
}

impl From<Diatonic> for Function {
    fn from(d: Diatonic) -> Self {
        match d {
            Diatonic::Tonic => Function::Tonic,
            Diatonic::Predominant => Function::Predominant,
            Diatonic::Dominant => Function::Dominant,
        }
    }
}

/// The function of each chord. Dominant 7ths are judged by where their run goes; the rest
/// in this order: diatonic, passing diminished, the ii of a ii–V into another key chord,
/// borrowed from the parallel key, tonicized, unknown.
pub(crate) fn functions(
    chords: &[AnalysisChord],
    families: &[Family],
    runs: &[DominantRun],
    units: &[IiVUnit],
    looped: bool,
) -> Vec<Function> {
    (0..chords.len())
        .map(|i| match runs.iter().find(|r| r.contains(i)) {
            Some(run) => dominant_function(chords, families, run, i),
            None => other_function(chords, families, units, looped, i),
        })
        .collect()
}

fn dominant_function(
    chords: &[AnalysisChord],
    families: &[Family],
    run: &DominantRun,
    i: usize,
) -> Function {
    let chord = &chords[i];
    let key = chord.key;
    let target = |j: usize| RomanNumeral::target(key, chords[j].symbol.root, Some(families[j]));
    match run.resolution {
        Resolution::Fifth(j) => {
            let target = target(j);
            if target.is_tonic() {
                Function::Dominant
            } else {
                Function::SecondaryDominant { target }
            }
        }
        Resolution::HalfStep(j) => Function::TritoneSub { target: target(j) },
        Resolution::Backdoor(_) => Function::BackdoorDominant,
        Resolution::None => {
            let s = semitones_above(key.tonic, chord.symbol.root.pitch_class());
            let fifth_below = chord.symbol.root.transpose(Interval::new(4, 0));
            match s {
                7 => Function::Dominant,
                1 => Function::TritoneSub {
                    target: RomanNumeral::target(key, key.tonic, None),
                },
                10 if key.mode == Mode::Major => Function::Borrowed,
                0 => Function::Tonic,
                _ if is_target_root(key, fifth_below) => Function::SecondaryDominant {
                    target: RomanNumeral::target(key, fifth_below, None),
                },
                _ => degree_function(key.mode, s).map_or(Function::Unknown, Function::from),
            }
        }
    }
}

fn other_function(
    chords: &[AnalysisChord],
    families: &[Family],
    units: &[IiVUnit],
    looped: bool,
    i: usize,
) -> Function {
    let chord = &chords[i];
    let family = families[i];
    let key = chord.key;
    let s = semitones_above(key.tonic, chord.symbol.root.pitch_class());

    if let Some(d) = diatonic(key.mode, s, family) {
        return d.into();
    }
    if family.is_diminished() {
        let from_below = i.checked_sub(1).is_some_and(|p| {
            semitones_above(chords[p].symbol.root, chord.symbol.root.pitch_class()) == 1
        });
        let to_neighbour = next_index(chords.len(), i, looped).is_some_and(|j| {
            matches!(
                semitones_above(chord.symbol.root, chords[j].symbol.root.pitch_class()),
                1 | 11
            )
        });
        if from_below || to_neighbour {
            return Function::PassingDiminished;
        }
    }
    let not_home = |u: &IiVUnit| u.target.tonic.pitch_class() != key.tonic.pitch_class();
    if let Some(unit) = units
        .iter()
        .find(|u| u.ii == Some(i) && u.kind != UnitKind::Backdoor && not_home(u))
    {
        let family = match unit.target.mode {
            Mode::Major => Family::Major,
            Mode::Minor => Family::Minor,
        };
        return Function::RelatedII {
            target: RomanNumeral::target(key, unit.target.tonic, Some(family)),
        };
    }
    let parallel = match key.mode {
        Mode::Major => Mode::Minor,
        Mode::Minor => Mode::Major,
    };
    if diatonic(parallel, s, family).is_some() {
        return Function::Borrowed;
    }
    if units.iter().any(|u| u.i == Some(i) && not_home(u)) {
        return Function::Tonicized;
    }
    Function::Unknown
}

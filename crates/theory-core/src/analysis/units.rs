//! ii–V(–I) units, and where each run of dominant 7ths goes.

use super::AnalysisChord;
use super::family::Family;
use super::key::{Key, Mode, semitones_above};
use super::roman::is_target_root;
use crate::interval::Interval;

/// How the V of a unit leads to its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnitKind {
    /// V a 4th below the target: `Dm7 G7 Cmaj7`.
    Standard,
    /// The V a half step above the target (`Dm7 Db7 Cmaj7`); the ii is the usual one.
    TritoneSub,
    /// bVII7 into a major tonic, with iv as its ii: `Fm7 Bb7 Cmaj7`.
    Backdoor,
}

/// A ii–V, V–I or ii–V–I, by index into the analysed chords. There is always a V and at
/// least one of the other two.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IiVUnit {
    pub kind: UnitKind,
    pub ii: Option<usize>,
    /// The V: one chord, or a run of dominants on the same root (`Bb13sus4 Bb7#9`).
    pub v: Vec<usize>,
    /// The chord it resolves to. `None` for a ii–V that goes elsewhere; the target is then
    /// the expected one, and the unit only counts when that is a diatonic chord.
    pub i: Option<usize>,
    /// The key the unit points at: `F minor` for `Gø7 C7b9 Fm7`.
    pub target: Key,
}

/// Where a run of dominants goes next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Resolution {
    /// Down a 5th, to the chord at this index.
    Fifth(usize),
    /// Down a half step (tritone substitute).
    HalfStep(usize),
    /// Up a whole step to the major tonic (bVII7 to I).
    Backdoor(usize),
    None,
}

/// Dominant 7ths in a row on the same root, treated as one V.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DominantRun {
    pub start: usize,
    pub end: usize,
    pub resolution: Resolution,
}

impl DominantRun {
    pub fn contains(&self, index: usize) -> bool {
        (self.start..=self.end).contains(&index)
    }
}

/// The index after `index`, wrapping to the start when the passage loops.
pub(crate) fn next_index(len: usize, index: usize, looped: bool) -> Option<usize> {
    if index + 1 < len {
        Some(index + 1)
    } else if looped && len > 1 {
        Some(0)
    } else {
        None
    }
}

fn step(from: &AnalysisChord, to: &AnalysisChord) -> u8 {
    semitones_above(from.symbol.root, to.symbol.root.pitch_class())
}

pub(crate) fn dominant_runs(
    chords: &[AnalysisChord],
    families: &[Family],
    looped: bool,
) -> Vec<DominantRun> {
    let mut runs = Vec::new();
    let mut start = 0;
    while start < chords.len() {
        if !families[start].is_dominant() {
            start += 1;
            continue;
        }
        let mut end = start;
        while end + 1 < chords.len()
            && families[end + 1].is_dominant()
            && step(&chords[start], &chords[end + 1]) == 0
        {
            end += 1;
        }
        let next = next_index(chords.len(), end, looped).filter(|&j| j < start || j > end);
        let resolution = match next {
            Some(j) => {
                let v = &chords[start];
                let to = &chords[j];
                match step(v, to) {
                    5 => Resolution::Fifth(j),
                    11 => Resolution::HalfStep(j),
                    2 if families[j].is_stable_major()
                        && to.symbol.root.pitch_class() == v.key.tonic.pitch_class() =>
                    {
                        Resolution::Backdoor(j)
                    }
                    _ => Resolution::None,
                }
            }
            None => Resolution::None,
        };
        runs.push(DominantRun {
            start,
            end,
            resolution,
        });
        start = end + 1;
    }
    runs
}

pub(crate) fn find_units(
    chords: &[AnalysisChord],
    families: &[Family],
    runs: &[DominantRun],
) -> Vec<IiVUnit> {
    let mut units = Vec::new();
    for run in runs {
        let v: Vec<usize> = (run.start..=run.end).collect();
        let v_chord = &chords[run.start];
        let ii = run
            .start
            .checked_sub(1)
            .filter(|&p| families[p].is_ii() && !runs.iter().any(|r| r.contains(p)));
        // The ii's root above the target: a whole step (ii), or a 4th (iv, backdoor).
        let ii_for = |target: Key, above: u8| {
            ii.filter(|&p| {
                semitones_above(target.tonic, chords[p].symbol.root.pitch_class()) == above
            })
        };
        let resolved = |j: usize| {
            let mode = if families[j].is_minor() {
                Mode::Minor
            } else {
                Mode::Major
            };
            Key::new(chords[j].symbol.root, mode)
        };
        let unit = match run.resolution {
            Resolution::Fifth(j) | Resolution::HalfStep(j) => {
                let target = resolved(j);
                Some(IiVUnit {
                    kind: if matches!(run.resolution, Resolution::Fifth(_)) {
                        UnitKind::Standard
                    } else {
                        UnitKind::TritoneSub
                    },
                    ii: ii_for(target, 2),
                    v,
                    i: Some(j),
                    target,
                })
            }
            Resolution::Backdoor(j) => {
                let target = resolved(j);
                Some(IiVUnit {
                    kind: UnitKind::Backdoor,
                    ii: ii_for(target, 5),
                    v,
                    i: Some(j),
                    target,
                })
            }
            Resolution::None => ii.and_then(|p| {
                let kind = match step(&chords[p], v_chord) {
                    5 => UnitKind::Standard,
                    11 => UnitKind::TritoneSub,
                    _ => return None,
                };
                let mode = if families[p] == Family::HalfDim {
                    Mode::Minor
                } else {
                    Mode::Major
                };
                // A major 2nd below the ii, spelled from it.
                let tonic = chords[p].symbol.root.transpose(Interval::new(7, -1));
                let target = Key::new(tonic, mode);
                is_target_root(v_chord.key, tonic).then_some(IiVUnit {
                    kind,
                    ii: Some(p),
                    v,
                    i: None,
                    target,
                })
            }),
        };
        units.extend(unit);
    }
    units
}

//! Chromatic approach: slide into a chord from the same kind of chord a half step above,
//! in the second half of the chord before (`Cmaj7 Ebm7 Dm7`).

use crate::analysis::family::Family;
use crate::interval::Interval;
use crate::suggest::{Context, Edit, Rule, Suggestion, chord, split};

pub struct ChromaticApproach;

impl Rule for ChromaticApproach {
    fn id(&self) -> &'static str {
        "chromatic_approach"
    }

    fn name(&self) -> &'static str {
        "Chromatic approach"
    }

    fn description(&self) -> &'static str {
        "Slide into a chord from the same kind of chord a half step above, taking the second \
         half of the chord before."
    }

    fn apply(&self, cx: &Context<'_>) -> Vec<Suggestion> {
        let mut out = Vec::new();
        for target in cx.selected() {
            let Some(before) = cx.previous(target) else {
                continue;
            };
            let to = cx.symbol(target);
            let suffix = match cx.family(target) {
                Family::Major => "",
                Family::Major6 => "6",
                Family::Maj7 => "maj7",
                Family::Dominant | Family::DominantSus => "7",
                Family::Minor => "m",
                Family::Minor6 => "m6",
                Family::Minor7 | Family::MinorMaj7 => "m7",
                Family::HalfDim => "m7b5",
                _ => continue,
            };
            let approach = chord(to.root.transpose(Interval::new(2, -1)), suffix);
            let from = cx.symbol(before);
            if from.root.pitch_class() == approach.root.pitch_class() {
                continue;
            }
            let Some(chords) = split(from.clone(), approach.clone(), cx.beats(before)) else {
                continue;
            };
            out.push(Suggestion {
                rule: self.id(),
                title: format!("{approach} into {to}"),
                edits: vec![Edit {
                    index: before,
                    chords,
                }],
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::suggest::test_support::{results, titles};

    #[test]
    fn from_a_half_step_above() {
        assert_eq!(
            results(&ChromaticApproach, "C", "Cmaj7 Dm7 G7", 1..2),
            ["Cmaj7(2) Ebm7(2) Dm7 G7"]
        );
        assert_eq!(
            titles(&ChromaticApproach, "C", "Cmaj7 Dm7 G7", 1..2),
            ["Ebm7 into Dm7"]
        );
        assert_eq!(
            results(&ChromaticApproach, "C", "Dm7 G7 Cmaj7", 2..3),
            ["Dm7 G7(2) Dbmaj7(2) Cmaj7"]
        );
    }

    #[test]
    fn matches_the_target() {
        assert_eq!(
            results(&ChromaticApproach, "G minor", "Gm7 Am7b5", 1..2),
            ["Gm7(2) Bbm7b5(2) Am7b5"]
        );
        assert_eq!(
            results(&ChromaticApproach, "C", "Dm7 G7", 1..2),
            ["Dm7(2) Ab7(2) G7"]
        );
        assert_eq!(
            results(&ChromaticApproach, "G minor", "D7 Gm6", 1..2),
            ["D7(2) Abm6(2) Gm6"]
        );
    }

    #[test]
    fn not_when_already_approached_or_at_the_start() {
        assert!(results(&ChromaticApproach, "C", "Dm7 Db7 Cmaj7", 2..3).is_empty());
        assert!(results(&ChromaticApproach, "C", "Dm7 G7", 0..1).is_empty());
        assert!(results(&ChromaticApproach, "C", "Cdim7 Ddim7", 1..2).is_empty());
    }
}

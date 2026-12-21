//! Diminished passing chord: between two chords whose roots are a whole step apart, a
//! diminished 7th on the half step between, in the second half of the first chord
//! (`Cmaj7 C#dim7 Dm7`, `Em7 Ebdim7 Dm7`).

use crate::analysis::key::semitones_above;
use crate::interval::Interval;
use crate::suggest::{Context, Edit, Rule, Suggestion, chord, split};

pub struct PassingDiminished;

impl Rule for PassingDiminished {
    fn id(&self) -> &'static str {
        "passing_diminished"
    }

    fn name(&self) -> &'static str {
        "Diminished passing chord"
    }

    fn description(&self) -> &'static str {
        "Fill a whole step between two roots with a diminished 7th on the half step, taking \
         the second half of the first chord."
    }

    fn apply(&self, cx: &Context<'_>) -> Vec<Suggestion> {
        let mut out = Vec::new();
        for i in cx.selected() {
            let Some(j) = cx.next(i) else { continue };
            if cx.family(i).is_diminished() {
                continue;
            }
            let (from, to) = (cx.symbol(i), cx.symbol(j));
            let passing_root = match semitones_above(from.root, to.root.pitch_class()) {
                2 => from.root.transpose(Interval::new(1, 1)),
                10 => to.root.transpose(Interval::new(2, -1)),
                _ => continue,
            };
            let passing = chord(passing_root, "dim7");
            let Some(chords) = split(from.clone(), passing.clone(), cx.beats(i)) else {
                continue;
            };
            out.push(Suggestion {
                rule: self.id(),
                title: format!("{passing} between {from} and {to}"),
                edits: vec![Edit { index: i, chords }],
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
    fn rising() {
        assert_eq!(
            results(&PassingDiminished, "C", "Cmaj7 Dm7 G7", 0..1),
            ["Cmaj7(2) C#dim7(2) Dm7 G7"]
        );
        assert_eq!(
            titles(&PassingDiminished, "C", "Cmaj7 Dm7 G7", 0..1),
            ["C#dim7 between Cmaj7 and Dm7"]
        );
        // The blues IV7 to #iv°7.
        assert_eq!(
            results(&PassingDiminished, "F", "Bb7 C7", 0..1),
            ["Bb7(2) Bdim7(2) C7"]
        );
    }

    #[test]
    fn falling() {
        assert_eq!(
            results(&PassingDiminished, "C", "Em7 Dm7 G7", 0..1),
            ["Em7(2) Ebdim7(2) Dm7 G7"]
        );
    }

    #[test]
    fn only_a_whole_step_and_enough_beats() {
        assert!(results(&PassingDiminished, "C", "Dm7 G7 Cmaj7", 0..2).is_empty());
        assert!(results(&PassingDiminished, "C", "Cmaj7(1) Dm7", 0..1).is_empty());
        assert!(results(&PassingDiminished, "C", "Cmaj7 Dm7", 1..2).is_empty());
    }
}

//! Related ii insertion: put a dominant's ii in front of it, in the first half of its
//! beats (`G7` → `Dm7 G7`). Half-diminished when the dominant heads to a minor chord.

use super::{has_ii, ii_suffix};
use crate::analysis::Mode;
use crate::interval::Interval;
use crate::suggest::{Context, Edit, Rule, Suggestion, chord, split};

pub struct RelatedIi;

impl Rule for RelatedIi {
    fn id(&self) -> &'static str {
        "related_ii"
    }

    fn name(&self) -> &'static str {
        "Related ii"
    }

    fn description(&self) -> &'static str {
        "Precede a dominant 7th with its ii (m7, or m7b5 before a minor target), sharing the \
         dominant's beats."
    }

    fn apply(&self, cx: &Context<'_>) -> Vec<Suggestion> {
        let mut out = Vec::new();
        for v in cx.selected() {
            if !cx.family(v).is_dominant() || has_ii(cx, v) {
                continue;
            }
            let original = cx.symbol(v);
            let minor = cx.analysis.chords[v].local_key.mode == Mode::Minor;
            let ii = chord(
                original.root.transpose(Interval::new(5, 0)),
                ii_suffix(minor),
            );
            let Some(chords) = split(ii.clone(), original.clone(), cx.beats(v)) else {
                continue;
            };
            out.push(Suggestion {
                rule: self.id(),
                title: format!("{ii} before {original}"),
                edits: vec![Edit { index: v, chords }],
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
    fn inserts_the_ii() {
        assert_eq!(
            results(&RelatedIi, "C", "Cmaj7 G7 Cmaj7", 1..2),
            ["Cmaj7 Dm7(2) G7(2) Cmaj7"]
        );
        assert_eq!(
            titles(&RelatedIi, "C", "Cmaj7 G7 Cmaj7", 1..2),
            ["Dm7 before G7"]
        );
    }

    #[test]
    fn half_diminished_before_a_minor_target() {
        assert_eq!(
            results(&RelatedIi, "C", "Cmaj7 E7b9 Am7", 1..2),
            ["Cmaj7 Bm7b5(2) E7b9(2) Am7"]
        );
    }

    #[test]
    fn a_chain_of_dominants() {
        // The bridge of rhythm changes: every dominant can take its ii.
        assert_eq!(
            results(&RelatedIi, "Bb", "D7 G7 C7 F7", 0..4),
            [
                "Am7(2) D7(2) G7 C7 F7",
                "D7 Dm7(2) G7(2) C7 F7",
                "D7 G7 Gm7(2) C7(2) F7",
                "D7 G7 C7 Cm7(2) F7(2)",
            ]
        );
    }

    #[test]
    fn not_when_the_ii_is_there_or_beats_are_short() {
        assert!(results(&RelatedIi, "C", "Dm7 G7 Cmaj7", 1..2).is_empty());
        assert!(results(&RelatedIi, "C", "Cmaj7 G7(1) Cmaj7", 1..2).is_empty());
        assert!(results(&RelatedIi, "C", "Cmaj7 Am7 Cmaj7", 1..2).is_empty());
    }

    #[test]
    fn odd_beats_favour_the_ii() {
        assert_eq!(
            results(&RelatedIi, "C", "Cmaj7 G7(3) C", 1..2),
            ["Cmaj7 Dm7(2) G7(1) C"]
        );
    }
}

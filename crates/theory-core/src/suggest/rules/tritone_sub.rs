//! Tritone substitution: a dominant 7th for the one a tritone away (`Db7` for `G7`). Both
//! share their 3rd and 7th, and the sub resolves down a half step to the same target.

use super::has_ii;
use crate::interval::Interval;
use crate::suggest::{Context, Rule, Suggestion, chord, swap};

pub struct TritoneSub;

impl Rule for TritoneSub {
    fn id(&self) -> &'static str {
        "tritone_sub"
    }

    fn name(&self) -> &'static str {
        "Tritone substitution"
    }

    fn description(&self) -> &'static str {
        "Swap a dominant 7th for the one a tritone away: same 3rd and 7th, and the bass \
         falls a half step into the target."
    }

    fn apply(&self, cx: &Context<'_>) -> Vec<Suggestion> {
        let mut out = Vec::new();
        for v in cx.selected() {
            if !cx.family(v).is_dominant() {
                continue;
            }
            let original = cx.symbol(v);
            let sub_root = original.root.transpose(Interval::new(5, -1));
            let sub = chord(sub_root, "7");
            out.push(Suggestion {
                rule: self.id(),
                title: format!("{sub} for {original}"),
                edits: vec![swap(cx, v, sub.clone())],
            });
            // With its own ii: `Abm7 Db7` for `Dm7 G7`.
            if has_ii(cx, v) {
                let ii = v - 1;
                let sub_ii = chord(sub_root.transpose(Interval::new(5, 0)), "m7");
                out.push(Suggestion {
                    rule: self.id(),
                    title: format!("{sub_ii} {sub} for {} {original}", cx.symbol(ii)),
                    edits: vec![swap(cx, ii, sub_ii), swap(cx, v, sub)],
                });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::suggest::test_support::{results, titles};

    #[test]
    fn subs_the_v() {
        assert_eq!(
            results(&TritoneSub, "C", "Dm7 G7 Cmaj7", 1..2),
            ["Dm7 Db7 Cmaj7", "Abm7 Db7 Cmaj7"]
        );
        assert_eq!(
            titles(&TritoneSub, "C", "Dm7 G7 Cmaj7", 1..2),
            ["Db7 for G7", "Abm7 Db7 for Dm7 G7"]
        );
    }

    #[test]
    fn secondary_dominants_too() {
        assert_eq!(
            results(&TritoneSub, "C", "Cmaj7 A7 Dm7", 1..2),
            ["Cmaj7 Eb7 Dm7"]
        );
    }

    #[test]
    fn spells_roots_the_usual_way() {
        assert_eq!(results(&TritoneSub, "Bb", "F7 Bbmaj7", 0..1), ["B7 Bbmaj7"]);
        assert_eq!(results(&TritoneSub, "F", "C7 F6", 0..1), ["Gb7 F6"]);
        assert_eq!(results(&TritoneSub, "A", "E7 A6", 0..1), ["Bb7 A6"]);
    }

    #[test]
    fn keeps_beats_and_leaves_other_chords() {
        assert_eq!(
            results(&TritoneSub, "C", "Dm7(2) G7b9(2) Cmaj7", 1..2),
            ["Dm7(2) Db7(2) Cmaj7", "Abm7(2) Db7(2) Cmaj7"]
        );
        assert!(results(&TritoneSub, "C", "Dm7 G7 Cmaj7", 0..1).is_empty());
        assert!(results(&TritoneSub, "C", "Dm7 G7 Cmaj7", 2..3).is_empty());
    }
}

//! Coltrane changes (advanced): a ii–V–I into a major chord held for two chords becomes a
//! cycle of major 3rds, each key reached by its V
//! (`| Dm7 Eb7 | Abmaj7 B7 | Emaj7 G7 | Cmaj7 |` for `| Dm7 | G7 | Cmaj7 | Cmaj7 |`).

use super::selected_major_cadences;
use crate::interval::Interval;
use crate::suggest::{Context, Edit, Rule, Suggestion, chord, split};

pub struct Coltrane;

impl Rule for Coltrane {
    fn id(&self) -> &'static str {
        "coltrane"
    }

    fn name(&self) -> &'static str {
        "Coltrane changes"
    }

    fn description(&self) -> &'static str {
        "Turn a ii–V–I with a held I into a cycle of major 3rds: each of the three keys is \
         reached by its own V7."
    }

    fn advanced(&self) -> bool {
        true
    }

    fn apply(&self, cx: &Context<'_>) -> Vec<Suggestion> {
        let mut out = Vec::new();
        for (unit, i) in selected_major_cadences(cx) {
            let (Some(ii), [v]) = (unit.ii, unit.v.as_slice()) else {
                continue;
            };
            let Some(held) = cx.next(i) else { continue };
            let tonic = cx.symbol(i).root;
            if cx.symbol(held).root.pitch_class() != tonic.pitch_class()
                || !cx.family(held).is_stable_major()
            {
                continue;
            }
            let at = |number, alteration, suffix| {
                chord(tonic.transpose(Interval::new(number, alteration)), suffix)
            };
            let pairs = [
                (ii, cx.symbol(ii).clone(), at(3, -1, "7")),
                (*v, at(6, -1, "maj7"), at(7, 0, "7")),
                (i, at(3, 0, "maj7"), at(5, 0, "7")),
            ];
            let edits: Option<Vec<Edit>> = pairs
                .into_iter()
                .map(|(index, a, b)| {
                    Some(Edit {
                        index,
                        chords: split(a, b, cx.beats(index))?,
                    })
                })
                .collect();
            let Some(edits) = edits else { continue };
            out.push(Suggestion {
                rule: self.id(),
                title: format!("Coltrane changes into {}", cx.symbol(held)),
                edits,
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
    fn major_thirds_cycle() {
        assert_eq!(
            results(&Coltrane, "C", "Dm7 G7 Cmaj7 Cmaj7", 1..2),
            ["Dm7(2) Eb7(2) Abmaj7(2) B7(2) Emaj7(2) G7(2) Cmaj7"]
        );
        assert_eq!(
            titles(&Coltrane, "C", "Dm7 G7 Cmaj7 Cmaj7", 0..1),
            ["Coltrane changes into Cmaj7"]
        );
    }

    #[test]
    fn in_a_flat_key() {
        assert_eq!(
            results(&Coltrane, "Bb", "Cm7 F7 Bbmaj7 Bb6", 0..1),
            ["Cm7(2) Db7(2) Gbmaj7(2) A7(2) Dmaj7(2) F7(2) Bb6"]
        );
    }

    #[test]
    fn needs_the_whole_cadence_and_a_held_i() {
        assert!(results(&Coltrane, "C", "Dm7 G7 Cmaj7", 0..3).is_empty());
        assert!(results(&Coltrane, "C", "G7 Cmaj7 Cmaj7", 0..3).is_empty());
        assert!(results(&Coltrane, "C", "Dm7 G7 Cmaj7 Am7", 0..3).is_empty());
        assert!(results(&Coltrane, "C", "Dm7 G7(1) Cmaj7 Cmaj7", 0..3).is_empty());
        assert!(results(&Coltrane, "C minor", "Dm7b5 G7 Cm6 Cm6", 0..3).is_empty());
    }
}

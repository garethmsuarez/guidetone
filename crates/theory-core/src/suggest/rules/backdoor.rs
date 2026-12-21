//! Backdoor ii–V: reach a major chord through iv7–bVII7 instead of ii–V (`Fm7 Bb7` for
//! `Dm7 G7` into `Cmaj7`). Borrowed from the parallel minor.

use super::selected_major_cadences;
use crate::interval::Interval;
use crate::suggest::{Context, Edit, Rule, Suggestion, chord, split, swap};

pub struct Backdoor;

impl Rule for Backdoor {
    fn id(&self) -> &'static str {
        "backdoor"
    }

    fn name(&self) -> &'static str {
        "Backdoor ii–V"
    }

    fn description(&self) -> &'static str {
        "Approach a major chord from iv7 and bVII7, borrowed from the parallel minor, \
         instead of its ii–V."
    }

    fn apply(&self, cx: &Context<'_>) -> Vec<Suggestion> {
        let mut out = Vec::new();
        for (unit, i) in selected_major_cadences(cx) {
            let tonic = cx.symbol(i).root;
            let iv = chord(tonic.transpose(Interval::new(4, 0)), "m7");
            let bvii = chord(tonic.transpose(Interval::new(7, -1)), "7");
            let mut edits: Vec<Edit> = Vec::new();
            let mut was: Vec<String> = Vec::new();
            match unit.ii {
                Some(ii) => {
                    edits.push(swap(cx, ii, iv.clone()));
                    was.push(cx.symbol(ii).to_string());
                    for &v in &unit.v {
                        edits.push(swap(cx, v, bvii.clone()));
                    }
                }
                None if unit.v.len() == 1 => {
                    let v = unit.v[0];
                    let Some(chords) = split(iv.clone(), bvii.clone(), cx.beats(v)) else {
                        continue;
                    };
                    edits.push(Edit { index: v, chords });
                }
                None => {
                    for &v in &unit.v {
                        edits.push(swap(cx, v, bvii.clone()));
                    }
                }
            }
            was.push(cx.symbol(unit.v[0]).to_string());
            let new = if unit.ii.is_some() || unit.v.len() == 1 {
                format!("{iv} {bvii}")
            } else {
                bvii.to_string()
            };
            out.push(Suggestion {
                rule: self.id(),
                title: format!("{new} for {}", was.join(" ")),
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
    fn replaces_the_ii_v() {
        assert_eq!(
            results(&Backdoor, "C", "Dm7 G7 Cmaj7", 0..1),
            ["Fm7 Bb7 Cmaj7"]
        );
        assert_eq!(
            titles(&Backdoor, "C", "Dm7 G7 Cmaj7", 2..3),
            ["Fm7 Bb7 for Dm7 G7"]
        );
    }

    #[test]
    fn a_lone_v_shares_its_beats() {
        assert_eq!(
            results(&Backdoor, "Eb", "Ebmaj7 Bb7 Ebmaj7", 1..2),
            ["Ebmaj7 Abm7(2) Db7(2) Ebmaj7"]
        );
    }

    #[test]
    fn into_secondary_targets_too() {
        assert_eq!(
            results(&Backdoor, "C", "Gm7 C7 Fmaj7", 1..2),
            ["Bbm7 Eb7 Fmaj7"]
        );
    }

    #[test]
    fn a_run_of_dominants_all_change() {
        assert_eq!(
            results(&Backdoor, "Eb", "Fm9 Bb13sus4(2) Bb7#9(2) Ebmaj7", 1..2),
            ["Abm7 Db7(2) Db7(2) Ebmaj7"]
        );
    }

    #[test]
    fn not_into_minor_or_unresolved() {
        assert!(results(&Backdoor, "G minor", "Am7b5 D7b9 Gm6", 0..3).is_empty());
        assert!(results(&Backdoor, "C", "Dm7 G7 Em7", 0..2).is_empty());
        assert!(results(&Backdoor, "C", "Dm7 Db7 Cmaj7", 0..3).is_empty());
    }
}

//! Available extensions by function: the tensions a chord can take where it stands.
//! Dominants heading to a major chord take 9, 13, #11; to a minor chord b9, b13, alt.
//! Major chords take 9, 6/9, #11; minor 7ths 9 and 11; minor tonics 6, 6/9 and maj7.

use crate::analysis::Mode;
use crate::analysis::family::Family;
use crate::chord::ChordSymbol;
use crate::suggest::{Context, Rule, Suggestion, swap};

pub struct Extensions;

impl Rule for Extensions {
    fn id(&self) -> &'static str {
        "extensions"
    }

    fn name(&self) -> &'static str {
        "Extensions"
    }

    fn description(&self) -> &'static str {
        "Add the tensions the chord's function allows: 9, 13 or #11 on a dominant into a \
         major chord, b9, b13 or alt into a minor one; 9, 6/9 or #11 on a major chord; 9 or \
         11 on a minor 7th."
    }

    fn apply(&self, cx: &Context<'_>) -> Vec<Suggestion> {
        let mut out = Vec::new();
        for i in cx.selected() {
            let original = cx.symbol(i);
            let minor_target = cx.analysis.chords[i].local_key.mode == Mode::Minor;
            let suffixes: &[&str] = match cx.family(i) {
                Family::Dominant if minor_target => &["7b9", "7b9b13", "7alt"],
                Family::Dominant => &["9", "13", "7#11"],
                Family::DominantSus => &["9sus4", "13sus4"],
                Family::Major | Family::Major6 | Family::Maj7 => &["maj9", "6/9", "maj7#11"],
                Family::Minor7 => &["m9", "m11"],
                Family::Minor | Family::Minor6 | Family::MinorMaj7 => &["m6", "m6/9", "mMaj7"],
                Family::HalfDim => &["m11b5"],
                _ => &[],
            };
            for suffix in suffixes {
                let bass = original.bass.map(|b| format!("/{b}")).unwrap_or_default();
                let Ok(extended) = ChordSymbol::parse(&format!("{}{suffix}{bass}", original.root))
                else {
                    continue;
                };
                if extended.to_string() == original.to_string() {
                    continue;
                }
                out.push(Suggestion {
                    rule: self.id(),
                    title: format!("{extended} for {original}"),
                    edits: vec![swap(cx, i, extended)],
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
    fn dominants_by_where_they_go() {
        assert_eq!(
            results(&Extensions, "C", "Dm7 G7 Cmaj7", 1..2),
            ["Dm7 G9 Cmaj7", "Dm7 G13 Cmaj7", "Dm7 G7#11 Cmaj7"]
        );
        assert_eq!(
            results(&Extensions, "G minor", "Am7b5 D7 Gm6", 1..2),
            ["Am7b5 D7b9 Gm6", "Am7b5 D7b9b13 Gm6", "Am7b5 D7alt Gm6"]
        );
    }

    #[test]
    fn other_families() {
        assert_eq!(
            titles(&Extensions, "C", "Cmaj7", 0..1),
            ["Cmaj9 for Cmaj7", "C6/9 for Cmaj7", "Cmaj7#11 for Cmaj7"]
        );
        assert_eq!(
            titles(&Extensions, "C", "Dm7 G7", 0..1),
            ["Dm9 for Dm7", "Dm11 for Dm7"]
        );
        assert_eq!(
            titles(&Extensions, "C", "Cdim7", 0..1),
            Vec::<String>::new()
        );
    }

    #[test]
    fn skips_what_is_already_written_and_keeps_the_bass() {
        assert_eq!(
            titles(&Extensions, "C", "Dm7 G13 Cmaj7", 1..2),
            ["G9 for G13", "G7#11 for G13"]
        );
        assert_eq!(titles(&Extensions, "C", "C/E", 0..1)[0], "Cmaj9/E for C/E");
    }
}

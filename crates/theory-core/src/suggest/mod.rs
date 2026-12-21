//! Suggestions: small, separately testable rules that offer reharmonizations of a selection.
//!
//! Every rule sees the same [`Context`]: an analysed passage in playing order and the
//! selected chords. A [`Suggestion`] is a set of [`Edit`]s, each replacing one chord with
//! one or more chords that fill exactly its beats, so bar lines never move (`G7` becomes
//! `Dm7(2) G7(2)`). [`rules`] lists them all; [`suggest`] runs every one that applies.

mod next;
mod rules;

#[cfg(test)]
mod test_support;

use std::ops::Range;

use crate::analysis::family::Family;
use crate::analysis::{Analysis, AnalysisChord};
use crate::chord::ChordSymbol;
use crate::pitch::{Letter, NoteName};

pub use next::{NextChord, next_chords};
pub use rules::{
    Backdoor, ChromaticApproach, Coltrane, Extensions, PassingDiminished, RelatedIi, TritoneSub,
};

/// What a rule looks at.
#[derive(Debug, Clone)]
pub struct Context<'a> {
    /// The passage, in playing order.
    pub chords: &'a [AnalysisChord],
    /// [`analyze`](crate::analyze) of `chords`.
    pub analysis: &'a Analysis,
    /// The selected chords, as indexes into `chords`.
    pub selection: Range<usize>,
    /// Whether the last chord leads back to the first.
    pub looped: bool,
}

impl Context<'_> {
    /// Indexes of the selected chords.
    pub fn selected(&self) -> Range<usize> {
        self.selection.start.min(self.chords.len())..self.selection.end.min(self.chords.len())
    }

    pub fn is_selected(&self, index: usize) -> bool {
        self.selected().contains(&index)
    }

    /// The chord after `index`, wrapping to the start when the passage loops.
    pub fn next(&self, index: usize) -> Option<usize> {
        crate::analysis::units::next_index(self.chords.len(), index, self.looped)
    }

    /// The chord before `index` (never wraps).
    pub fn previous(&self, index: usize) -> Option<usize> {
        index.checked_sub(1)
    }

    pub fn symbol(&self, index: usize) -> &ChordSymbol {
        &self.chords[index].symbol
    }

    pub fn beats(&self, index: usize) -> u32 {
        self.chords[index].beats
    }

    pub(crate) fn family(&self, index: usize) -> Family {
        Family::of(self.symbol(index))
    }
}

/// One chord of a replacement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    pub symbol: ChordSymbol,
    pub beats: u32,
}

/// Replace the chord at `index` with `chords`, whose beats add up to the original's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub index: usize,
    pub chords: Vec<Replacement>,
}

/// One way to reharmonize part of the selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    /// The id of the rule that made it.
    pub rule: &'static str,
    /// What changes, in a few words: `Db7 for G7`.
    pub title: String,
    /// Sorted by index; at most one per chord.
    pub edits: Vec<Edit>,
}

/// A reharmonization rule.
pub trait Rule: Sync {
    /// Stable id: `tritone_sub`.
    fn id(&self) -> &'static str;
    /// `Tritone substitution`.
    fn name(&self) -> &'static str;
    /// One sentence for the panel.
    fn description(&self) -> &'static str;
    /// Flagged for players who want something bolder (Coltrane changes).
    fn advanced(&self) -> bool {
        false
    }
    /// Whether the rule has anything to offer for this selection.
    fn applies(&self, cx: &Context<'_>) -> bool {
        !self.apply(cx).is_empty()
    }
    fn apply(&self, cx: &Context<'_>) -> Vec<Suggestion>;
}

/// Every rule, in the order their suggestions are listed.
pub fn rules() -> &'static [&'static dyn Rule] {
    &[
        &TritoneSub,
        &RelatedIi,
        &Backdoor,
        &PassingDiminished,
        &ChromaticApproach,
        &Extensions,
        &Coltrane,
    ]
}

/// The rule with this id.
pub fn rule(id: &str) -> Option<&'static dyn Rule> {
    rules().iter().copied().find(|r| r.id() == id)
}

/// The suggestions of every rule that applies, in [`rules`] order, without repeats.
pub fn suggest(cx: &Context<'_>) -> Vec<Suggestion> {
    let mut out: Vec<Suggestion> = Vec::new();
    for rule in rules() {
        if !rule.applies(cx) {
            continue;
        }
        for s in rule.apply(cx) {
            if !out.iter().any(|o| o.edits == s.edits) {
                out.push(s);
            }
        }
    }
    out
}

/// The usual name for a computed root: transposing can give `Cb`, `E#` or doubles, which
/// lead sheets write as `B`, `F`, …; a sharp other than F# also becomes its flat (dominant
/// roots read as flats: `Db7`, not `C#7`).
pub(crate) fn spell(note: NoteName) -> NoteName {
    use Letter::*;
    let odd = matches!(
        (note.letter, note.accidental),
        (C, -1) | (F, -1) | (E, 1) | (B, 1)
    );
    if note.accidental.abs() <= 1 && !odd {
        return note;
    }
    const NAMES: [(Letter, i8); 12] = [
        (C, 0),
        (D, -1),
        (D, 0),
        (E, -1),
        (E, 0),
        (F, 0),
        (F, 1),
        (G, 0),
        (A, -1),
        (A, 0),
        (B, -1),
        (B, 0),
    ];
    let (letter, accidental) = NAMES[usize::from(note.pitch_class().value())];
    NoteName::new(letter, accidental)
}

/// A chord on `root` (spelled with [`spell`]) with `suffix`: `chord(G, "7")` is `G7`.
///
/// # Panics
/// If the suffix doesn't make a valid symbol; rules only use fixed suffixes that do.
pub(crate) fn chord(root: NoteName, suffix: &str) -> ChordSymbol {
    let text = format!("{}{suffix}", spell(root));
    ChordSymbol::parse(&text).unwrap_or_else(|e| panic!("rule built {text:?}: {e}"))
}

/// Two chords sharing `beats`, the first getting the larger half. `None` under 2 beats.
pub(crate) fn split(
    first: ChordSymbol,
    second: ChordSymbol,
    beats: u32,
) -> Option<Vec<Replacement>> {
    (beats >= 2).then(|| {
        let a = beats.div_ceil(2);
        vec![
            Replacement {
                symbol: first,
                beats: a,
            },
            Replacement {
                symbol: second,
                beats: beats - a,
            },
        ]
    })
}

/// The chord at `index`, replaced by one chord of the same length.
pub(crate) fn swap(cx: &Context<'_>, index: usize, symbol: ChordSymbol) -> Edit {
    Edit {
        index,
        chords: vec![Replacement {
            symbol,
            beats: cx.beats(index),
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn spelling() {
        let cases = [
            ("Cb", "B"),
            ("Fb", "E"),
            ("E#", "F"),
            ("B#", "C"),
            ("Abb", "G"),
            ("F#", "F#"),
            ("Db", "Db"),
        ];
        for (input, expected) in cases {
            let note = ChordSymbol::parse(input).unwrap().root;
            assert_eq!(spell(note).to_string(), expected, "{input}");
        }
    }

    #[test]
    fn split_gives_the_first_chord_the_larger_half() {
        let c = chord(ChordSymbol::parse("C").unwrap().root, "maj7");
        let d = chord(ChordSymbol::parse("D").unwrap().root, "m7");
        let beats =
            |r: Option<Vec<Replacement>>| r.map(|v| v.iter().map(|x| x.beats).collect::<Vec<_>>());
        assert_eq!(beats(split(c.clone(), d.clone(), 4)), Some(vec![2, 2]));
        assert_eq!(beats(split(c.clone(), d.clone(), 3)), Some(vec![2, 1]));
        assert_eq!(beats(split(c, d, 1)), None);
    }

    #[test]
    fn rule_ids_are_unique() {
        let mut ids: Vec<&str> = rules().iter().map(|r| r.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), rules().len());
        assert!(rule("coltrane").is_some_and(|r| r.advanced()));
    }

    #[test]
    fn a_ii_v_i_gets_sensible_suggestions() {
        let got = suggest_all("C", "Dm7 G7 Cmaj7 Cmaj7", 1..2);
        for expected in [
            "Dm7 Db7 Cmaj7 Cmaj7",
            "Fm7 Bb7 Cmaj7 Cmaj7",
            "Dm7 G9 Cmaj7 Cmaj7",
        ] {
            assert!(got.contains(&expected.to_owned()), "{expected} in {got:#?}");
        }
    }

    fn progression() -> impl Strategy<Value = (Vec<String>, &'static str)> {
        let chord = (
            prop::sample::select(vec![
                "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
            ]),
            prop::sample::select(vec![
                "maj7", "6", "7", "m7", "m6", "m7b5", "dim7", "7sus4", "7b9", "13", "", "m",
            ]),
            1u32..=4,
        )
            .prop_map(|(r, q, b)| format!("{r}{q}({b})"));
        (
            prop::collection::vec(chord, 1..10),
            prop::sample::select(vec!["C", "Eb", "F#", "A minor", "Bb minor"]),
        )
    }

    proptest! {
        #[test]
        fn suggestions_keep_the_bars(
            (symbols, key) in progression(),
            from in 0usize..10,
            len in 1usize..4,
            looped in any::<bool>(),
        ) {
            let chords = passage(key, &symbols.join(" "));
            let analysis = crate::analysis::analyze(&chords, looped);
            let cx = Context { chords: &chords, analysis: &analysis, selection: from..from + len, looped };
            for s in suggest(&cx) {
                prop_assert!(!s.edits.is_empty(), "{}", s.title);
                prop_assert!(s.edits.windows(2).all(|w| w[0].index < w[1].index), "{}", s.title);
                for edit in &s.edits {
                    prop_assert!(edit.index < chords.len());
                    let beats: u32 = edit.chords.iter().map(|r| r.beats).sum();
                    prop_assert_eq!(beats, chords[edit.index].beats, "{}", &s.title);
                    for r in &edit.chords {
                        prop_assert!(r.beats > 0);
                        let printed = r.symbol.to_string();
                        prop_assert_eq!(ChordSymbol::parse(&printed).ok(), Some(r.symbol.clone()));
                    }
                }
            }
        }
    }
}

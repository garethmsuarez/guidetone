//! Before/after helpers for rule tests: progressions as text, results as text.

use std::ops::Range;

use super::{Context, Rule, Suggestion, suggest};
use crate::analysis::{AnalysisChord, Key, analyze};
use crate::chord::ChordSymbol;

/// `"Dm7 G7(2) Cmaj7"`: chords with 4 beats unless a `(n)` suffix says otherwise.
pub fn passage(key: &str, progression: &str) -> Vec<AnalysisChord> {
    let key = Key::parse(key).unwrap();
    progression
        .split_whitespace()
        .map(|token| {
            let (symbol, beats) = match token.strip_suffix(')').and_then(|t| t.rsplit_once('(')) {
                Some((symbol, n)) if n.chars().all(|c| c.is_ascii_digit()) => {
                    (symbol, n.parse().unwrap())
                }
                _ => (token, 4),
            };
            AnalysisChord {
                symbol: ChordSymbol::parse(symbol).unwrap_or_else(|e| panic!("{symbol}: {e}")),
                beats,
                key,
            }
        })
        .collect()
}

/// The passage with the suggestion applied, written like the input.
pub fn after(chords: &[AnalysisChord], s: &Suggestion) -> String {
    let mut out = Vec::new();
    for (i, c) in chords.iter().enumerate() {
        let replaced: Vec<(String, u32)> = match s.edits.iter().find(|e| e.index == i) {
            Some(edit) => {
                let total: u32 = edit.chords.iter().map(|r| r.beats).sum();
                assert_eq!(total, c.beats, "{}: beats of chord {i}", s.title);
                edit.chords
                    .iter()
                    .map(|r| (r.symbol.to_string(), r.beats))
                    .collect()
            }
            None => vec![(c.symbol.to_string(), c.beats)],
        };
        for (symbol, beats) in replaced {
            out.push(if beats == 4 {
                symbol
            } else {
                format!("{symbol}({beats})")
            });
        }
    }
    out.join(" ")
}

fn with_context<T>(
    key: &str,
    progression: &str,
    selection: Range<usize>,
    f: impl FnOnce(&Context<'_>, &[AnalysisChord]) -> T,
) -> T {
    let chords = passage(key, progression);
    let analysis = analyze(&chords, false);
    let cx = Context {
        chords: &chords,
        analysis: &analysis,
        selection,
        looped: false,
    };
    f(&cx, &chords)
}

/// Every result of `rule` on the selection, each as the whole passage after it.
pub fn results(
    rule: &dyn Rule,
    key: &str,
    progression: &str,
    selection: Range<usize>,
) -> Vec<String> {
    with_context(key, progression, selection, |cx, chords| {
        let suggestions = rule.apply(cx);
        assert_eq!(
            rule.applies(cx),
            !suggestions.is_empty(),
            "applies() agrees with apply()"
        );
        suggestions.iter().map(|s| after(chords, s)).collect()
    })
}

/// Titles of `rule`'s suggestions.
pub fn titles(
    rule: &dyn Rule,
    key: &str,
    progression: &str,
    selection: Range<usize>,
) -> Vec<String> {
    with_context(key, progression, selection, |cx, _| {
        rule.apply(cx).into_iter().map(|s| s.title).collect()
    })
}

/// Every rule's results, as [`results`].
pub fn suggest_all(key: &str, progression: &str, selection: Range<usize>) -> Vec<String> {
    with_context(key, progression, selection, |cx, chords| {
        suggest(cx).iter().map(|s| after(chords, s)).collect()
    })
}

//! Shared test helpers.

use proptest::prelude::*;

/// Chord symbols built from common pieces; most of them parse.
pub fn symbol_strategy() -> impl Strategy<Value = String> {
    use prop::sample::select;
    let root = select(vec!["C", "Db", "F#", "Bb", "E♭", "G♯", "B", "Cb", "F𝄪"]);
    let quality = select(vec![
        "", "", "m", "-", "mi", "min", "dim", "o", "°", "aug", "+", "ø", "maj", "M", "Δ", "mMaj",
        "-Δ", "ma",
    ]);
    let number = select(vec![
        "", "", "5", "6", "69", "6/9", "7", "7", "9", "11", "13",
    ]);
    let modifier = select(vec![
        "b5", "#5", "b9", "#9", "#11", "b13", "-9", "+5", "sus", "sus2", "sus4", "add9", "add#11",
        "addb9", "add2", "add13", "alt", "no5", "no3", "(b9,#11)", "(add9)", "(maj7)", "(b13)",
        "(#9 b13)",
    ]);
    let bass = select(vec!["", "", "/E", "/Bb", "/G#", "/F𝄪"]);
    (
        root,
        quality,
        number,
        prop::collection::vec(modifier, 0..4),
        bass,
    )
        .prop_map(|(r, q, n, m, b)| format!("{r}{q}{n}{}{b}", m.concat()))
}

use proptest::prelude::*;

use super::*;
use crate::interval::Interval;
use crate::pitch::{Letter, NoteName};

fn key(s: &str) -> Key {
    Key::parse(s).unwrap()
}

fn passage(key_name: &str, symbols: &str) -> Vec<AnalysisChord> {
    let key = key(key_name);
    symbols
        .split_whitespace()
        .map(|s| AnalysisChord {
            symbol: ChordSymbol::parse(s).unwrap_or_else(|e| panic!("{s}: {e}")),
            beats: 4,
            key,
        })
        .collect()
}

/// Labels of a passage, space-separated.
fn labels(key_name: &str, symbols: &str) -> String {
    analyze(&passage(key_name, symbols), false)
        .chords
        .iter()
        .map(ChordAnalysis::label)
        .collect::<Vec<_>>()
        .join(" ")
}

fn functions(key_name: &str, symbols: &str) -> Vec<Function> {
    analyze(&passage(key_name, symbols), false)
        .chords
        .into_iter()
        .map(|c| c.function)
        .collect()
}

/// Units as `kind ii v i -> target`, e.g. `Standard 0 1 2 -> C major`.
fn units(key_name: &str, symbols: &str, looped: bool) -> Vec<String> {
    analyze(&passage(key_name, symbols), looped)
        .units
        .iter()
        .map(|u| {
            let ii = u.ii.map_or("-".into(), |i| i.to_string());
            let v =
                u.v.iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(",");
            let i = u.i.map_or("-".into(), |i| i.to_string());
            format!("{:?} {ii} {v} {i} -> {}", u.kind, u.target)
        })
        .collect()
}

#[test]
fn ii_v_i_in_major() {
    assert_eq!(labels("C", "Dm7 G7 Cmaj7"), "ii7 V7 Imaj7");
    assert_eq!(
        functions("C", "Dm7 G7 Cmaj7"),
        [Function::Predominant, Function::Dominant, Function::Tonic]
    );
    assert_eq!(
        units("C", "Dm7 G7 Cmaj7", false),
        ["Standard 0 1 2 -> C major"]
    );
}

#[test]
fn minor_ii_v_i() {
    assert_eq!(labels("G minor", "Am7b5 D7b9 Gm6"), "iiø7 V7 i6");
    assert_eq!(
        units("G minor", "Am7b5 D7b9 Gm6", false),
        ["Standard 0 1 2 -> G minor"]
    );
}

#[test]
fn autumn_leaves_a_section() {
    assert_eq!(
        labels("G minor", "Cm7 F7 Bbmaj7 Ebmaj7 Am7b5 D7b9 Gm6"),
        "iv7 V7/bIII bIIImaj7 bVImaj7 iiø7 V7 i6"
    );
    assert_eq!(
        units("G minor", "Cm7 F7 Bbmaj7 Ebmaj7 Am7b5 D7b9 Gm6", false),
        ["Standard 0 1 2 -> Bb major", "Standard 4 5 6 -> G minor"]
    );
}

#[test]
fn secondary_dominants() {
    assert_eq!(labels("C", "Cmaj7 A7 Dm7 G7"), "Imaj7 V7/ii ii7 V7");
    assert_eq!(
        functions("C", "A7 Dm7")[0],
        Function::SecondaryDominant {
            target: RomanNumeral {
                degree: 2,
                accidental: 0,
                upper: false,
                suffix: String::new()
            }
        }
    );
    // Rhythm-changes bridge: named by the key's chord a 5th below.
    assert_eq!(
        labels("Bb", "D7 G7 C7 F7 Bbmaj7"),
        "V7/vi V7/ii V7/V V7 Imaj7"
    );
    // Going nowhere in particular: named by the chord a 5th below, if the key has it.
    assert_eq!(labels("C", "D7#11 Dm7"), "V7/V ii7");
}

#[test]
fn ii_v_into_another_key_chord() {
    // The ii isn't in C, so it is labelled against its target.
    assert_eq!(labels("C", "Gm7 C7 Fmaj7"), "ii7/IV V7/IV IVmaj7");
    // A diatonic ii keeps its own numeral.
    assert_eq!(labels("Bb", "Dm7 G7 Cm7"), "iii7 V7/ii ii7");
    // Unresolved, into a minor target.
    assert_eq!(labels("Eb", "Gø7 C7b9 Ebmaj9"), "iiø7/ii V7/ii Imaj7");
    assert_eq!(
        units("Eb", "Gø7 C7b9 Ebmaj9", false),
        ["Standard 0 1 - -> F minor"]
    );
}

#[test]
fn tritone_subs() {
    assert_eq!(labels("C", "Dm7 Db7 Cmaj7"), "ii7 subV7/I Imaj7");
    assert_eq!(
        units("C", "Dm7 Db7 Cmaj7", false),
        ["TritoneSub 0 1 2 -> C major"]
    );
    assert_eq!(labels("C", "Em7 Eb7 Dm7"), "iii7 subV7/ii ii7");
    // A bII7 that goes nowhere still points home.
    assert_eq!(labels("Eb", "Fm7 E7#11 Bb7sus4"), "ii7 subV7/I V7sus");
}

#[test]
fn backdoor() {
    assert_eq!(labels("C", "Fm6 Bb7 C6/9"), "iv6 bVII7 I6");
    assert_eq!(
        functions("C", "Fm6 Bb7 C6/9"),
        [
            Function::Borrowed,
            Function::BackdoorDominant,
            Function::Tonic
        ]
    );
    assert_eq!(
        units("C", "Fm6 Bb7 C6/9", false),
        ["Backdoor 0 1 2 -> C major"]
    );
    // Not resolving: still a borrowed iv–bVII7, not a ii–V into Eb.
    assert_eq!(labels("C", "Fm7 Bb7 Em7"), "iv7 bVII7 iii7");
    assert!(units("C", "Fm7 Bb7 Em7", false).is_empty());
}

#[test]
fn passing_diminished() {
    assert_eq!(labels("F", "Bb7 Bdim7 F7"), "IV7 #iv°7 I7");
    assert_eq!(
        functions("F", "Bb7 Bdim7 F7")[1],
        Function::PassingDiminished
    );
    assert_eq!(
        functions("C", "Cmaj7 C#°7 Dm7")[1],
        Function::PassingDiminished
    );
    assert_eq!(
        functions("C", "Em7 Eb°7 Dm7")[1],
        Function::PassingDiminished
    );
}

#[test]
fn borrowed_chords() {
    assert_eq!(labels("Eb", "Abmaj7#11 Abm6 Gm7"), "IVmaj7 iv6 iii7");
    assert_eq!(functions("Eb", "Abm6 Gm7")[0], Function::Borrowed);
    assert_eq!(labels("C", "Ab7 G7"), "subV7/V V7");
    assert_eq!(labels("Bb", "Ebmaj7 Ab7 Dm7"), "IVmaj7 bVII7 iii7");
}

#[test]
fn blues() {
    assert_eq!(
        labels(
            "F",
            "F7 Bb7 F7 Cm7 F7 Bb7 Bdim7 F7 D7b9 Gm7 C7 F7 D7 Gm7 C7"
        ),
        "V7/IV IV7 I7 ii7/IV V7/IV IV7 #iv°7 I7 V7/ii ii7 V7 I7 V7/ii ii7 V7"
    );
}

#[test]
fn tonicized_target() {
    assert_eq!(functions("Bb", "Gm7 C7 Fmaj7")[2], Function::Tonicized);
}

#[test]
fn a_run_of_dominants_on_one_root_is_one_v() {
    assert_eq!(
        units("Eb", "Fm9 Bb13sus4 Bb7#9 Ebmaj7", false),
        ["Standard 0 1,2 3 -> Eb major"]
    );
    assert_eq!(labels("Eb", "Fm9 Bb13sus4 Bb7#9 Gm7"), "ii7 V7sus V7 iii7");
}

#[test]
fn unresolved_ii_v_into_a_chromatic_chord_is_not_a_unit() {
    assert!(units("C", "Ebm7 Ab7 Dm7", false).is_empty());
    assert_eq!(
        units("C", "Dm7 G7 Em7", false),
        ["Standard 0 1 - -> C major"]
    );
}

#[test]
fn units_cross_key_changes_and_the_loop() {
    // Each chord in its own key: the ii–V belongs to the first, the I to the second.
    let mut chords = passage("C", "Am7 D7");
    chords.extend(passage("G", "Gmaj7"));
    let a = analyze(&chords, false);
    assert_eq!(a.units.len(), 1);
    assert_eq!(a.units[0].target, key("G major"));
    assert_eq!(a.chords[1].label(), "V7/V");
    assert_eq!(a.chords[2].label(), "Imaj7");
    // A turnaround resolves to the top of the form.
    assert_eq!(
        units("C", "Cmaj7 A7 Dm7 G7", true),
        ["Standard - 1 2 -> D minor", "Standard 2 3 0 -> C major"]
    );
    assert_eq!(
        units("C", "Cmaj7 A7 Dm7 G7", false),
        ["Standard - 1 2 -> D minor", "Standard 2 3 - -> C major"]
    );
}

#[test]
fn local_keys() {
    let a = analyze(&passage("C", "Gm7 C7 Fmaj7 G7"), false);
    let local: Vec<String> = a.chords.iter().map(|c| c.local_key.to_string()).collect();
    assert_eq!(local, ["F major", "F major", "F major", "C major"]);
}

fn transpose(chord: &ChordSymbol, interval: Interval) -> ChordSymbol {
    let mut c = chord.clone();
    c.root = c.root.transpose(interval);
    c.bass = c.bass.map(|b| b.transpose(interval));
    c
}

fn progression() -> impl Strategy<Value = (Vec<String>, String)> {
    let chord = (
        prop::sample::select(vec![
            "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
        ]),
        prop::sample::select(vec![
            "", "6", "maj7", "7", "m7", "m6", "ø7", "°7", "7sus4", "7b9", "7alt", "m", "+", "13",
            "mMaj7", "/E",
        ]),
    )
        .prop_map(|(r, q)| format!("{r}{q}"));
    (
        prop::collection::vec(chord, 1..16),
        prop::sample::select(vec!["C", "Eb", "F#", "A minor", "Bb minor", "G"])
            .prop_map(String::from),
    )
}

proptest! {
    #[test]
    fn every_chord_gets_a_label((symbols, key_name) in progression(), looped in any::<bool>()) {
        let chords = passage(&key_name, &symbols.join(" "));
        let a = analyze(&chords, looped);
        prop_assert_eq!(a.chords.len(), chords.len());
        for c in &a.chords {
            prop_assert!(!c.label().is_empty());
        }
        for u in &a.units {
            prop_assert!(!u.v.is_empty());
            prop_assert!(u.ii.is_some() || u.i.is_some());
            prop_assert!(u.v.iter().all(|&v| v < chords.len()));
        }
    }

    #[test]
    fn transposing_keeps_the_analysis(
        (symbols, key_name) in progression(),
        number in 2u8..=7,
        alteration in -1i8..=1,
        looped in any::<bool>(),
    ) {
        let interval = Interval::new(number, alteration);
        let chords = passage(&key_name, &symbols.join(" "));
        let moved: Vec<AnalysisChord> = chords
            .iter()
            .map(|c| AnalysisChord {
                symbol: transpose(&c.symbol, interval),
                beats: c.beats,
                key: Key::new(c.key.tonic.transpose(interval), c.key.mode),
            })
            .collect();
        let before = analyze(&chords, looped);
        let after = analyze(&moved, looped);
        let labels = |a: &Analysis| a.chords.iter().map(ChordAnalysis::label).collect::<Vec<_>>();
        prop_assert_eq!(labels(&before), labels(&after));
        prop_assert_eq!(before.units.len(), after.units.len());
        for (b, a) in before.units.iter().zip(&after.units) {
            prop_assert_eq!((b.kind, b.ii, &b.v, b.i), (a.kind, a.ii, &a.v, a.i));
            prop_assert_eq!(b.target.tonic.transpose(interval).pitch_class(), a.target.tonic.pitch_class());
        }
    }
}

#[test]
fn key_display_spells_the_tonic() {
    assert_eq!(
        Key::new(NoteName::new(Letter::F, 1), Mode::Minor).to_string(),
        "F# minor"
    );
}

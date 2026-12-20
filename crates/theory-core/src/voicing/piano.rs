//! Piano voicings from templates.
//!
//! Each template gives one or more *shapes*: chord tones from the bottom note up, each
//! placed above the one before. A shape is tried in every octave that fits the range.
//!
//! | Template | Shape (C7 as the example) |
//! |---|---|
//! | Shell | 1 3 7, 1 7 3 (6 for 7 in 6 chords) |
//! | Rootless A | 3 5 7 9: the 5 slot takes 13 on a dominant (E A Bb D) |
//! | Rootless B | 7 9 3 5 (Bb D E A) |
//! | Drop 2 | 1 3 5 7 in close position, all four inversions, 2nd voice from the top dropped an octave |
//! | Close | every chord tone in close position, all inversions (the fallback for any chord) |
//! | Upper structure | 3 7 (or 7 3) under a major triad on II, bIII, bV, bVI or VI, in 3 inversions, when the chord allows all its tones |
//!
//! Rootless voicings with no 9 available (half-diminished, diminished) use the root in
//! the 9's place. A slash bass goes under every voicing. Seconds and thirds below C3
//! (MIDI 48) are left out as muddy (the low interval limit).

use super::lead::voice_leading_distance;
use super::palette::{Palette, same_pitch};
use crate::chord::ChordSymbol;
use crate::interval::Interval;
use crate::pitch::NoteName;

const fn i(number: u8, alteration: i8) -> Interval {
    Interval::new(number, alteration)
}

/// Lowest note a second or third may start on without sounding muddy (C3).
pub const LOW_INTERVAL_LIMIT: u8 = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PianoTemplate {
    Shell,
    RootlessA,
    RootlessB,
    Drop2,
    Close,
    UpperStructure,
}

impl PianoTemplate {
    pub const ALL: [PianoTemplate; 6] = [
        Self::Shell,
        Self::RootlessA,
        Self::RootlessB,
        Self::Drop2,
        Self::Close,
        Self::UpperStructure,
    ];

    /// `snake_case` name, as stored in a pinned voicing.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Shell => "shell",
            Self::RootlessA => "rootless_a",
            Self::RootlessB => "rootless_b",
            Self::Drop2 => "drop2",
            Self::Close => "close",
            Self::UpperStructure => "upper_structure",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.id() == id)
    }

    /// How much less idiomatic than a rootless voicing this template is, in semitones of
    /// distance from the target register (see [`piano_voicings`]).
    const fn penalty(self) -> u32 {
        match self {
            Self::RootlessA | Self::RootlessB => 0,
            Self::Shell => 1,
            Self::Drop2 => 2,
            Self::UpperStructure => 3,
            Self::Close => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PianoOptions {
    /// Lowest and highest MIDI note allowed (default E2 to C6).
    pub low: u8,
    pub high: u8,
    /// Without a previous voicing, voicings nearest this note rank first (default C4).
    pub center: u8,
    /// Templates to use (default all).
    pub templates: Vec<PianoTemplate>,
}

impl Default for PianoOptions {
    fn default() -> Self {
        Self {
            low: 40,
            high: 84,
            center: super::MIDDLE_C,
            templates: PianoTemplate::ALL.to_vec(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PianoVoicing {
    pub template: PianoTemplate,
    /// E.g. "Rootless A", "Drop 2 · b7 on top", "Upper structure bVI (Ab/C7)".
    pub label: String,
    /// MIDI notes, lowest first.
    pub notes: Vec<u8>,
    /// What each note is in the chord (`3`, `b7`, `9`), parallel to `notes`.
    pub tones: Vec<Interval>,
    /// Each note spelled from the root, parallel to `notes`.
    pub names: Vec<NoteName>,
}

/// A template's shape before placing it: tones from the bottom up.
struct Shape {
    template: PianoTemplate,
    label: String,
    tones: Vec<Interval>,
    /// Fewest notes a placement must keep (all of them).
    min_notes: usize,
}

/// Every voicing the templates give for `chord` in the range, best first.
///
/// The score, in semitones (lower is better): how far the voicing's average note is from
/// `options.center`, plus a small preference for idiomatic templates (rootless 0, shell
/// 1, drop 2 2, upper structure 3, close 4). With a `previous` voicing, the voice-leading
/// distance to it is added and the register counts only a quarter, so smooth motion
/// wins while idiomatic templates stay ahead of close position.
/// Duplicates (the same notes from two templates) are kept once, under the earlier
/// template.
pub fn piano_voicings(
    chord: &ChordSymbol,
    options: &PianoOptions,
    previous: Option<&[u8]>,
) -> Vec<PianoVoicing> {
    let palette = Palette::new(chord);
    let mut out: Vec<PianoVoicing> = Vec::new();
    for shape in shapes(&palette, chord, &options.templates) {
        for notes in placements(&palette, &shape.tones, options) {
            let Some((notes, tones)) = add_bass(&palette, notes, &shape.tones, options) else {
                continue;
            };
            if notes.len() < shape.min_notes || muddy(&notes) {
                continue;
            }
            if out.iter().any(|v| v.notes == notes) {
                continue;
            }
            out.push(PianoVoicing {
                template: shape.template,
                label: shape.label.clone(),
                names: tones.iter().map(|&t| palette.name(t)).collect(),
                notes,
                tones,
            });
        }
    }
    rank(&mut out, options.center, previous);
    out
}

fn rank(voicings: &mut [PianoVoicing], center: u8, previous: Option<&[u8]>) {
    // Scores in twelfths of a semitone, to stay in integers.
    let key = |v: &PianoVoicing| {
        let sum: u32 = v.notes.iter().map(|&n| u32::from(n)).sum();
        let len = u32::try_from(v.notes.len()).unwrap_or(1).max(1);
        let off_center = (12 * sum / len).abs_diff(12 * u32::from(center));
        let penalty = 12 * v.template.penalty();
        let score = match previous {
            Some(p) => 12 * voice_leading_distance(p, &v.notes) + off_center / 4 + penalty,
            None => off_center + penalty,
        };
        (score, v.template, v.notes.clone())
    };
    voicings.sort_by_key(key);
}

fn shapes(palette: &Palette, chord: &ChordSymbol, templates: &[PianoTemplate]) -> Vec<Shape> {
    let mut out = Vec::new();
    let root = Interval::ROOT;
    let (third, seventh) = (palette.third, palette.seventh);
    let guides = third.zip(seventh);

    // The 5 slot of a rootless voicing: a written 13 / b13 / altered 5, else 13 on a
    // dominant when allowed, else the 5th.
    let fifth_slot = palette
        .tones
        .iter()
        .copied()
        .find(|t| t.number() == 13)
        .or(palette.fifth.filter(|f| f.alteration() != 0))
        .or_else(|| {
            palette
                .dominant
                .then(|| palette.tensions.contains(&i(13, 0)).then_some(i(13, 0)))
                .flatten()
        })
        .or(palette.fifth);
    // The 9 slot: written 9s (each gives a voicing), else the allowed natural 9, else
    // any allowed 9, else the root.
    let mut ninths: Vec<Interval> = palette
        .tones
        .iter()
        .copied()
        .filter(|t| t.number() == 9)
        .collect();
    if ninths.is_empty() {
        let allowed = palette.of_number(9);
        ninths = if allowed.contains(&i(9, 0)) {
            vec![i(9, 0)]
        } else {
            allowed
        };
    }
    if ninths.is_empty() {
        ninths.push(root);
    }

    for &template in templates {
        match template {
            PianoTemplate::Shell => {
                if let Some((t3, t7)) = guides {
                    for tones in [vec![root, t3, t7], vec![root, t7, t3]] {
                        out.push(Shape {
                            template,
                            label: "Shell".into(),
                            tones,
                            min_notes: 3,
                        });
                    }
                }
            }
            PianoTemplate::RootlessA | PianoTemplate::RootlessB => {
                let (Some((t3, t7)), Some(t5)) = (guides, fifth_slot) else {
                    continue;
                };
                for &t9 in &ninths {
                    let (tones, label) = if template == PianoTemplate::RootlessA {
                        (vec![t3, t5, t7, t9], "Rootless A")
                    } else {
                        (vec![t7, t9, t3, t5], "Rootless B")
                    };
                    out.push(Shape {
                        template,
                        label: label.into(),
                        tones,
                        min_notes: 4,
                    });
                }
            }
            PianoTemplate::Drop2 => {
                let (Some((t3, t7)), Some(t5)) = (guides, palette.fifth.or(fifth_slot)) else {
                    continue;
                };
                let close = [root, t3, t5, t7];
                for r in 0..4 {
                    // Close position from bottom: rotate; then drop the 2nd from the top.
                    let rotated: Vec<Interval> = (0..4).map(|k| close[(r + k) % 4]).collect();
                    let tones = vec![rotated[2], rotated[0], rotated[1], rotated[3]];
                    out.push(Shape {
                        template,
                        label: format!("Drop 2 · {} on top", rotated[3]),
                        tones,
                        min_notes: 4,
                    });
                }
            }
            PianoTemplate::Close => {
                let tones: Vec<Interval> = palette.tones.clone();
                for r in 0..tones.len() {
                    let rotated: Vec<Interval> = (0..tones.len())
                        .map(|k| tones[(r + k) % tones.len()])
                        .collect();
                    let label = if r == 0 {
                        "Close · root position".to_owned()
                    } else {
                        format!("Close · {} in the bass", rotated[0])
                    };
                    out.push(Shape {
                        template,
                        label,
                        tones: rotated,
                        min_notes: tones.len(),
                    });
                }
            }
            PianoTemplate::UpperStructure => {
                let Some((t3, t7)) = guides.filter(|_| palette.dominant && chord.sus.is_none())
                else {
                    continue;
                };
                for (numeral, triad_root, triad) in UPPER_STRUCTURES {
                    if !triad.iter().all(|&t| palette.allows(t)) {
                        continue;
                    }
                    let name = palette.name(triad_root);
                    for lh in [[t3, t7], [t7, t3]] {
                        for r in 0..3 {
                            let mut tones = lh.to_vec();
                            tones.extend((0..3).map(|k| triad[(r + k) % 3]));
                            out.push(Shape {
                                template,
                                label: format!("Upper structure {numeral} ({name} triad)"),
                                tones,
                                min_notes: 5,
                            });
                        }
                    }
                }
            }
        }
    }
    out
}

/// Major triads over a dominant: numeral, triad root, triad tones (root position).
const UPPER_STRUCTURES: [(&str, Interval, [Interval; 3]); 5] = [
    ("II", i(9, 0), [i(9, 0), i(11, 1), i(13, 0)]),
    ("bIII", i(3, -1), [i(9, 1), i(5, 0), i(7, -1)]),
    ("bV", i(5, -1), [i(11, 1), i(7, -1), i(9, -1)]),
    ("bVI", i(6, -1), [i(13, -1), Interval::ROOT, i(9, 1)]),
    ("VI", i(6, 0), [i(13, 0), i(9, -1), i(3, 0)]),
];

/// The shape stacked upward from each possible lowest note within the range.
fn placements(palette: &Palette, tones: &[Interval], options: &PianoOptions) -> Vec<Vec<u8>> {
    let Some(&first) = tones.first() else {
        return Vec::new();
    };
    let pc0 = palette.pitch_class(first);
    let mut out = Vec::new();
    let start = options.low + (pc0 + 12 - options.low % 12) % 12;
    for lowest in (start..=options.high).step_by(12) {
        let mut notes = vec![lowest];
        for &tone in &tones[1..] {
            let prev = *notes.last().expect("not empty");
            let pc = palette.pitch_class(tone);
            let up = (pc + 12 - prev % 12) % 12;
            let next = prev + if up == 0 { 12 } else { up };
            notes.push(next);
        }
        if notes.last().is_some_and(|&top| top <= options.high) {
            out.push(notes);
        }
    }
    out
}

/// Puts the slash bass under the voicing (if any, and if it isn't already lowest).
fn add_bass(
    palette: &Palette,
    notes: Vec<u8>,
    tones: &[Interval],
    options: &PianoOptions,
) -> Option<(Vec<u8>, Vec<Interval>)> {
    let Some(bass) = palette.bass else {
        return Some((notes, tones.to_vec()));
    };
    let lowest = *notes.first()?;
    if same_pitch(tones[0], bass) {
        return Some((notes, tones.to_vec()));
    }
    let pc = palette.pitch_class(bass);
    let below = (lowest % 12 + 12 - pc) % 12;
    let note = lowest.checked_sub(if below == 0 { 12 } else { below })?;
    if note < options.low {
        return None;
    }
    let mut n = vec![note];
    n.extend(notes);
    let mut t = vec![bass];
    t.extend_from_slice(tones);
    Some((n, t))
}

/// A second or third starting below [`LOW_INTERVAL_LIMIT`].
fn muddy(notes: &[u8]) -> bool {
    notes
        .windows(2)
        .any(|w| w[0] < LOW_INTERVAL_LIMIT && w[1] - w[0] <= 4)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::test_support::symbol_strategy;

    fn chord(symbol: &str) -> ChordSymbol {
        symbol.parse().unwrap()
    }

    fn voicings(symbol: &str) -> Vec<PianoVoicing> {
        piano_voicings(&chord(symbol), &PianoOptions::default(), None)
    }

    fn of(symbol: &str, template: PianoTemplate) -> Vec<Vec<u8>> {
        voicings(symbol)
            .into_iter()
            .filter(|v| v.template == template)
            .map(|v| v.notes)
            .collect()
    }

    fn named(v: &PianoVoicing) -> String {
        v.names
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn rootless_dominant_uses_13_and_9() {
        // E3 A3 Bb3 D4 and Bb3 D4 E4 A4, among other octaves.
        assert!(of("C7", PianoTemplate::RootlessA).contains(&vec![52, 57, 58, 62]));
        assert!(of("C7", PianoTemplate::RootlessB).contains(&vec![58, 62, 64, 69]));
        let v = voicings("C7");
        let a = v.iter().find(|v| v.notes == [52, 57, 58, 62]).unwrap();
        assert_eq!(named(a), "E A Bb D");
        assert_eq!(
            a.tones.iter().map(ToString::to_string).collect::<Vec<_>>(),
            ["3", "13", "b7", "9"]
        );
    }

    #[test]
    fn rootless_follows_the_symbol() {
        // b9 written: never a natural 9.
        for v in voicings("C7b9") {
            assert!(!v.tones.contains(&i(9, 0)), "{}: {}", v.label, named(&v));
        }
        // ii-V-I in the classic A/B alternation.
        assert!(of("Dm7", PianoTemplate::RootlessA).contains(&vec![53, 57, 60, 64]));
        assert!(of("G7", PianoTemplate::RootlessB).contains(&vec![53, 57, 59, 64]));
        assert!(of("Cmaj7", PianoTemplate::RootlessA).contains(&vec![52, 55, 59, 62]));
        // Half-diminished: root in the 9's place.
        let ø = voicings("Bø7");
        let a = ø
            .iter()
            .find(|v| v.template == PianoTemplate::RootlessA)
            .unwrap();
        assert_eq!(a.names[3].to_string(), "B");
    }

    #[test]
    fn previous_voicing_ranks_smooth_voice_leading_first() {
        let dm7 = [53, 57, 60, 64]; // F A C E
        let best = &piano_voicings(&chord("G7"), &PianoOptions::default(), Some(&dm7))[0];
        assert_eq!(best.notes, [53, 57, 59, 64]); // F A B E
    }

    #[test]
    fn drop2_has_four_inversions() {
        let labels: Vec<String> = voicings("Cmaj7")
            .into_iter()
            .filter(|v| v.template == PianoTemplate::Drop2)
            .map(|v| v.label)
            .collect();
        for top in ["1", "3", "5", "7"] {
            assert!(
                labels.contains(&format!("Drop 2 · {top} on top")),
                "{labels:?}"
            );
        }
        // Root on top: close E G B C, the B (2nd from the top) dropped an octave.
        assert!(of("Cmaj7", PianoTemplate::Drop2).contains(&vec![47, 52, 55, 60]));
    }

    #[test]
    fn upper_structures_only_where_allowed() {
        let labels = |s: &str| -> Vec<String> {
            let mut l: Vec<String> = voicings(s)
                .into_iter()
                .filter(|v| v.template == PianoTemplate::UpperStructure)
                .map(|v| v.label)
                .collect();
            l.dedup();
            l
        };
        let us = |n: &str| format!("Upper structure {n} triad)");
        let all = labels("C7");
        for n in ["II (D", "bIII (Eb", "bV (Gb", "bVI (Ab", "VI (A"] {
            assert!(all.contains(&us(n)), "C7 lacks {n}: {all:?}");
        }
        let alt = labels("C7alt");
        assert!(alt.contains(&us("bVI (Ab")), "{alt:?}");
        assert!(
            !alt.contains(&us("II (D")) && !alt.contains(&us("VI (A")),
            "{alt:?}"
        );
        assert!(labels("Cmaj7").is_empty());
        assert!(labels("C7sus4").is_empty());
    }

    #[test]
    fn slash_bass_is_lowest_and_triads_get_inversions() {
        for v in voicings("C/E") {
            assert_eq!(v.notes[0] % 12, 4, "{}", v.label);
        }
        assert_eq!(
            voicings("C")
                .iter()
                .filter(|v| v.template == PianoTemplate::Close)
                .count()
                % 3,
            0
        );
        assert!(!voicings("C5").is_empty());
    }

    #[test]
    fn range_and_templates_are_options() {
        let options = PianoOptions {
            low: 50,
            high: 72,
            templates: vec![PianoTemplate::RootlessA],
            ..PianoOptions::default()
        };
        let v = piano_voicings(&chord("Dm9"), &options, None);
        assert!(!v.is_empty());
        assert!(v.iter().all(|v| v.template == PianoTemplate::RootlessA
            && v.notes.iter().all(|&n| (50..=72).contains(&n))));
    }

    proptest! {
        #[test]
        fn voicings_hold_only_allowed_tones_with_guides_in_range(input in symbol_strategy()) {
            let Ok(chord) = input.parse::<ChordSymbol>() else { return Ok(()) };
            let options = PianoOptions::default();
            let palette = Palette::new(&chord);
            let voicings = piano_voicings(&chord, &options, None);
            prop_assert!(!voicings.is_empty(), "no voicing for {}", input);
            for v in &voicings {
                let what = format!("{input} {}: {:?}", v.label, v.notes);
                prop_assert!(v.notes.windows(2).all(|w| w[0] < w[1]), "not ascending: {}", what);
                prop_assert!(v.notes.iter().all(|&n| (options.low..=options.high).contains(&n)), "range: {}", what);
                prop_assert!(!muddy(&v.notes), "muddy: {}", what);
                prop_assert_eq!(v.notes.len(), v.tones.len());
                for (&note, &tone) in v.notes.iter().zip(&v.tones) {
                    prop_assert_eq!(note % 12, palette.pitch_class(tone), "pitch: {}", what);
                    let is_bass = palette.bass.is_some_and(|b| same_pitch(b, tone));
                    prop_assert!(palette.allows(tone) || is_bass, "{} not allowed: {}", tone, what);
                }
                if let Some(bass) = palette.bass {
                    prop_assert_eq!(v.notes[0] % 12, palette.pitch_class(bass), "bass: {}", what);
                }
                // Guide tones: required in shells, rootless and upper structures.
                if matches!(v.template, PianoTemplate::Shell | PianoTemplate::RootlessA
                    | PianoTemplate::RootlessB | PianoTemplate::UpperStructure)
                {
                    for guide in [palette.third, palette.seventh].into_iter().flatten() {
                        prop_assert!(v.tones.contains(&guide), "missing {}: {}", guide, what);
                    }
                }
            }
        }
    }
}

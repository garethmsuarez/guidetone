//! Guitar fingerings by searching the fretboard.
//!
//! Every window of `max_span` frets up the neck is searched: each string is muted, open,
//! or plays one tone the chord allows ([`Palette`]) inside the window. A fingering is
//! kept when:
//!
//! - at least `min_strings` strings sound;
//! - at most `max_tensions` notes are tensions (tones the chord allows beyond the
//!   symbol's own, like the 13 on a plain `C7`);
//! - the required roles are present (3rd, 7th and the symbol's colour tones by default;
//!   a role the chord doesn't have is not required). When no fingering has all the colour
//!   tones, the search runs again without them, so every chord gets something;
//! - the lowest note is the slash bass if there is one, else the root, 3rd, 5th or 7th
//!   (not an extension like the 13);
//! - at most one muted string sits between sounding strings;
//! - it needs at most four fingers, where the index finger may barre its fret across
//!   the strings between the outermost notes on it (no open or muted string under the
//!   barre).
//!
//! Frets count from the capo: 0 is the open string (or the capo), 1 the first fret above
//! it. Spans count fretted notes only; open strings are free.

use std::collections::BTreeSet;

use super::lead::voice_leading_distance;
use super::palette::{Palette, same_pitch};
use crate::chord::ChordSymbol;
use crate::interval::Interval;
use crate::pitch::NoteName;

/// Standard tuning, low E to high E.
pub const STANDARD_TUNING: [u8; 6] = [40, 45, 50, 55, 59, 64];

/// A chord tone by its job in the chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Role {
    Root,
    /// The 3rd (or the sus 4th / 2nd).
    Third,
    Fifth,
    /// The 7th (or the 6th of a 6 chord).
    Seventh,
    /// The tones the symbol spells out beyond its basic chord (`b9` in `C7b9`, the 13
    /// of `Bb13`, `add9`): all of them when there are one or two, any two of more; for
    /// `alt`, any one altered tension.
    Colour,
}

impl Role {
    /// True if `tones` has what this role asks of the chord (or the chord lacks it).
    /// Compared by pitch: in `Cdim13` the 13 and the diminished 7th are both A.
    fn satisfied(self, palette: &Palette, tones: &[Interval]) -> bool {
        let has = |t: Interval| tones.iter().any(|&x| same_pitch(x, t));
        let one = |t: Option<Interval>| t.is_none_or(has);
        match self {
            Role::Root => one(Some(Interval::ROOT)),
            Role::Third => one(palette.third),
            Role::Fifth => one(palette.fifth),
            Role::Seventh => one(palette.seventh),
            Role::Colour => {
                // All of them when one or two; any two of a longer list (six strings
                // can't hold a 3rd, 7th and four written tensions).
                let present = palette.colour.iter().filter(|&&t| has(t)).count();
                present >= palette.colour.len().min(2)
                    && (!palette.alt || tones.iter().any(|t| matches!(t.number(), 9 | 11 | 13)))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuitarOptions {
    /// Open-string MIDI notes, lowest string first.
    pub tuning: Vec<u8>,
    pub capo: u8,
    /// Most frets one hand position covers (4: e.g. frets 5 to 8).
    pub max_span: u8,
    /// Highest fret used, counted from the capo.
    pub max_fret: u8,
    /// Fewest strings that must sound.
    pub min_strings: u8,
    pub required: Vec<Role>,
    /// Most notes that may be tensions rather than chord tones (default 1).
    pub max_tensions: u8,
    /// Without a previous chord, fingerings near this fret rank first (0: open position).
    pub position: u8,
    /// Most fingerings returned.
    pub limit: usize,
}

impl Default for GuitarOptions {
    fn default() -> Self {
        Self {
            tuning: STANDARD_TUNING.to_vec(),
            capo: 0,
            max_span: 4,
            max_fret: 15,
            min_strings: 3,
            required: vec![Role::Third, Role::Seventh, Role::Colour],
            max_tensions: 1,
            position: 3,
            limit: 64,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuitarFingering {
    /// Per string, lowest string first: `None` muted, else the fret (0 = open).
    pub frets: Vec<Option<u8>>,
    /// Per string: `None` muted or open, else the finger (1 index … 4 little).
    pub fingers: Vec<Option<u8>>,
    /// The index-finger barre, if one is needed: fret and the string range it covers
    /// (indexes into `frets`, inclusive).
    pub barre: Option<Barre>,
    /// Sounding MIDI notes, lowest string first (muted strings left out).
    pub notes: Vec<u8>,
    /// What each sounding note is in the chord, parallel to `notes`.
    pub tones: Vec<Interval>,
    /// Each sounding note spelled from the root, parallel to `notes`.
    pub names: Vec<NoteName>,
    /// Lowest fretted fret (1 if only open strings): where a chord box starts.
    pub position: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Barre {
    pub fret: u8,
    pub from: usize,
    pub to: usize,
}

/// Playable fingerings for `chord`, best first, at most `options.limit`.
///
/// The score (lower is better) adds:
/// - the distance (in frets) of the hand position from `options.position`;
/// - 1 per sounding string more or fewer than 4;
/// - 5 if the lowest note isn't the root (without a slash bass);
/// - 2 per tension and 1 per doubled note;
/// - 3 per minor second and 1 per major second between neighbouring notes;
/// - 2 for a muted inner string.
///
/// With a `previous` chord (its sounding MIDI notes), the voice-leading distance is
/// added and the position counts half, so nearby shapes win without giving up idiom.
pub fn guitar_fingerings(
    chord: &ChordSymbol,
    options: &GuitarOptions,
    previous: Option<&[u8]>,
) -> Vec<GuitarFingering> {
    let palette = Palette::new(chord);
    let tone_of = ToneMap::new(&palette);
    if options.tuning.is_empty() || options.max_span == 0 {
        return Vec::new();
    }
    let mut out = search(&palette, &tone_of, options);
    // Too many written tones to fit the hand (`Bbaug7add9add13/Bb` in three frets): keep
    // the 3rd, 7th and bass, and let the colour tones go rather than show nothing.
    if out.is_empty() && options.required.contains(&Role::Colour) {
        let relaxed = GuitarOptions {
            required: options
                .required
                .iter()
                .copied()
                .filter(|&r| r != Role::Colour)
                .collect(),
            ..options.clone()
        };
        out = search(&palette, &tone_of, &relaxed);
    }

    let target = options.position;
    let mut scored: Vec<(u32, GuitarFingering)> = out
        .into_iter()
        .map(|f| {
            let style = style_cost(&f, &palette);
            let pos = u32::from(f.position.abs_diff(target.max(1)));
            let all_open = f.frets.iter().flatten().all(|&x| x == 0);
            let pos = if all_open {
                u32::from(target.saturating_sub(1))
            } else {
                pos
            };
            let score = match previous {
                Some(p) => voice_leading_distance(p, &f.notes) + pos / 2 + style,
                None => pos + style,
            };
            (score, f)
        })
        .collect();
    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.frets.cmp(&b.1.frets)));
    scored
        .into_iter()
        .take(options.limit)
        .map(|(_, f)| f)
        .collect()
}

/// Every fingering that keeps the rules, unranked.
fn search(palette: &Palette, tone_of: &ToneMap, options: &GuitarOptions) -> Vec<GuitarFingering> {
    let strings = options.tuning.len();
    let open: Vec<u8> = options
        .tuning
        .iter()
        .map(|&t| t.saturating_add(options.capo))
        .collect();

    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let last_base = options.max_fret.saturating_sub(options.max_span - 1).max(1);
    for base in 1..=last_base {
        let top = (base + options.max_span - 1).min(options.max_fret);
        // Choices per string: muted, open (if allowed), or an allowed fret in the window.
        let choices: Vec<Vec<Option<u8>>> = open
            .iter()
            .map(|&o| {
                let mut c = vec![None];
                c.extend(
                    std::iter::once(0)
                        .chain(base..=top)
                        .filter(|&f| tone_of.get(o + f).is_some())
                        .map(Some),
                );
                c
            })
            .collect();
        let mut frets = vec![None; strings];
        let limits = Limits {
            tensions: options.max_tensions,
            strings: options.min_strings,
        };
        walk(
            &choices,
            tone_of,
            palette,
            &open,
            limits,
            &mut frets,
            0,
            &mut |frets| {
                if seen.contains(frets) {
                    return;
                }
                if let Some(f) = check(frets, &open, palette, tone_of, options) {
                    seen.insert(frets.to_vec());
                    out.push(f);
                }
            },
        );
    }
    out
}

fn style_cost(f: &GuitarFingering, palette: &Palette) -> u32 {
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let sounding = count(f.notes.len());
    let mut cost = sounding.abs_diff(4);
    if palette.bass.is_none() && f.tones.first() != Some(&Interval::ROOT) {
        cost += 5;
    }
    let tensions = f
        .tones
        .iter()
        .filter(|t| !palette.tones.contains(t) && palette.bass != Some(**t))
        .count();
    cost += 2 * count(tensions);
    let distinct: BTreeSet<u8> = f.notes.iter().map(|n| n % 12).collect();
    cost += sounding - count(distinct.len());
    for w in f.notes.windows(2) {
        cost += match w[1] - w[0] {
            1 => 3,
            2 => 1,
            _ => 0,
        };
    }
    if inner_mutes(&f.frets) > 0 {
        cost += 2;
    }
    cost
}

/// What a partial fingering may still use up.
#[derive(Clone, Copy)]
struct Limits {
    tensions: u8,
    /// Strings that must still sound.
    strings: u8,
}

/// Tries every combination of `choices`, one per string from `string` on, pruning on
/// the way: too many tensions, too few strings left to sound, a second muted string
/// inside the sounding ones.
#[allow(clippy::too_many_arguments)]
fn walk(
    choices: &[Vec<Option<u8>>],
    tone_of: &ToneMap,
    palette: &Palette,
    open: &[u8],
    limits: Limits,
    frets: &mut Vec<Option<u8>>,
    string: usize,
    found: &mut impl FnMut(&[Option<u8>]),
) {
    let left = choices.len() - string;
    if usize::from(limits.strings) > left {
        return;
    }
    if string == choices.len() {
        found(frets);
        return;
    }
    for &choice in &choices[string] {
        let mut next = limits;
        if let Some(f) = choice {
            let tone = tone_of.get(open[string] + f);
            if tone.is_some_and(|t| !palette.tones.contains(&t) && palette.bass != Some(t)) {
                let Some(t) = next.tensions.checked_sub(1) else {
                    continue;
                };
                next.tensions = t;
            }
            next.strings = next.strings.saturating_sub(1);
        }
        frets[string] = choice;
        if inner_mutes(&frets[..=string]) > 1 {
            continue;
        }
        walk(
            choices,
            tone_of,
            palette,
            open,
            next,
            frets,
            string + 1,
            found,
        );
    }
    frets[string] = None;
}

fn inner_mutes(frets: &[Option<u8>]) -> usize {
    let first = frets.iter().position(Option::is_some);
    let last = frets.iter().rposition(Option::is_some);
    match (first, last) {
        (Some(a), Some(b)) => frets[a..=b].iter().filter(|f| f.is_none()).count(),
        _ => 0,
    }
}

/// The fingering for these frets, if it passes every rule.
fn check(
    frets: &[Option<u8>],
    open: &[u8],
    palette: &Palette,
    tone_of: &ToneMap,
    options: &GuitarOptions,
) -> Option<GuitarFingering> {
    let sounding: Vec<(usize, u8)> = frets
        .iter()
        .enumerate()
        .filter_map(|(s, f)| f.map(|f| (s, open[s] + f)))
        .collect();
    if sounding.len() < usize::from(options.min_strings) || inner_mutes(frets) > 1 {
        return None;
    }
    let fretted: Vec<u8> = frets.iter().flatten().copied().filter(|&f| f > 0).collect();
    if let (Some(&lo), Some(&hi)) = (fretted.iter().min(), fretted.iter().max())
        && hi - lo >= options.max_span
    {
        return None;
    }

    let mut by_pitch = sounding.clone();
    by_pitch.sort_by_key(|&(_, n)| n);
    let notes: Vec<u8> = by_pitch.iter().map(|&(_, n)| n).collect();
    let tones: Vec<Interval> = notes
        .iter()
        .map(|&n| tone_of.get(n))
        .collect::<Option<_>>()?;

    if !options
        .required
        .iter()
        .all(|r| r.satisfied(palette, &tones))
    {
        return None;
    }
    let lowest = tones[0];
    match palette.bass {
        Some(bass) => {
            if notes[0] % 12 != palette.pitch_class(bass) {
                return None;
            }
        }
        None => {
            let basic = [
                Some(Interval::ROOT),
                palette.third,
                palette.fifth,
                palette.seventh,
            ];
            if !basic.contains(&Some(lowest)) {
                return None;
            }
        }
    }

    let (fingers, barre) = assign_fingers(frets)?;
    Some(GuitarFingering {
        frets: frets.to_vec(),
        fingers,
        barre,
        names: tones.iter().map(|&t| palette.name(t)).collect(),
        notes,
        tones,
        position: fretted.iter().min().copied().unwrap_or(1),
    })
}

/// The fingering these frets make (a pinned fingering, say), checked against `chord`.
/// Fingers are left out (`None`) if the shape needs more than four.
pub fn fingering_from_frets(
    chord: &ChordSymbol,
    frets: &[Option<u8>],
    tuning: &[u8],
    capo: u8,
) -> (GuitarFingering, super::NotesCheck) {
    let mut sounding: Vec<u8> = frets
        .iter()
        .zip(tuning)
        .filter_map(|(f, &open)| f.map(|f| open.saturating_add(capo).saturating_add(f)))
        .collect();
    sounding.sort_unstable();
    let check = super::check_notes(chord, &sounding);
    let (fingers, barre) = assign_fingers(frets).unwrap_or((vec![None; frets.len()], None));
    let fretted = frets.iter().flatten().copied().filter(|&f| f > 0);
    let fingering = GuitarFingering {
        frets: frets.to_vec(),
        fingers,
        barre,
        notes: sounding,
        tones: check.tones.clone(),
        names: check.names.clone(),
        position: fretted.min().unwrap_or(1),
    };
    (fingering, check)
}

type Fingers = (Vec<Option<u8>>, Option<Barre>);

/// Fingers for the fretted notes, or `None` if more than four are needed.
fn assign_fingers(frets: &[Option<u8>]) -> Option<Fingers> {
    let mut fingers = vec![None; frets.len()];
    let fretted: Vec<(usize, u8)> = frets
        .iter()
        .enumerate()
        .filter_map(|(s, f)| f.filter(|&f| f > 0).map(|f| (s, f)))
        .collect();
    let Some(low) = fretted.iter().map(|&(_, f)| f).min() else {
        return Some((fingers, None));
    };
    let on_low: Vec<usize> = fretted
        .iter()
        .filter(|&&(_, f)| f == low)
        .map(|&(s, _)| s)
        .collect();
    let others = fretted.len() - on_low.len();

    let mut barre = None;
    if on_low.len() > 1 && others + on_low.len() > 4 {
        // The index finger must barre: everything under it must be fretted at or above it.
        let (from, to) = (on_low[0], *on_low.last().expect("not empty"));
        if frets[from..=to]
            .iter()
            .any(|f| !f.is_some_and(|f| f >= low))
        {
            return None;
        }
        if others > 3 {
            return None;
        }
        barre = Some(Barre {
            fret: low,
            from,
            to,
        });
    } else if fretted.len() > 4 {
        return None;
    }

    // Index on the lowest fret (all of it if barred), then fingers up by fret, string.
    let mut order = fretted.clone();
    order.sort_by_key(|&(s, f)| (f, s));
    let mut next = 1u8;
    for (s, f) in order {
        if barre.is_some() && f == low {
            fingers[s] = Some(1);
            next = 2;
            continue;
        }
        let by_fret = 1 + (f - low);
        let finger = next.max(by_fret).min(4);
        fingers[s] = Some(finger);
        next = finger + 1;
    }
    Some((fingers, barre))
}

/// Which tone each pitch class is in the chord: chord tones first, then tensions, then
/// the slash bass.
struct ToneMap([Option<Interval>; 12]);

impl ToneMap {
    fn new(palette: &Palette) -> Self {
        let mut map = [None; 12];
        for tone in palette.allowed().chain(palette.bass) {
            let pc = usize::from(palette.pitch_class(tone));
            if map[pc].is_none() {
                map[pc] = Some(tone);
            }
        }
        Self(map)
    }

    fn get(&self, note: u8) -> Option<Interval> {
        self.0[usize::from(note % 12)]
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::test_support::symbol_strategy;

    fn chord(symbol: &str) -> ChordSymbol {
        symbol.parse().unwrap()
    }

    /// Every fingering found (no limit), as diagrams.
    fn shapes(symbol: &str) -> Vec<String> {
        let all = GuitarOptions {
            limit: usize::MAX,
            ..GuitarOptions::default()
        };
        guitar_fingerings(&chord(symbol), &all, None)
            .iter()
            .map(|f| diagram(&f.frets))
            .collect()
    }

    /// `x32010` style, lowest string first (frets above 9 in parentheses).
    fn diagram(frets: &[Option<u8>]) -> String {
        frets
            .iter()
            .map(|f| match f {
                None => "x".to_owned(),
                Some(f) if *f < 10 => f.to_string(),
                Some(f) => format!("({f})"),
            })
            .collect()
    }

    #[test]
    fn finds_the_standard_jazz_shapes() {
        let g7 = shapes("G7");
        assert!(g7.contains(&"3x343x".to_owned()), "{g7:?}"); // root on 6th, shell
        let cmaj7 = shapes("Cmaj7");
        assert!(cmaj7.contains(&"x3545x".to_owned()), "{cmaj7:?}"); // root on 5th
        assert!(cmaj7.contains(&"x32000".to_owned()), "{cmaj7:?}"); // open
        let dm7 = shapes("Dm7");
        assert!(dm7.contains(&"x5756x".to_owned()), "{dm7:?}");
        let bø = shapes("Bø7");
        assert!(bø.contains(&"x2323x".to_owned()), "{bø:?}");
    }

    #[test]
    fn every_fingering_has_the_guide_tones() {
        let p = Palette::new(&chord("C7"));
        for f in guitar_fingerings(&chord("C7"), &GuitarOptions::default(), None) {
            assert!(f.tones.contains(&p.third.unwrap()) && f.tones.contains(&p.seventh.unwrap()));
        }
        // Colour tones: the 13 of Bb13 and the b9 of E7b9 are always there.
        for (symbol, colour) in [
            ("Bb13", Interval::new(13, 0)),
            ("E7b9", Interval::new(9, -1)),
        ] {
            for f in guitar_fingerings(&chord(symbol), &GuitarOptions::default(), None) {
                assert!(f.tones.contains(&colour), "{symbol}: {}", diagram(&f.frets));
            }
        }
    }

    #[test]
    fn barre_chords_use_the_index_finger() {
        let all = GuitarOptions {
            limit: usize::MAX,
            ..GuitarOptions::default()
        };
        let f = guitar_fingerings(&chord("F"), &all, None);
        let full = f
            .iter()
            .find(|f| diagram(&f.frets) == "133211")
            .expect("F barre");
        assert_eq!(
            full.barre,
            Some(Barre {
                fret: 1,
                from: 0,
                to: 5
            })
        );
        assert_eq!(
            full.fingers,
            [Some(1), Some(3), Some(4), Some(2), Some(1), Some(1)]
        );
    }

    #[test]
    fn slash_bass_is_lowest() {
        for f in guitar_fingerings(&chord("C/E"), &GuitarOptions::default(), None) {
            assert_eq!(f.notes[0] % 12, 4, "{}", diagram(&f.frets));
        }
        assert!(shapes("C/E").contains(&"032010".to_owned()));
    }

    #[test]
    fn voice_leading_prefers_nearby_shapes() {
        // Dm7 at the 5th fret (x5756x: D A C F), then G7.
        let dm7 = [50, 57, 60, 65];
        let led = &guitar_fingerings(&chord("G7"), &GuitarOptions::default(), Some(&dm7))[0];
        let alone = &guitar_fingerings(&chord("G7"), &GuitarOptions::default(), None)[0];
        let (d_led, d_alone) = (
            voice_leading_distance(&dm7, &led.notes),
            voice_leading_distance(&dm7, &alone.notes),
        );
        let what = format!(
            "{} ({d_led}) vs {} ({d_alone})",
            diagram(&led.frets),
            diagram(&alone.frets)
        );
        assert!((2..=7).contains(&led.position), "{what}");
        assert!(d_led <= d_alone, "{what}");
        assert!(d_led <= 6, "{what}");
    }

    #[test]
    fn capo_and_tuning() {
        let capo = GuitarOptions {
            capo: 2,
            limit: usize::MAX,
            ..GuitarOptions::default()
        };
        // With a capo at 2, an "open C shape" sounds D.
        let d = guitar_fingerings(&chord("D"), &capo, None);
        assert!(d.iter().any(|f| diagram(&f.frets) == "x32010"));
        let drop_d = GuitarOptions {
            tuning: vec![38, 45, 50, 55, 59, 64],
            limit: usize::MAX,
            ..GuitarOptions::default()
        };
        let d = guitar_fingerings(&chord("D"), &drop_d, None);
        assert!(d.iter().any(|f| diagram(&f.frets) == "000232"));
    }

    #[test]
    fn too_many_written_tones_let_the_colour_go() {
        // Found by the proptest: neither fits its colour tones in three frets.
        for (symbol, capo) in [("Bbaug7add9add13/Bb", 2), ("Bm(add9)-9/E", 4)] {
            let options = GuitarOptions {
                capo,
                max_span: 3,
                ..GuitarOptions::default()
            };
            let c = chord(symbol);
            let palette = Palette::new(&c);
            let found = guitar_fingerings(&c, &options, None);
            assert!(!found.is_empty(), "{symbol}");
            for f in &found {
                assert!(Role::Third.satisfied(&palette, &f.tones), "{symbol}");
                assert!(Role::Seventh.satisfied(&palette, &f.tones), "{symbol}");
                assert_eq!(f.notes[0] % 12, palette.pitch_class(palette.bass.unwrap()));
            }
        }
        // A chord whose colour fits keeps it.
        let c = chord("G7b9");
        let palette = Palette::new(&c);
        assert!(
            guitar_fingerings(&c, &GuitarOptions::default(), None)
                .iter()
                .all(|f| Role::Colour.satisfied(&palette, &f.tones))
        );
    }

    fn options_strategy() -> impl Strategy<Value = GuitarOptions> {
        (0u8..5, 3u8..6, prop::bool::ANY).prop_map(|(capo, span, drop_d)| GuitarOptions {
            capo,
            max_span: span,
            tuning: if drop_d {
                vec![38, 45, 50, 55, 59, 64]
            } else {
                STANDARD_TUNING.to_vec()
            },
            ..GuitarOptions::default()
        })
    }

    proptest! {
        // Each case searches the whole neck; 128 keeps `cargo test` quick. For a deeper
        // run: PROPTEST_CASES=2000 cargo test --release -p guidetone-theory-core.
        #![proptest_config(ProptestConfig::with_cases(
            std::env::var("PROPTEST_CASES").ok().and_then(|n| n.parse().ok()).unwrap_or(128)
        ))]

        #[test]
        fn fingerings_keep_the_rules(input in symbol_strategy(), options in options_strategy()) {
            let Ok(chord) = input.parse::<ChordSymbol>() else { return Ok(()) };
            let palette = Palette::new(&chord);
            let found = guitar_fingerings(&chord, &options, None);
            // A 3-fret hand can't always hold an awkward slash chord (`Cmno5/E` with the
            // capo at 3); the chart then shows no diagram. From 4 frets, everything fits.
            prop_assert!(!found.is_empty() || options.max_span < 4, "no fingering for {}", input);
            for f in &found {
                let what = format!("{input} {}", diagram(&f.frets));
                let fretted: Vec<u8> = f.frets.iter().flatten().copied().filter(|&x| x > 0).collect();
                if let (Some(lo), Some(hi)) = (fretted.iter().min(), fretted.iter().max()) {
                    prop_assert!(hi - lo < options.max_span, "span: {}", what);
                }
                prop_assert!(fretted.iter().all(|&x| x <= options.max_fret), "fret: {}", what);
                prop_assert!(f.notes.len() >= usize::from(options.min_strings), "strings: {}", what);
                for role in options.required.iter().filter(|&&r| r != Role::Colour) {
                    prop_assert!(role.satisfied(&palette, &f.tones), "missing {:?}: {}", role, what);
                }
                // Colour tones are let go only when no fingering has them all.
                if found.iter().any(|g| Role::Colour.satisfied(&palette, &g.tones)) {
                    prop_assert!(Role::Colour.satisfied(&palette, &f.tones), "missing colour: {}", what);
                }
                for (&n, &t) in f.notes.iter().zip(&f.tones) {
                    prop_assert_eq!(n % 12, palette.pitch_class(t), "pitch: {}", what);
                    let bass = palette.bass.is_some_and(|b| b == t);
                    prop_assert!(palette.allows(t) || bass, "{} not allowed: {}", t, what);
                }
                if let Some(b) = palette.bass {
                    prop_assert_eq!(f.notes[0] % 12, palette.pitch_class(b), "bass: {}", what);
                }
                let tensions = f.tones.iter()
                    .filter(|t| !palette.tones.contains(t) && palette.bass != Some(**t))
                    .count();
                prop_assert!(tensions <= usize::from(options.max_tensions), "tensions: {}", what);
                prop_assert!(f.fingers.iter().flatten().all(|&x| (1..=4).contains(&x)), "fingers: {}", what);
                let used: BTreeSet<u8> = f.fingers.iter().flatten().copied().collect();
                let fingered = f.fingers.iter().flatten().count();
                prop_assert!(fingered <= 4 || f.barre.is_some(), "too many fingers: {}", what);
                prop_assert!(used.len() <= 4);
            }
        }
    }
}

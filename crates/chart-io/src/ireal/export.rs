//! Writing a song as an `irealb://` link.
//!
//! - **Fields:** title (a leading article moved last: `Girl From Ipanema, The`),
//!   composer as "Last First" for two words, style (Medium Swing if none), key (`G-`),
//!   the obfuscated chart, then tempo.
//! - **Sections** are written in the order the form plays them, each starting with its
//!   rehearsal mark: `*A`–`*D` from the label or key, `*i` for an intro and `*V` for a
//!   verse. A section with none of those gets its label as staff text, and is reported.
//! - **Repeats:** when the form plays a section as many times in a row as it has
//!   endings, it is written once as `{ … N1 … } N2 …`. Two plays of a section without
//!   endings become `{ … }`. Every other play is written out, bars plus that pass's
//!   ending, which is how iReal charts write the last A of an AABA.
//! - **Bars:** each chord takes as many cells as beats (`C7 F7 ` for two beats each, `,`
//!   between one-beat chords). A bar the same as the one before is `x` (but not first
//!   in an ending), and an empty bar is N.C.
//! - **Chords** are rebuilt from their parts in iReal's code (`^7`, `-`, `h7`, `o7`,
//!   `69`, `alt`, `sus`). A chord that doesn't parse is written as it stands, and parts
//!   iReal has no code for (omitted tones, alterations on a plain triad) are left out;
//!   both are reported.

use guidetone_chart_model::{Bar, Song, TimeSignature};
use guidetone_theory_core::{ChordSymbol, Key, Mode};

use super::obfuscation::{self, PREFIX};
use crate::{BarPlace, Export, Note};

/// The song as an `irealb://` link.
pub fn link(song: &Song) -> Export {
    let mut notes = Vec::new();
    let meta = &song.meta;
    let key = key(&meta.key, &mut notes);
    let chart = chart(song, &mut notes);
    let style = if meta.style.trim().is_empty() {
        "Medium Swing"
    } else {
        meta.style.trim()
    };
    let fields = [
        title(&meta.title),
        composer(&meta.composer),
        String::new(),
        style.to_owned(),
        key,
        String::new(),
        format!("{PREFIX}{}", obfuscation::scramble(&abbreviate(&chart))),
        String::new(),
        meta.tempo.unwrap_or(0).to_string(),
        "0".to_owned(),
    ];
    Export {
        text: format!("irealb://{}", percent_encode(&fields.join("="))),
        notes,
    }
}

/// `The Girl From Ipanema` → `Girl From Ipanema, The`. Never empty: an empty field
/// next to another would read as the `===` between songs.
fn title(t: &str) -> String {
    let t = t.trim();
    if t.is_empty() {
        return "Untitled".to_owned();
    }
    for article in ["The", "A", "An"] {
        if let Some(rest) = t.strip_prefix(article).and_then(|r| r.strip_prefix(' '))
            && !rest.trim().is_empty()
        {
            return format!("{}, {article}", rest.trim());
        }
    }
    t.to_owned()
}

/// `Joseph Kosma` → `Kosma Joseph`; anything but two words as written; none is iReal's
/// `Composer Unknown`.
fn composer(c: &str) -> String {
    let words: Vec<&str> = c.split_whitespace().collect();
    match words[..] {
        [] => super::NO_COMPOSER.to_owned(),
        [first, last] => format!("{last} {first}"),
        _ => words.join(" "),
    }
}

/// `G minor` → `G-`, `Bb major` → `Bb`. A key that doesn't read becomes C, reported.
fn key(k: &str, notes: &mut Vec<Note>) -> String {
    match Key::parse(k) {
        Ok(key) => {
            let tonic = key.tonic.to_string();
            match key.mode {
                Mode::Major => tonic,
                Mode::Minor => format!("{tonic}-"),
            }
        }
        Err(_) => {
            if !k.trim().is_empty() {
                notes.push(song_note(format!(
                    "The key “{k}” can’t be written for iReal Pro; it is set to C."
                )));
            }
            "C".to_owned()
        }
    }
}

fn song_note(message: String) -> Note {
    Note { bar: None, message }
}

/// The readable chart (before abbreviating and scrambling).
fn chart(song: &Song, notes: &mut Vec<Note>) -> String {
    let mut out = String::new();
    let time = song.meta.time_signature.parse::<TimeSignature>().ok();
    match time.and_then(time_code) {
        Some(code) => out.push_str(&code),
        None => notes.push(song_note(format!(
            "iReal Pro has no {} time signature; the chart is written without one.",
            song.meta.time_signature
        ))),
    }
    let mut passes: std::collections::BTreeMap<&str, usize> = Default::default();
    let mut i = 0;
    let mut first = true;
    while i < song.form.len() {
        let key = song.form[i].as_str();
        let Some(section) = song.sections.get(key) else {
            i += 1;
            continue;
        };
        let run = song.form[i..].iter().take_while(|k| *k == key).count();
        let pass = passes.entry(key).or_default();
        let endings = section.endings.len();
        let mark = mark(key, &section.label);
        if mark.is_none() {
            notes.push(song_note(format!(
                "iReal Pro has no rehearsal mark for section “{}”; its name is written as \
                 text.",
                section.label
            )));
        }
        let mut open = |out: &mut String, repeat: bool| {
            if !first {
                out.push(' ');
            }
            first = false;
            match mark {
                Some(m) => {
                    out.push('*');
                    out.push(m);
                }
                None => out.push_str(&format!("<{}>", section.label)),
            }
            out.push(if repeat { '{' } else { '[' });
        };
        let place = |ending: Option<usize>, index: usize| BarPlace {
            section: key.to_owned(),
            ending: ending.map(crate::index_u32),
            index: crate::index_u32(index),
        };
        let mut writer = Bars::default();
        // Only a marked section can come back as a repeat: an unmarked one joins the
        // section before it when read again.
        let (plays, written) = if mark.is_some() && *pass == 0 && endings >= 2 && run >= endings {
            open(&mut out, true);
            let body: Vec<_> = section.bars.iter().enumerate().collect();
            writer.write(&mut out, &body, None, &place, notes);
            for (n, ending) in section.endings.iter().enumerate() {
                if n == 0 {
                    out.push('|');
                }
                out.push_str(&format!("N{}", n + 1));
                writer.last = None;
                let bars: Vec<_> = ending.bars.iter().enumerate().collect();
                writer.write(&mut out, &bars, Some(n), &place, notes);
                out.push(if n + 1 < endings { '}' } else { ']' });
            }
            (endings, true)
        } else if mark.is_some() && endings == 0 && run >= 2 {
            open(&mut out, true);
            let body: Vec<_> = section.bars.iter().enumerate().collect();
            writer.write(&mut out, &body, None, &place, notes);
            out.push('}');
            (2, true)
        } else {
            (1, false)
        };
        if !written {
            open(&mut out, false);
            let body: Vec<_> = section.bars.iter().enumerate().collect();
            writer.write(&mut out, &body, None, &place, notes);
            if endings > 0 {
                out.push('|');
                let n = (*pass).min(endings - 1);
                let bars: Vec<_> = section.endings[n].bars.iter().enumerate().collect();
                writer.write(&mut out, &bars, Some(n), &place, notes);
            }
            out.push(']');
        }
        *pass += plays;
        i += plays;
    }
    if out.ends_with(']') {
        out.pop();
    }
    out.push('Z');
    out
}

/// `T44`; 12/8 is `T12`. `None` for meters iReal Pro doesn't have.
fn time_code(t: TimeSignature) -> Option<String> {
    match (t.beats, t.unit) {
        (12, 8) => Some("T12".to_owned()),
        (b @ 2..=7, 4) | (b @ 2..=3, 2) | (b @ (5..=7 | 9), 8) => Some(format!("T{b}{}", t.unit)),
        _ => None,
    }
}

/// The rehearsal mark for a section, from its label or key.
fn mark(key: &str, label: &str) -> Option<char> {
    [label, key].iter().find_map(|name| {
        let lower = name.trim().to_lowercase();
        if lower.starts_with("intro") {
            Some('i')
        } else if lower.starts_with("verse") {
            Some('V')
        } else {
            let first = name.trim().chars().next()?;
            let rest = &name.trim()[first.len_utf8()..];
            let short = rest.is_empty() || rest.chars().all(|c| c.is_ascii_digit());
            (short && matches!(first, 'A'..='D')).then_some(first)
        }
    })
}

/// Writes bars, remembering the last one so a repeat can be `x`.
#[derive(Default)]
struct Bars<'a> {
    last: Option<&'a Bar>,
}

impl<'a> Bars<'a> {
    fn write(
        &mut self,
        out: &mut String,
        bars: &[(usize, &'a Bar)],
        ending: Option<usize>,
        place: &dyn Fn(Option<usize>, usize) -> BarPlace,
        notes: &mut Vec<Note>,
    ) {
        for (k, (index, bar)) in bars.iter().enumerate() {
            if k > 0 {
                out.push('|');
            }
            let same = self.last.is_some_and(|last| {
                !bar.chords.is_empty()
                    && last.chords.len() == bar.chords.len()
                    && last
                        .chords
                        .iter()
                        .zip(&bar.chords)
                        .all(|(a, b)| a.symbol == b.symbol && a.beats == b.beats)
            });
            if same {
                out.push_str(" x  ");
            } else if bar.chords.is_empty() {
                out.push_str("n   ");
            } else {
                for (c, chord) in bar.chords.iter().enumerate() {
                    let (symbol, problem) = ireal_symbol(&chord.symbol);
                    if let Some(message) = problem {
                        notes.push(Note {
                            bar: Some(place(ending, *index)),
                            message,
                        });
                    }
                    out.push_str(&symbol);
                    let cells = chord.beats.max(1) - 1;
                    out.extend(std::iter::repeat_n(' ', cells as usize));
                    if cells == 0 && c + 1 < bar.chords.len() {
                        out.push(',');
                    }
                }
            }
            self.last = Some(bar);
        }
    }
}

/// The chord in iReal's code, and why it isn't exact if it isn't.
fn ireal_symbol(symbol: &str) -> (String, Option<String>) {
    let Ok(chord) = ChordSymbol::parse(symbol) else {
        let written: String = symbol.chars().filter(|c| !c.is_whitespace()).collect();
        return (
            written,
            Some(format!(
                "“{symbol}” can’t be read, so it is written as it stands."
            )),
        );
    };
    let p = chord.parts();
    let mut q = String::new();
    let mut lost: Vec<String> = Vec::new();
    q.push_str(match p.quality.as_str() {
        "m" => "-",
        "dim" => "o",
        "ø" => "h",
        "+" => "+",
        "5" => "5",
        _ => "",
    });
    if !p.major_seventh.is_empty() {
        q.push('^');
    }
    q.push_str(match p.extension.as_str() {
        "6/9" => "69",
        e => e,
    });
    let plain_triad = p.extension.is_empty() && p.major_seventh.is_empty();
    match (plain_triad, p.quality.as_str(), &p.alterations[..]) {
        (_, _, []) => {}
        (true, "", [a]) if a == "#5" => q.push('+'),
        (true, "m", [a]) if a == "b13" => q.push_str("b6"),
        (true, "m", [a]) if a == "#5" => q.push_str("#5"),
        (true, _, alterations) => lost.push(alterations.join("")),
        (false, _, alterations) => q.push_str(&alterations.concat()),
    }
    if p.alt {
        q.push_str("alt");
    }
    match p.sus.as_deref() {
        Some("sus2") if q.is_empty() => q.push('2'),
        Some(_) => q.push_str("sus"),
        None => {}
    }
    for added in &p.added {
        q.push_str("add");
        q.push_str(added);
    }
    if !p.omitted.is_empty() {
        lost.extend(p.omitted.iter().map(|o| format!("no{o}")));
    }
    let mut out = format!("{}{q}", p.root);
    if let Some(bass) = &p.bass {
        out.push('/');
        out.push_str(bass);
    }
    let problem = (!lost.is_empty()).then(|| {
        format!(
            "iReal Pro has no way to write “{}” in “{symbol}”; it is written as {out}.",
            lost.join(", ")
        )
    });
    (out, problem)
}

/// The run-length codes iReal Pro writes: `XyQ` three empty cells, `LZ` ` |`, `Kcl`
/// `| x`.
fn abbreviate(chart: &str) -> String {
    chart
        .replace("| x", "Kcl")
        .replace(" |", "LZ")
        .replace("   ", "XyQ")
}

/// Everything but letters, digits and `-_.~` as `%XX`.
fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3 / 2);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols() {
        let cases = [
            ("Cmaj7", "C^7"),
            ("CΔ9", "C^9"),
            ("Cm7", "C-7"),
            ("CmMaj7", "C-^7"),
            ("Cm7b5", "C-7b5"),
            ("Cø7", "Ch7"),
            ("Cdim7", "Co7"),
            ("Cdim", "Co"),
            ("C6/9", "C69"),
            ("Cm6", "C-6"),
            ("C7alt", "C7alt"),
            ("C7b9#11", "C7b9#11"),
            ("C7sus4", "C7sus"),
            ("C13sus4b9", "C13b9sus"),
            ("Csus2", "C2"),
            ("Cadd9", "Cadd9"),
            ("C+", "C+"),
            ("C(#5)", "C+"),
            ("Cm(b13)", "C-b6"),
            ("C5", "C5"),
            ("Bbm7/F", "Bb-7/F"),
            ("F#7", "F#7"),
        ];
        for (ours, ireal) in cases {
            assert_eq!(ireal_symbol(ours), (ireal.to_owned(), None), "{ours}");
        }
        let (written, problem) = ireal_symbol("C(b5)");
        assert_eq!(written, "C");
        assert!(problem.is_some());
        let (written, problem) = ireal_symbol("H7");
        assert_eq!(written, "H7");
        assert!(problem.is_some());
    }

    #[test]
    fn meta() {
        assert_eq!(title("The Girl From Ipanema"), "Girl From Ipanema, The");
        assert_eq!(title("Theme"), "Theme");
        assert_eq!(title("A"), "A");
        assert_eq!(composer("Joseph Kosma"), "Kosma Joseph");
        let mut notes = Vec::new();
        assert_eq!(key("G minor", &mut notes), "G-");
        assert_eq!(key("Bb", &mut notes), "Bb");
        assert_eq!(notes, []);
        assert_eq!(key("", &mut notes), "C");
        assert_eq!(notes, [], "no key is no surprise");
        assert_eq!(key("Q lydian", &mut notes), "C");
        assert_eq!(notes.len(), 1);
    }

    #[test]
    fn marks() {
        assert_eq!(mark("A", "A"), Some('A'));
        assert_eq!(mark("A2", "A"), Some('A'));
        assert_eq!(mark("B", "Bridge"), Some('B'));
        assert_eq!(mark("I", "Intro"), Some('i'));
        assert_eq!(mark("V", "Verse"), Some('V'));
        assert_eq!(mark("E", "E"), None);
        assert_eq!(mark("Coda", "Coda"), None);
    }

    #[test]
    fn time_codes() {
        let t = |s: &str| time_code(s.parse().unwrap());
        assert_eq!(t("4/4").as_deref(), Some("T44"));
        assert_eq!(t("3/4").as_deref(), Some("T34"));
        assert_eq!(t("12/8").as_deref(), Some("T12"));
        assert_eq!(t("6/8").as_deref(), Some("T68"));
        assert_eq!(t("11/8"), None);
    }
}

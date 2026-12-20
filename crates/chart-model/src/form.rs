//! Performance order: expanding the form, with endings, into a sequence of bars.

use std::collections::HashMap;

use crate::song::{Bar, Song};

/// One bar as it is played.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayedBar<'a> {
    /// Section key from the form.
    pub section: &'a str,
    /// How many times this section had already been played (0 on its first pass).
    pub pass: usize,
    /// `Some(n)` if the bar comes from `endings[n]` of the section.
    pub ending: Option<usize>,
    pub bar: &'a Bar,
}

impl Song {
    /// Bars in the order the form plays them. On its Nth pass a section plays its bars,
    /// then `endings[N]`, or its last ending once it runs out. With form A A B A and two A
    /// endings: A + 1st ending, A + 2nd ending, B, A + 2nd ending.
    ///
    /// Form entries naming a missing section are skipped; [`Song::validate`] reports them.
    pub fn played_bars(&self) -> Vec<PlayedBar<'_>> {
        let mut passes: HashMap<&str, usize> = HashMap::new();
        let mut out = Vec::new();
        for key in &self.form {
            let Some(section) = self.sections.get(key) else {
                continue;
            };
            let counter = passes.entry(key).or_insert(0);
            let pass = *counter;
            *counter += 1;

            out.extend(section.bars.iter().map(|bar| PlayedBar {
                section: key,
                pass,
                ending: None,
                bar,
            }));
            if let Some(last) = section.endings.len().checked_sub(1) {
                let n = pass.min(last);
                out.extend(section.endings[n].bars.iter().map(|bar| PlayedBar {
                    section: key,
                    pass,
                    ending: Some(n),
                    bar,
                }));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChordEvent, ChordId, Ending, Section};

    fn bar(symbol: &str) -> Bar {
        Bar {
            chords: vec![ChordEvent::new(
                ChordId::new(symbol.to_lowercase()),
                symbol,
                4,
            )],
            ..Bar::default()
        }
    }

    fn section(bars: &[&str], endings: &[&[&str]]) -> Section {
        Section {
            label: String::new(),
            bars: bars.iter().map(|s| bar(s)).collect(),
            endings: endings
                .iter()
                .map(|e| Ending {
                    bars: e.iter().map(|s| bar(s)).collect(),
                    ..Ending::default()
                })
                .collect(),
            ..Section::default()
        }
    }

    fn played(song: &Song) -> Vec<String> {
        song.played_bars()
            .iter()
            .map(|p| {
                let symbol = &p.bar.chords[0].symbol;
                match p.ending {
                    Some(n) => format!("{}{}:{symbol}[{}]", p.section, p.pass, n + 1),
                    None => format!("{}{}:{symbol}", p.section, p.pass),
                }
            })
            .collect()
    }

    #[test]
    fn endings_follow_pass_count_and_last_one_repeats() {
        let mut song = Song::new("x");
        song.form = ["A", "A", "B", "A"].map(String::from).to_vec();
        song.sections
            .insert("A".into(), section(&["C", "D"], &[&["G1"], &["G2"]]));
        song.sections.insert("B".into(), section(&["E"], &[]));
        assert_eq!(
            played(&song),
            [
                "A0:C", "A0:D", "A0:G1[1]", "A1:C", "A1:D", "A1:G2[2]", "B0:E", "A2:C", "A2:D",
                "A2:G2[2]",
            ]
        );
    }

    #[test]
    fn missing_sections_are_skipped() {
        let mut song = Song::new("x");
        song.form = ["A", "Z", "A"].map(String::from).to_vec();
        song.sections.insert("A".into(), section(&["C"], &[]));
        assert_eq!(played(&song), ["A0:C", "A1:C"]);
    }
}

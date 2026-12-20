//! Edited chart text applied to an existing song.
//!
//! Text has no chord ids, voicing overrides or unknown fields, so reading it on its own
//! would lose them. [`Song::with_chart_text`] reads the text and then carries those over
//! from the song it is a new version of, wherever the text still has the same thing.

use std::collections::BTreeSet;

use super::ChartParseError;
use crate::id::ChordId;
use crate::song::{Bar, Song};

impl Song {
    /// Reads `text` as the new content of this song. Kept from `self`:
    /// - the song's id, schema version and unknown fields, and meta's unknown fields;
    /// - for each section key still in the text, the section's unknown fields, and its
    ///   endings' by position;
    /// - for bars that line up (see below), the bar's unknown fields and its chords' ids
    ///   and unknown fields, chord by chord in order;
    /// - voicing overrides of every chord whose id was kept.
    ///
    /// Bars line up within one section's bars or one ending: unchanged bars are matched
    /// by alignment (a longest common subsequence), so inserting or deleting a bar
    /// doesn't move the others' ids. Between two matched bars, if the text has as many
    /// bars as before, they were respelled and are paired in order, which keeps ids as
    /// the bar editor does.
    ///
    /// Other chords get ids from `next_id`, skipping any id this song has ever used here
    /// (ids are never reused). `next_id` must keep producing new ids.
    pub fn with_chart_text(
        &self,
        text: &str,
        mut next_id: impl FnMut() -> ChordId,
    ) -> Result<Song, ChartParseError> {
        let mut song = Song::from_chart_text(text, self.id.clone(), || ChordId::new(""))?;
        song.schema_version = self.schema_version;
        song.extra = self.extra.clone();
        song.meta.extra = self.meta.extra.clone();

        let mut kept = BTreeSet::new();
        for (key, section) in &mut song.sections {
            let Some(old) = self.sections.get(key) else {
                continue;
            };
            section.extra = old.extra.clone();
            adopt(&mut section.bars, &old.bars, &mut kept);
            for (ending, old) in section.endings.iter_mut().zip(&old.endings) {
                ending.extra = old.extra.clone();
                adopt(&mut ending.bars, &old.bars, &mut kept);
            }
        }

        let mut taken: BTreeSet<ChordId> = self.chord_events().map(|c| c.id.clone()).collect();
        for section in song.sections.values_mut() {
            let bars = section
                .bars
                .iter_mut()
                .chain(section.endings.iter_mut().flat_map(|e| &mut e.bars));
            for chord in bars.flat_map(|b| &mut b.chords) {
                if chord.id.as_str().is_empty() {
                    chord.id = loop {
                        let id = next_id();
                        if taken.insert(id.clone()) {
                            break id;
                        }
                    };
                }
            }
        }

        song.voicing_overrides = self
            .voicing_overrides
            .iter()
            .filter(|(id, _)| kept.contains(*id))
            .map(|(id, v)| (id.clone(), v.clone()))
            .collect();
        Ok(song)
    }
}

/// What a bar plays, for matching.
fn same(a: &Bar, b: &Bar) -> bool {
    a.chords.len() == b.chords.len()
        && a.chords
            .iter()
            .zip(&b.chords)
            .all(|(x, y)| x.symbol == y.symbol && x.beats == y.beats)
}

/// Carries ids and unknown fields from `old` bars to the `new` bars they line up with.
fn adopt(new: &mut [Bar], old: &[Bar], kept: &mut BTreeSet<ChordId>) {
    let mut pairs = Vec::new();
    let mut last = (0, 0);
    for (n, o) in common_subsequence(new, old)
        .into_iter()
        .chain([(new.len(), old.len())])
    {
        // A gap of the same length on both sides: the bars were respelled in place.
        if n - last.0 == o - last.1 {
            pairs.extend((last.0..n).zip(last.1..o));
        }
        if n < new.len() {
            pairs.push((n, o));
        }
        last = (n + 1, o + 1);
    }
    for (n, o) in pairs {
        let (bar, old) = (&mut new[n], &old[o]);
        bar.extra = old.extra.clone();
        for (chord, old) in bar.chords.iter_mut().zip(&old.chords) {
            chord.id = old.id.clone();
            chord.extra = old.extra.clone();
            kept.insert(old.id.clone());
        }
    }
}

/// Index pairs of a longest common subsequence of equal bars, in order.
fn common_subsequence(new: &[Bar], old: &[Bar]) -> Vec<(usize, usize)> {
    let (n, m) = (new.len(), old.len());
    // lengths[i][j]: LCS length of new[i..] and old[j..].
    let mut lengths = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lengths[i][j] = if same(&new[i], &old[j]) {
                lengths[i + 1][j + 1] + 1
            } else {
                lengths[i + 1][j].max(lengths[i][j + 1])
            };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < n && j < m {
        if same(&new[i], &old[j]) {
            out.push((i, j));
            i += 1;
            j += 1;
        } else if lengths[i + 1][j] >= lengths[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// n0000000, n0000001, … (distinct from the test song's ids).
    fn fresh() -> impl FnMut() -> ChordId {
        let mut n = 0;
        move || {
            n += 1;
            ChordId::new(format!("n{:07}", n - 1))
        }
    }

    fn base() -> Song {
        let text =
            "title: T\nform: A A\n\n[A]\n| Cm7 | F7 | Bbmaj7 | Ebmaj7 |\n1. | G7 |\n2. | Bb6 |\n";
        let mut n = 0;
        let mut song = Song::from_chart_text(text, "song-id", || {
            n += 1;
            ChordId::new(format!("a{:07}", n - 1))
        })
        .unwrap();
        // a0000000 Cm7, a0000001 F7, a0000002 Bbmaj7, a0000003 Ebmaj7, a0000004 G7, a0000005 Bb6
        for id in ["a0000001", "a0000003"] {
            let pin = crate::VoicingPin {
                piano: Some(crate::PianoPin {
                    notes: vec![60, 64],
                    template: Some(id.to_owned()),
                    ..crate::PianoPin::default()
                }),
                ..crate::VoicingPin::default()
            };
            song.voicing_overrides.insert(ChordId::new(id), pin);
        }
        song.extra.insert("future".into(), json!(1));
        song.sections.get_mut("A").unwrap().bars[1]
            .extra
            .insert("mark".into(), json!("segno"));
        song
    }

    fn ids(song: &Song) -> Vec<&str> {
        song.chord_events().map(|c| c.id.as_str()).collect()
    }

    #[test]
    fn unchanged_text_gives_the_same_song() {
        let song = base();
        let text = song.to_chart_text().unwrap();
        assert_eq!(song.with_chart_text(&text, fresh()).unwrap(), song);
    }

    #[test]
    fn inserting_a_bar_keeps_every_other_id() {
        let song = base();
        let text = song
            .to_chart_text()
            .unwrap()
            .replace("| Cm7 | F7 |", "| Dm7 | Cm7 | F7 |");
        let new = song.with_chart_text(&text, fresh()).unwrap();
        assert_eq!(
            ids(&new),
            [
                "n0000000", "a0000000", "a0000001", "a0000002", "a0000003", "a0000004", "a0000005"
            ]
        );
        assert_eq!(new.voicing_overrides, song.voicing_overrides);
        assert_eq!(new.sections["A"].bars[2].extra["mark"], "segno");
        assert_eq!(new.extra["future"], 1);
    }

    #[test]
    fn respelling_keeps_ids_in_order() {
        let song = base();
        let text = song
            .to_chart_text()
            .unwrap()
            .replace("| F7 |", "| F7b9 Bb7 |");
        let new = song.with_chart_text(&text, fresh()).unwrap();
        let bar = &new.sections["A"].bars[1];
        assert_eq!(bar.chords[0].id.as_str(), "a0000001");
        assert_eq!(bar.chords[0].symbol, "F7b9");
        assert_eq!(bar.chords[1].id.as_str(), "n0000000");
        assert!(
            new.voicing_overrides
                .contains_key(&ChordId::new("a0000001"))
        );
    }

    #[test]
    fn deleted_chords_lose_overrides_and_their_ids_are_not_reused() {
        let song = base();
        let text = song
            .to_chart_text()
            .unwrap()
            .replace(" Ebmaj7 |", "")
            .replace("| G7 |", "| C7 |")
            .replace("| Bb6 |", "| Bb6 | Gm7 |");
        // The first fresh id would collide with the deleted chord's: it is skipped.
        let mut offered = vec![ChordId::new("zzzzzzzz"), ChordId::new("a0000003")];
        let new = song
            .with_chart_text(&text, move || offered.pop().unwrap())
            .unwrap();
        assert_eq!(new.sections["A"].bars.len(), 3);
        assert_eq!(
            new.voicing_overrides
                .keys()
                .map(ChordId::as_str)
                .collect::<Vec<_>>(),
            ["a0000001"]
        );
        // Ending 1 was respelled in place: G7 → C7 keeps its id.
        assert_eq!(
            new.sections["A"].endings[0].bars[0].chords[0].id.as_str(),
            "a0000004"
        );
        // The new Gm7 skipped the offered "a0000003", which the deleted Ebmaj7 had.
        assert_eq!(
            new.sections["A"].endings[1].bars[1].chords[0].id.as_str(),
            "zzzzzzzz"
        );
    }

    #[test]
    fn a_renamed_section_starts_fresh() {
        let song = base();
        let text = song
            .to_chart_text()
            .unwrap()
            .replace("[A]", "[B]")
            .replace("form: A A", "form: B B");
        let new = song.with_chart_text(&text, fresh()).unwrap();
        assert!(ids(&new).iter().all(|id| id.starts_with('n')));
        assert!(new.voicing_overrides.is_empty());
    }

    #[test]
    fn parse_errors_come_back() {
        let err = base()
            .with_chart_text("title: T\n[A]\n| A B C |\n", fresh())
            .unwrap_err();
        assert_eq!(err.line, 3);
    }
}

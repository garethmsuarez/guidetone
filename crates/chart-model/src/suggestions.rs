//! Reharmonization suggestions for selected chords of a song. Each suggestion replaces
//! some chords, each with one or more chords filling exactly its beats, so bars keep
//! their length. Nothing here changes the song: accepting is the app's (undoable) edit.

use serde::Serialize;

use guidetone_theory_core::{Context, analyze, next_chords, rule, suggest};

use crate::analysis::{SectionKeys, passages};
use crate::id::ChordId;
use crate::song::Song;
use crate::text::BarChord;

/// One suggestion, ready to preview and apply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SuggestionView {
    /// Rule id: `tritone_sub`.
    pub rule: String,
    /// `Tritone substitution`.
    pub rule_name: String,
    pub description: String,
    /// For players who want something bolder (Coltrane changes).
    pub advanced: bool,
    /// `Db7 for G7`.
    pub title: String,
    pub edits: Vec<EditView>,
}

/// Replace the chord `chord_id` with `chords`, whose beats add up to its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct EditView {
    pub chord_id: ChordId,
    /// The symbol being replaced, as written.
    pub before: String,
    pub chords: Vec<BarChord>,
}

/// Suggestions for the chords `selection` (usually one bar's), in the context of where
/// they are first played. Chords the form never plays are taken in their section. The
/// selection counts from its first chord through the run of selected chords after it.
pub fn song_suggestions(song: &Song, selection: &[ChordId]) -> Vec<SuggestionView> {
    let keys = SectionKeys::of(song);
    for passage in passages(song, &keys) {
        let (events, chords, _) = passage.chords();
        let Some(start) = events.iter().position(|e| selection.contains(&e.id)) else {
            continue;
        };
        let len = events[start..]
            .iter()
            .take_while(|e| selection.contains(&e.id))
            .count();
        let analysis = analyze(&chords, passage.looped);
        let cx = Context {
            chords: &chords,
            analysis: &analysis,
            selection: start..start + len,
            looped: passage.looped,
        };
        return suggest(&cx)
            .into_iter()
            .map(|s| {
                let rule = rule(s.rule).expect("suggestions come from registered rules");
                SuggestionView {
                    rule: s.rule.to_owned(),
                    rule_name: rule.name().to_owned(),
                    description: rule.description().to_owned(),
                    advanced: rule.advanced(),
                    title: s.title,
                    edits: s
                        .edits
                        .into_iter()
                        .map(|e| EditView {
                            chord_id: events[e.index].id.clone(),
                            before: events[e.index].symbol.clone(),
                            chords: e
                                .chords
                                .into_iter()
                                .map(|r| BarChord {
                                    symbol: r.symbol.to_string(),
                                    beats: r.beats,
                                })
                                .collect(),
                        })
                        .collect(),
                }
            })
            .collect();
    }
    Vec::new()
}

/// A chord that could come next, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct NextChordView {
    pub symbol: String,
    /// `resolves down a 5th`.
    pub reason: String,
}

/// Chords that could follow the chord `after`, from what it does where it is first
/// played (or in its section, if the form never plays it). Most usual first.
pub fn song_next_chords(song: &Song, after: &ChordId) -> Vec<NextChordView> {
    let keys = SectionKeys::of(song);
    for passage in passages(song, &keys) {
        let (events, chords, _) = passage.chords();
        let Some(index) = events.iter().position(|e| &e.id == after) else {
            continue;
        };
        let analysis = analyze(&chords, passage.looped);
        return next_chords(&chords, &analysis, index)
            .into_iter()
            .map(|n| NextChordView {
                symbol: n.symbol.to_string(),
                reason: n.reason.to_owned(),
            })
            .collect();
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(text: &str) -> Song {
        let mut n = 0;
        Song::from_chart_text(text, "song", || {
            n += 1;
            ChordId::new(format!("c{:07}", n - 1))
        })
        .unwrap()
    }

    fn ids(song: &Song, symbols: &[&str]) -> Vec<ChordId> {
        symbols
            .iter()
            .map(|s| {
                song.chord_events()
                    .find(|e| &e.symbol == s)
                    .unwrap()
                    .id
                    .clone()
            })
            .collect()
    }

    fn titles(song: &Song, selection: &[ChordId]) -> Vec<String> {
        song_suggestions(song, selection)
            .into_iter()
            .map(|s| s.title)
            .collect()
    }

    const II_V_I: &str = "title: T\nkey: C\nform: A\n\n[A]\n| Dm7 | G7 | Cmaj7 | % |\n";

    #[test]
    fn a_ii_v_i_offers_subs() {
        let song = song(II_V_I);
        let got = titles(&song, &ids(&song, &["G7"]));
        for expected in [
            "Db7 for G7",
            "Abm7 Db7 for Dm7 G7",
            "Fm7 Bb7 for Dm7 G7",
            "G9 for G7",
            "Coltrane changes into Cmaj7",
        ] {
            assert!(got.contains(&expected.to_owned()), "{expected} in {got:#?}");
        }
    }

    #[test]
    fn edits_name_chords_by_id() {
        let song = song(II_V_I);
        let g7 = ids(&song, &["G7"]);
        let sub = song_suggestions(&song, &g7)
            .into_iter()
            .find(|s| s.title == "Db7 for G7")
            .unwrap();
        assert_eq!(sub.rule, "tritone_sub");
        assert_eq!(sub.rule_name, "Tritone substitution");
        assert!(!sub.advanced);
        assert_eq!(
            sub.edits,
            [EditView {
                chord_id: g7[0].clone(),
                before: "G7".into(),
                chords: vec![BarChord {
                    symbol: "Db7".into(),
                    beats: 4
                }],
            }]
        );
    }

    #[test]
    fn context_crosses_sections_and_the_loop() {
        // The V is the last chord of B; it resolves to the top of A.
        let song =
            song("title: T\nkey: C\nform: A B\n\n[A]\n| Cmaj7 | Am7 |\n\n[B]\n| Dm7 | G7 |\n");
        let got = titles(&song, &ids(&song, &["G7"]));
        assert!(got.contains(&"Fm7 Bb7 for Dm7 G7".to_owned()), "{got:#?}");
    }

    #[test]
    fn unplayed_sections_and_unknown_ids() {
        let song = song("title: T\nkey: C\nform: A\n\n[A]\n| Cmaj7 |\n\n[X]\n| Dm7 | G7 |\n");
        assert!(titles(&song, &ids(&song, &["G7"])).contains(&"Db7 for G7".to_owned()));
        assert!(song_suggestions(&song, &[ChordId::new("nothere0")]).is_empty());
    }

    #[test]
    fn next_chords_follow_from_where_the_chord_is_played() {
        let song = song(II_V_I);
        let next = |symbol: &str| -> Vec<String> {
            song_next_chords(&song, &ids(&song, &[symbol])[0])
                .into_iter()
                .map(|n| n.symbol)
                .collect()
        };
        assert_eq!(next("G7")[0], "Cmaj7");
        assert_eq!(next("Dm7")[..2], ["G7", "Db7"]);
        let first = &song_next_chords(&song, &ids(&song, &["G7"])[0])[0];
        assert_eq!(first.reason, "resolves down a 5th");
        assert!(song_next_chords(&song, &ChordId::new("nothere0")).is_empty());
    }
}

//! Voicings for the chords of a song, in context. Walking the song in playing order, each
//! chord shows its pin, or else its best voicing leading from what the chord before shows.
//! [`song_diagrams`] gives that for every chord (the chart's diagrams); [`chord_voicings`]
//! ranks all voicings of one chord from the same lead (the panel), so its first choice is
//! the chart's. A chord's own pin is checked against it and always listed.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use guidetone_theory_core::{
    ChordSymbol, GuitarOptions, PianoOptions, PianoTemplate, STANDARD_TUNING, check_notes,
    fingering_from_frets, guitar_fingerings, piano_voicings,
};

use crate::id::ChordId;
use crate::pin::PianoPin;
use crate::song::{ChordEvent, Song};

/// Which instrument to voice for, and its settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "instrument", rename_all = "snake_case")]
pub enum VoicingSettings {
    Piano {
        /// Lowest and highest MIDI notes to use.
        low: u8,
        high: u8,
    },
    Guitar {
        /// Open-string MIDI notes, lowest string first.
        tuning: Vec<u8>,
        capo: u8,
        /// Most frets one hand position covers.
        max_span: u8,
    },
}

impl VoicingSettings {
    pub fn piano() -> Self {
        let d = PianoOptions::default();
        Self::Piano {
            low: d.low,
            high: d.high,
        }
    }

    pub fn guitar() -> Self {
        let d = GuitarOptions::default();
        Self::Guitar {
            tuning: d.tuning,
            capo: d.capo,
            max_span: d.max_span,
        }
    }
}

/// A piano voicing, ready to draw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PianoView {
    /// "Rootless A", "Drop 2 · b7 on top", or "Pinned".
    pub label: String,
    /// Template id (`rootless_a`, …), if known.
    pub template: Option<String>,
    /// MIDI notes, lowest first.
    pub notes: Vec<u8>,
    /// What each note is in the chord (`3`, `b7`, `9`).
    pub degrees: Vec<String>,
    /// Each note spelled from the root.
    pub names: Vec<String>,
}

/// A guitar fingering, ready to draw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct GuitarView {
    /// The shape as tab, lowest string first: `x3545x`, `(10)` for frets above 9.
    pub label: String,
    /// Per string: `None` muted, else the fret above the capo.
    pub frets: Vec<Option<u8>>,
    /// Per string: `None` muted or open, else the finger (1–4).
    pub fingers: Vec<Option<u8>>,
    pub barre: Option<BarreView>,
    pub tuning: Vec<u8>,
    pub capo: u8,
    /// Sounding MIDI notes, lowest first.
    pub notes: Vec<u8>,
    pub degrees: Vec<String>,
    pub names: Vec<String>,
    /// Lowest fretted fret (1 for open shapes): where the chord box starts.
    pub position: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct BarreView {
    pub fret: u8,
    /// String indexes (lowest string = 0) the barre covers, inclusive.
    pub from: u8,
    pub to: u8,
}

/// Where the chord's pin is in the list, and what (if anything) is wrong with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PinnedInfo {
    pub index: u32,
    /// Plain sentences; empty when the pin fits the chord as written now.
    pub problems: Vec<String>,
}

/// The answer to [`chord_voicings`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChordVoicings {
    Piano {
        symbol: String,
        /// The chord the suggestions lead from, if any.
        previous: Option<String>,
        /// Best first; the pin, if any, is always in the list.
        voicings: Vec<PianoView>,
        pinned: Option<PinnedInfo>,
    },
    Guitar {
        symbol: String,
        previous: Option<String>,
        voicings: Vec<GuitarView>,
        pinned: Option<PinnedInfo>,
    },
    /// No such chord, or its symbol can't be read.
    Error { message: String },
}

/// One chord of the song with the voicing the chart shows for it: its pin, else the best
/// voicing leading from the one shown for the chord before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ChordDiagram {
    pub chord_id: ChordId,
    pub symbol: String,
    pub diagram: Diagram,
}

/// What [`ChordDiagram`] shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Diagram {
    Piano {
        view: PianoView,
        pinned: bool,
        /// What is wrong with the pin, if anything.
        problems: Vec<String>,
    },
    Guitar {
        view: GuitarView,
        pinned: bool,
        problems: Vec<String>,
    },
    /// The chord reads, but nothing fits the range or tuning.
    None,
    /// The symbol can't be read.
    Error { message: String },
}

/// Ranked voicings for the chord `id` of `song`.
pub fn chord_voicings(song: &Song, id: &ChordId, settings: &VoicingSettings) -> ChordVoicings {
    let Some(event) = song.chord_events().find(|c| &c.id == id) else {
        return ChordVoicings::Error {
            message: format!("There is no chord {id} in this song."),
        };
    };
    let mut lead = None;
    walk(song, settings, |e, notes| {
        if &e.id != id {
            return Walk::Next;
        }
        lead = notes.map(<[u8]>::to_vec);
        Walk::Stop
    });
    let previous = previous_chord(song, id).map(|p| p.symbol.clone());
    let symbol = event.symbol.clone();
    match listing(song, event, settings, lead.as_deref()) {
        Err(message) => ChordVoicings::Error { message },
        Ok(Listing::Piano(voicings, pinned)) => ChordVoicings::Piano {
            symbol,
            previous,
            voicings,
            pinned,
        },
        Ok(Listing::Guitar(voicings, pinned)) => ChordVoicings::Guitar {
            symbol,
            previous,
            voicings,
            pinned,
        },
    }
}

/// The voicing the chart shows for every chord, in the order they are first played (then
/// chords of sections the form doesn't play), each leading from the one before.
pub fn song_diagrams(song: &Song, settings: &VoicingSettings) -> Vec<ChordDiagram> {
    let mut out = Vec::new();
    let mut lead: Option<Vec<u8>> = None;
    let mut chosen: BTreeMap<&ChordId, Option<Vec<u8>>> = BTreeMap::new();
    let played = song
        .played_bars()
        .into_iter()
        .flat_map(|p| &p.bar.chords)
        .map(|c| (c, true));
    let unplayed = song.chord_events().map(|c| (c, false));
    for (event, played) in played.chain(unplayed) {
        if let Some(notes) = chosen.get(&event.id) {
            if played {
                lead.clone_from(notes);
            }
            continue;
        }
        let lead_here = if played { lead.as_deref() } else { None };
        let diagram = match listing(song, event, settings, lead_here) {
            Err(message) => Diagram::Error { message },
            Ok(listing) => listing.shown(),
        };
        let notes = diagram_notes(&diagram);
        chosen.insert(&event.id, notes.clone());
        if played {
            lead = notes;
        }
        out.push(ChordDiagram {
            chord_id: event.id.clone(),
            symbol: event.symbol.clone(),
            diagram,
        });
    }
    out
}

enum Walk {
    Next,
    Stop,
}

/// Visits the chords in playing order, each with the notes the chart shows for the chord
/// before it (`None` at the start, or after a chord with nothing shown), voicing each new
/// chord once, until `visit` says stop.
fn walk(
    song: &Song,
    settings: &VoicingSettings,
    mut visit: impl FnMut(&ChordEvent, Option<&[u8]>) -> Walk,
) {
    let mut chosen: BTreeMap<&ChordId, Option<Vec<u8>>> = BTreeMap::new();
    let mut lead: Option<Vec<u8>> = None;
    for played in song.played_bars() {
        for event in &played.bar.chords {
            if let Walk::Stop = visit(event, lead.as_deref()) {
                return;
            }
            let notes = match chosen.get(&event.id) {
                Some(notes) => notes.clone(),
                None => {
                    let notes = listing(song, event, settings, lead.as_deref())
                        .ok()
                        .and_then(|l| diagram_notes(&l.shown()));
                    chosen.insert(&event.id, notes.clone());
                    notes
                }
            };
            lead = notes;
        }
    }
}

fn diagram_notes(diagram: &Diagram) -> Option<Vec<u8>> {
    match diagram {
        Diagram::Piano { view, .. } => Some(view.notes.clone()),
        Diagram::Guitar { view, .. } => Some(view.notes.clone()),
        Diagram::None | Diagram::Error { .. } => None,
    }
}

/// A chord's ranked voicings, with its pin listed.
enum Listing {
    Piano(Vec<PianoView>, Option<PinnedInfo>),
    Guitar(Vec<GuitarView>, Option<PinnedInfo>),
}

impl Listing {
    /// What the chart shows: the pin, else the best.
    fn shown(self) -> Diagram {
        /// The view at the pin's index (else the first), whether it is the pin, and
        /// what is wrong with the pin.
        fn pick<T>(
            mut views: Vec<T>,
            pinned: Option<PinnedInfo>,
        ) -> Option<(T, bool, Vec<String>)> {
            let (index, is_pin, problems) = match pinned {
                Some(p) => (p.index as usize, true, p.problems),
                None => (0, false, Vec::new()),
            };
            (index < views.len()).then(|| (views.swap_remove(index), is_pin, problems))
        }
        match self {
            Listing::Piano(views, pinned) => match pick(views, pinned) {
                Some((view, pinned, problems)) => Diagram::Piano {
                    view,
                    pinned,
                    problems,
                },
                None => Diagram::None,
            },
            Listing::Guitar(views, pinned) => match pick(views, pinned) {
                Some((view, pinned, problems)) => Diagram::Guitar {
                    view,
                    pinned,
                    problems,
                },
                None => Diagram::None,
            },
        }
    }
}

/// The ranked voicings of `event`, leading from `lead`, with its pin listed and checked.
fn listing(
    song: &Song,
    event: &ChordEvent,
    settings: &VoicingSettings,
    lead: Option<&[u8]>,
) -> Result<Listing, String> {
    let chord = event
        .symbol
        .parse::<ChordSymbol>()
        .map_err(|e| format!("Can’t read “{}”: {e}", event.symbol))?;
    let pin = song.voicing_overrides.get(&event.id);
    Ok(match settings {
        VoicingSettings::Piano { low, high } => {
            let options = piano_options(*low, *high);
            let mut voicings: Vec<PianoView> = piano_voicings(&chord, &options, lead)
                .into_iter()
                .map(|v| PianoView {
                    label: v.label,
                    template: Some(v.template.id().to_owned()),
                    degrees: v.tones.iter().map(ToString::to_string).collect(),
                    names: v.names.iter().map(ToString::to_string).collect(),
                    notes: v.notes,
                })
                .collect();
            let pinned = pin.and_then(|p| p.piano.as_ref()).map(|pin| {
                let check = check_notes(&chord, &pin.notes);
                let index = voicings.iter().position(|v| v.notes == pin.notes);
                let index = index.unwrap_or_else(|| {
                    voicings.insert(0, pinned_piano_view(pin, &check));
                    0
                });
                PinnedInfo {
                    index: u32::try_from(index).unwrap_or(0),
                    problems: check.problems,
                }
            });
            Listing::Piano(voicings, pinned)
        }
        VoicingSettings::Guitar {
            tuning,
            capo,
            max_span,
        } => {
            let options = guitar_options(tuning, *capo, *max_span);
            let mut voicings: Vec<GuitarView> = guitar_fingerings(&chord, &options, lead)
                .into_iter()
                .map(|f| guitar_view(f, &options.tuning, options.capo))
                .collect();
            let pinned = pin.and_then(|p| p.guitar.as_ref()).map(|pin| {
                let (fingering, check) =
                    fingering_from_frets(&chord, &pin.frets, &pin.tuning, pin.capo);
                let index = voicings.iter().position(|v| {
                    v.frets == pin.frets && v.tuning == pin.tuning && v.capo == pin.capo
                });
                let index = index.unwrap_or_else(|| {
                    voicings.insert(0, guitar_view(fingering, &pin.tuning, pin.capo));
                    0
                });
                PinnedInfo {
                    index: u32::try_from(index).unwrap_or(0),
                    problems: check.problems,
                }
            });
            Listing::Guitar(voicings, pinned)
        }
    })
}

/// The chord played just before the first time `id` is played, if any.
fn previous_chord<'a>(song: &'a Song, id: &ChordId) -> Option<&'a ChordEvent> {
    let played: Vec<&ChordEvent> = song
        .played_bars()
        .into_iter()
        .flat_map(|p| &p.bar.chords)
        .collect();
    let at = played.iter().position(|c| &c.id == id)?;
    played.get(at.checked_sub(1)?).copied()
}

fn piano_options(low: u8, high: u8) -> PianoOptions {
    PianoOptions {
        low,
        high,
        ..PianoOptions::default()
    }
}

fn guitar_options(tuning: &[u8], capo: u8, max_span: u8) -> GuitarOptions {
    GuitarOptions {
        tuning: if tuning.is_empty() {
            STANDARD_TUNING.to_vec()
        } else {
            tuning.to_vec()
        },
        capo,
        max_span: max_span.max(1),
        ..GuitarOptions::default()
    }
}

fn pinned_piano_view(pin: &PianoPin, check: &guidetone_theory_core::NotesCheck) -> PianoView {
    let template = pin.template.as_deref().and_then(PianoTemplate::from_id);
    PianoView {
        label: "Pinned".into(),
        template: template.map(|t| t.id().to_owned()),
        notes: pin.notes.clone(),
        degrees: check.tones.iter().map(ToString::to_string).collect(),
        names: check.names.iter().map(ToString::to_string).collect(),
    }
}

fn guitar_view(f: guidetone_theory_core::GuitarFingering, tuning: &[u8], capo: u8) -> GuitarView {
    let label = f
        .frets
        .iter()
        .map(|fret| match fret {
            None => "x".to_owned(),
            Some(n) if *n < 10 => n.to_string(),
            Some(n) => format!("({n})"),
        })
        .collect();
    let index = |i: usize| u8::try_from(i).unwrap_or(u8::MAX);
    GuitarView {
        label,
        barre: f.barre.map(|b| BarreView {
            fret: b.fret,
            from: index(b.from),
            to: index(b.to),
        }),
        tuning: tuning.to_vec(),
        capo,
        degrees: f.tones.iter().map(ToString::to_string).collect(),
        names: f.names.iter().map(ToString::to_string).collect(),
        frets: f.frets,
        fingers: f.fingers,
        notes: f.notes,
        position: f.position,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pin::{GuitarPin, VoicingPin};

    fn song() -> Song {
        let text = "form: A A\n\n[A]\n| Dm7 | G7 | Cmaj7 | % |\n";
        let mut n = 0;
        Song::from_chart_text(text, "s", || {
            n += 1;
            ChordId::new(format!("c{:07}", n - 1))
        })
        .unwrap()
    }

    fn piano(song: &Song, id: &str) -> (Option<String>, Vec<PianoView>, Option<PinnedInfo>) {
        match chord_voicings(song, &ChordId::new(id), &VoicingSettings::piano()) {
            ChordVoicings::Piano {
                previous,
                voicings,
                pinned,
                ..
            } => (previous, voicings, pinned),
            other => panic!("{other:?}"),
        }
    }

    fn pin_piano(song: &mut Song, id: &str, notes: &[u8]) {
        song.voicing_overrides.insert(
            ChordId::new(id),
            VoicingPin {
                piano: Some(PianoPin {
                    notes: notes.to_vec(),
                    ..PianoPin::default()
                }),
                ..VoicingPin::default()
            },
        );
    }

    #[test]
    fn leads_from_the_chord_before() {
        let s = song();
        // G7 (c0000001) follows Dm7, whose best voicing is F A C E: G7 leads with F A B E.
        let (previous, voicings, pinned) = piano(&s, "c0000001");
        assert_eq!(previous.as_deref(), Some("Dm7"));
        assert_eq!(voicings[0].names, ["F", "A", "B", "E"]);
        assert_eq!(voicings[0].degrees, ["b7", "9", "3", "13"]);
        assert_eq!(pinned, None);
        // The first chord played has nothing before it.
        assert_eq!(piano(&s, "c0000000").0, None);
    }

    #[test]
    fn a_pinned_previous_chord_leads() {
        let mut s = song();
        pin_piano(&mut s, "c0000000", &[62, 65, 69, 72]); // Dm7 as D F A C, higher
        let (_, voicings, _) = piano(&s, "c0000001");
        assert!(
            voicings[0].notes.iter().all(|&n| n >= 59),
            "{:?}",
            voicings[0]
        );
    }

    #[test]
    fn pins_are_listed_and_checked() {
        let mut s = song();
        pin_piano(&mut s, "c0000001", &[53, 57, 59, 64]);
        let (_, voicings, pinned) = piano(&s, "c0000001");
        let pinned = pinned.unwrap();
        assert_eq!(voicings[pinned.index as usize].notes, [53, 57, 59, 64]);
        assert!(pinned.problems.is_empty());

        // Respelled to G7#9: the pin's natural 9 (A) no longer fits.
        s.sections.get_mut("A").unwrap().bars[1].chords[0].symbol = "G7#9".into();
        let (_, voicings, pinned) = piano(&s, "c0000001");
        let pinned = pinned.unwrap();
        assert_eq!(pinned.index, 0);
        assert_eq!(voicings[0].label, "Pinned");
        assert_eq!(pinned.problems, ["has A, which G7#9 doesn’t allow"]);
    }

    #[test]
    fn guitar_with_a_pin() {
        let mut s = song();
        s.voicing_overrides.insert(
            ChordId::new("c0000002"),
            VoicingPin {
                guitar: Some(GuitarPin {
                    frets: vec![None, Some(3), Some(5), Some(4), Some(5), None],
                    tuning: STANDARD_TUNING.to_vec(),
                    capo: 0,
                    ..GuitarPin::default()
                }),
                ..VoicingPin::default()
            },
        );
        let answer = chord_voicings(&s, &ChordId::new("c0000002"), &VoicingSettings::guitar());
        let ChordVoicings::Guitar {
            voicings, pinned, ..
        } = answer
        else {
            panic!("{answer:?}");
        };
        let pinned = pinned.unwrap();
        let view = &voicings[pinned.index as usize];
        assert_eq!(view.label, "x3545x");
        assert_eq!(view.names, ["C", "G", "B", "E"]);
        assert!(pinned.problems.is_empty());
    }

    #[test]
    fn errors() {
        let mut s = song();
        let missing = chord_voicings(&s, &ChordId::new("zzzzzzzz"), &VoicingSettings::piano());
        assert!(matches!(missing, ChordVoicings::Error { .. }));
        s.sections.get_mut("A").unwrap().bars[0].chords[0].symbol = "H7".into();
        let ChordVoicings::Error { message } =
            chord_voicings(&s, &ChordId::new("c0000000"), &VoicingSettings::piano())
        else {
            panic!("H7 must not read");
        };
        assert!(message.starts_with("Can’t read “H7”"), "{message}");
    }

    fn shown_notes(d: &ChordDiagram) -> Vec<u8> {
        match &d.diagram {
            Diagram::Piano { view, .. } => view.notes.clone(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn song_diagrams_follow_playing_order_and_agree_with_the_panel() {
        let mut s = song();
        pin_piano(&mut s, "c0000000", &[62, 65, 69, 72]);
        let diagrams = song_diagrams(&s, &VoicingSettings::piano());
        let symbols: Vec<&str> = diagrams.iter().map(|d| d.symbol.as_str()).collect();
        assert_eq!(symbols, ["Dm7", "G7", "Cmaj7", "Cmaj7"]); // `%` is a chord of its own
        assert!(matches!(
            diagrams[0].diagram,
            Diagram::Piano { pinned: true, .. }
        ));
        assert_eq!(shown_notes(&diagrams[0]), [62, 65, 69, 72]);
        // Every unpinned diagram is the panel's first choice.
        for d in &diagrams[1..] {
            let (_, voicings, _) = piano(&s, d.chord_id.as_str());
            assert_eq!(shown_notes(d), voicings[0].notes, "{}", d.symbol);
            assert!(matches!(d.diagram, Diagram::Piano { pinned: false, .. }));
        }
    }

    #[test]
    fn song_diagrams_report_problems_and_errors() {
        let mut s = song();
        s.sections.get_mut("A").unwrap().bars[0].chords[0].symbol = "H7".into();
        pin_piano(&mut s, "c0000001", &[53, 57, 59, 64]);
        s.sections.get_mut("A").unwrap().bars[1].chords[0].symbol = "G7#9".into();
        let diagrams = song_diagrams(&s, &VoicingSettings::piano());
        assert!(
            matches!(&diagrams[0].diagram, Diagram::Error { message } if message.contains("H7"))
        );
        let Diagram::Piano {
            pinned, problems, ..
        } = &diagrams[1].diagram
        else {
            panic!("{:?}", diagrams[1]);
        };
        assert!(pinned);
        assert_eq!(problems, &["has A, which G7#9 doesn’t allow"]);
    }

    #[test]
    fn unplayed_sections_come_last() {
        let mut s = song();
        s.form = vec![];
        let diagrams = song_diagrams(&s, &VoicingSettings::guitar());
        assert_eq!(diagrams.len(), 4);
        assert!(
            diagrams
                .iter()
                .all(|d| matches!(d.diagram, Diagram::Guitar { .. }))
        );
    }
}

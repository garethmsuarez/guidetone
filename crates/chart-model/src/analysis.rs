//! Harmonic analysis of a song: a key per section, a roman numeral and function per chord,
//! and the ii–V(–I) units, worked out in playing order so ii–Vs across section ends and
//! the turnaround back to the top are found.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use guidetone_theory_core::{
    AnalysisChord, ChordAnalysis, ChordSymbol, Function, IiVUnit, Key, KeyEstimate, UnitKind,
    analyze, estimate_key,
};

use crate::id::ChordId;
use crate::song::{ChordEvent, Section, Song};

/// The answer to [`song_analysis`].
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SongAnalysis {
    /// Sections in the order the form first plays them, then any it doesn't play.
    pub sections: Vec<SectionKey>,
    /// Chords in the order they are first played, then chords that aren't played.
    pub chords: Vec<ChordLabel>,
    pub units: Vec<UnitView>,
}

/// The key a section is heard in.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SectionKey {
    /// Section key from the form, e.g. `A`.
    pub section: String,
    /// `G minor`, `Bb major`.
    pub key: String,
    /// 0 (another key fits as well) to 1 (clearly this key).
    pub confidence: f32,
}

/// One chord of the song and what it does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ChordLabel {
    pub chord_id: ChordId,
    pub symbol: String,
    pub analysis: Label,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Label {
    Chord {
        /// What the chart shows: `V7/ii`, `subV7/I`, `ii7/IV`, `bVII7`.
        label: String,
        /// The plain numeral in the section's key: `VI7`.
        roman: String,
        function: FunctionName,
        /// What a secondary dominant, tritone sub or related ii points at: `ii`, `IV`.
        target: Option<String>,
        /// The key the chord points into: its ii–V's target, else the section's key.
        key: String,
    },
    /// The symbol can't be read.
    Error { message: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum FunctionName {
    Tonic,
    Predominant,
    Dominant,
    SecondaryDominant,
    TritoneSub,
    BackdoorDominant,
    RelatedIi,
    Tonicized,
    PassingDiminished,
    Borrowed,
    Unknown,
}

/// A ii–V, V–I or ii–V–I, by chord id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct UnitView {
    pub kind: UnitKindName,
    pub ii: Option<ChordId>,
    /// One chord, or several dominants on the same root.
    pub v: Vec<ChordId>,
    /// `None` when the ii–V goes elsewhere.
    pub i: Option<ChordId>,
    /// `F minor`.
    pub target: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum UnitKindName {
    Standard,
    TritoneSub,
    Backdoor,
}

/// Analyses `song`. Each section's key is estimated from its chords, with the song's
/// `key` as the tiebreak. Chords are labelled where they are first played (the form loops
/// back to the top); chords the form never plays are analysed per section. Unreadable
/// symbols get an error and are skipped, so the chords either side count as neighbours.
pub fn song_analysis(song: &Song) -> SongAnalysis {
    let keys = SectionKeys::of(song);
    let mut labels: BTreeMap<&ChordId, Label> = BTreeMap::new();
    let mut units = Units::default();
    let passages = passages(song, &keys);
    for passage in &passages {
        // Later passages only matter for chords the earlier ones didn't reach.
        if passage.events.iter().all(|e| labels.contains_key(&e.id)) {
            continue;
        }
        label_passage(passage, &mut labels, &mut units);
    }
    let played = &passages[0].events;

    let mut seen = BTreeSet::new();
    let chords = played
        .iter()
        .copied()
        .chain(song.chord_events())
        .filter(|e| seen.insert(&e.id))
        .map(|e| ChordLabel {
            chord_id: e.id.clone(),
            symbol: e.symbol.clone(),
            analysis: labels.remove(&e.id).unwrap_or(Label::Error {
                message: "not analysed".into(),
            }),
        })
        .collect();

    SongAnalysis {
        sections: keys
            .order
            .iter()
            .map(|&name| SectionKey {
                section: name.to_owned(),
                key: keys.estimates[name].key.to_string(),
                confidence: keys.estimates[name].confidence,
            })
            .collect(),
        chords,
        units: units.list,
    }
}

/// Each section's estimated key, with the song's `key` as the tiebreak.
pub(crate) struct SectionKeys<'a> {
    /// Sections the form plays, in first-played order, then the rest in key order.
    pub order: Vec<&'a str>,
    pub estimates: BTreeMap<&'a str, KeyEstimate>,
}

impl<'a> SectionKeys<'a> {
    pub fn of(song: &'a Song) -> Self {
        let prior = Key::parse(&song.meta.key).ok();
        let order = section_order(song);
        let estimates = order
            .iter()
            .map(|&name| (name, section_key(&song.sections[name], prior)))
            .collect();
        Self { order, estimates }
    }
}

/// A run of chords to analyse together, each heard in its section's key.
pub(crate) struct Passage<'a> {
    pub events: Vec<&'a ChordEvent>,
    pub keys: Vec<Key>,
    /// Whether the last chord leads back to the first.
    pub looped: bool,
}

impl<'a> Passage<'a> {
    /// The readable chords, with the events they come from. Unreadable symbols are left
    /// out (with their errors), so the chords either side count as neighbours.
    pub fn chords(
        &self,
    ) -> (
        Vec<&'a ChordEvent>,
        Vec<AnalysisChord>,
        Vec<(&'a ChordEvent, String)>,
    ) {
        let mut events = Vec::new();
        let mut chords = Vec::new();
        let mut errors = Vec::new();
        for (&event, &key) in self.events.iter().zip(&self.keys) {
            match ChordSymbol::parse(&event.symbol) {
                Ok(symbol) => {
                    events.push(event);
                    chords.push(AnalysisChord {
                        symbol,
                        beats: event.beats,
                        key,
                    });
                }
                Err(e) => errors.push((event, e.to_string())),
            }
        }
        (events, chords, errors)
    }
}

/// The song as passages: first the whole form in playing order (looping back to the
/// top), then each section's bars with each of its endings in turn, so chords the form
/// never reaches are covered too.
pub(crate) fn passages<'a>(song: &'a Song, keys: &SectionKeys<'a>) -> Vec<Passage<'a>> {
    let played = song.played_bars();
    let mut out = vec![Passage {
        events: played.iter().flat_map(|p| &p.bar.chords).collect(),
        keys: played
            .iter()
            .flat_map(|p| p.bar.chords.iter().map(|_| keys.estimates[p.section].key))
            .collect(),
        looped: true,
    }];
    for &name in &keys.order {
        let key = keys.estimates[name].key;
        for events in section_passes(&song.sections[name]) {
            out.push(Passage {
                keys: vec![key; events.len()],
                events,
                looped: false,
            });
        }
    }
    out
}

/// Sections the form plays, in first-played order, then the rest in key order.
fn section_order(song: &Song) -> Vec<&str> {
    let mut order: Vec<&str> = Vec::new();
    for name in song.form.iter().chain(song.sections.keys()) {
        if song.sections.contains_key(name) && !order.contains(&name.as_str()) {
            order.push(name);
        }
    }
    order
}

fn section_events(section: &Section) -> Vec<&ChordEvent> {
    section
        .bars
        .iter()
        .chain(section.endings.iter().flat_map(|e| &e.bars))
        .flat_map(|b| &b.chords)
        .collect()
}

/// The ways through a section: its bars, then each ending in turn.
fn section_passes(section: &Section) -> Vec<Vec<&ChordEvent>> {
    let bars = section.bars.iter().flat_map(|b| &b.chords);
    if section.endings.is_empty() {
        return vec![bars.collect()];
    }
    section
        .endings
        .iter()
        .map(|e| {
            bars.clone()
                .chain(e.bars.iter().flat_map(|b| &b.chords))
                .collect()
        })
        .collect()
}

fn section_key(section: &Section, prior: Option<Key>) -> KeyEstimate {
    let chords: Vec<(ChordSymbol, u32)> = section_events(section)
        .into_iter()
        .filter_map(|e| Some((ChordSymbol::parse(&e.symbol).ok()?, e.beats)))
        .collect();
    estimate_key(&chords, prior)
}

#[derive(Default)]
struct Units {
    list: Vec<UnitView>,
}

impl Units {
    fn add(&mut self, unit: UnitView) {
        if !self.list.contains(&unit) {
            self.list.push(unit);
        }
    }
}

/// Analyses one passage and labels the chords not labelled yet. Its units are kept when
/// they take in a chord not labelled before.
fn label_passage<'a>(
    passage: &Passage<'a>,
    labels: &mut BTreeMap<&'a ChordId, Label>,
    units: &mut Units,
) {
    let fresh: BTreeSet<&ChordId> = passage
        .events
        .iter()
        .map(|e| &e.id)
        .filter(|id| !labels.contains_key(id))
        .collect();
    let (readable, chords, errors) = passage.chords();
    for (event, message) in errors {
        labels.entry(&event.id).or_insert(Label::Error { message });
    }
    let analysis = analyze(&chords, passage.looped);
    for (event, result) in readable.iter().zip(&analysis.chords) {
        labels.entry(&event.id).or_insert_with(|| label(result));
    }
    for unit in &analysis.units {
        let view = unit_view(unit, &readable);
        let ids = view.ii.iter().chain(&view.v).chain(&view.i);
        if ids.into_iter().any(|id| fresh.contains(id)) {
            units.add(view);
        }
    }
}

fn label(a: &ChordAnalysis) -> Label {
    let (function, target) = match &a.function {
        Function::Tonic => (FunctionName::Tonic, None),
        Function::Predominant => (FunctionName::Predominant, None),
        Function::Dominant => (FunctionName::Dominant, None),
        Function::SecondaryDominant { target } => (FunctionName::SecondaryDominant, Some(target)),
        Function::TritoneSub { target } => (FunctionName::TritoneSub, Some(target)),
        Function::BackdoorDominant => (FunctionName::BackdoorDominant, None),
        Function::RelatedII { target } => (FunctionName::RelatedIi, Some(target)),
        Function::Tonicized => (FunctionName::Tonicized, None),
        Function::PassingDiminished => (FunctionName::PassingDiminished, None),
        Function::Borrowed => (FunctionName::Borrowed, None),
        Function::Unknown => (FunctionName::Unknown, None),
    };
    Label::Chord {
        label: a.label(),
        roman: a.roman.to_string(),
        function,
        target: target.map(|t| t.bare()),
        key: a.local_key.to_string(),
    }
}

fn unit_view(unit: &IiVUnit, events: &[&ChordEvent]) -> UnitView {
    let id = |i: usize| events[i].id.clone();
    UnitView {
        kind: match unit.kind {
            UnitKind::Standard => UnitKindName::Standard,
            UnitKind::TritoneSub => UnitKindName::TritoneSub,
            UnitKind::Backdoor => UnitKindName::Backdoor,
        },
        ii: unit.ii.map(id),
        v: unit.v.iter().map(|&i| id(i)).collect(),
        i: unit.i.map(id),
        target: unit.target.to_string(),
    }
}

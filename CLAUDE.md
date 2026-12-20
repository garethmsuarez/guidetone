# Jazz Chart App — Project Context

A cross-platform app for building jazz chord charts: sections with chord progressions,
suggestions for progressions, extensions and substitutions, and optional inversions and
fingerings for guitar and piano. Targets macOS and Linux desktop first, iPad later, from a
single codebase.

## Stack (decided)

- **Shell:** Tauri 2 (desktop now; `tauri ios` later).
- **Frontend:** React + TypeScript + Vite. State with Zustand + Immer (patches for undo/redo).
- **Theory core:** Rust, stable toolchain. `kord` is reference / possible dependency only
  (it targets nightly — see PLAN.md Phase 1 decision).
- **Types across the boundary:** Rust structs are the source of truth; generate TS types with
  `tauri-specta` (preferred) or `ts-rs`. Never hand-write duplicate TS types for model data.
- **Storage:** hybrid. Song files (`*.jchart`, JSON) are the source of truth; a SQLite index
  (`rusqlite`) in the app data dir is a disposable, rebuildable cache.

## Repository layout

```
/
  Cargo.toml                 # workspace
  crates/
    theory-core/             # pure Rust: chord parsing, pitch sets, voicings, fingerings, substitutions
    chart-model/             # pure Rust: Song/Section/Bar/ChordEvent, serde, schema migrations, text format
    chart-io/                # pure Rust: import/export (iReal Pro, ChordPro, MusicXML)
    library/                 # pure Rust: file scanning, SQLite index, file watching, atomic save
  app/
    src-tauri/               # Tauri commands: thin wrappers over the crates above
    src/                     # React UI
  fixtures/                  # sample .jchart files, iReal/ChordPro/MusicXML test inputs
```

Rules:
- `theory-core`, `chart-model`, `chart-io` have **no** Tauri dependency and must compile to
  `wasm32-unknown-unknown` (keep that option open for a web/PWA build).
- Tauri commands contain no business logic: validate input, call a crate, map errors.
- React owns the open document. Rust owns persistence, indexing and all music theory.

## Ownership of state

- The open song lives in a Zustand store as the generated `Song` type (import model types
  from `app/src/model.ts`, which names the generated shapes in `app/src/generated/`).
- Edits go through Immer producers; store forward/inverse patches for undo/redo.
- Theory calls (`parse_chord`, `voicings`, `suggest_substitutions`, ...) are async `invoke`s;
  results are derived data and are never written into the document unless the user accepts them.
- Save = `invoke("save_song", { path, song })`; Rust validates, migrates if needed, writes
  atomically (temp file in same dir + fsync + rename), then updates the index.
- Autosave on idle (debounced) is a later feature, not a v1 requirement.

## Song file format (`.jchart`, JSON)

```json
{
  "schema_version": 1,
  "id": "uuid-v4",
  "meta": {
    "title": "", "composer": "", "key": "G minor", "style": "Medium Swing",
    "tempo": 160, "time_signature": "4/4", "tags": []
  },
  "form": ["A", "A", "B", "A"],
  "sections": {
    "A": {
      "label": "A",
      "bars": [ { "chords": [ { "id": "k3f9x2qa", "symbol": "Cm7", "beats": 4 } ] } ],
      "endings": [ { "bars": [ ... ] }, { "bars": [ ... ] } ]
    }
  },
  "voicing_overrides": {}
}
```

Invariants:
- Store chord **symbols as written**; parse on load. The parser will improve over time.
- Harmony and voicing choices are separate: `voicing_overrides` is keyed by a stable
  chord-event id, never embedded in the chord.
- A `voicing_overrides` value is a pin holding the exact notes chosen, either instrument
  optional: `{"piano": {"notes": [52, 57, 58, 62], "template": "rootless_a"}, "guitar":
  {"frets": [null, 3, 5, 3, 4, null], "tuning": [40, 45, 50, 55, 59, 64], "capo": 0}}`.
  Notes are MIDI (middle C = 60); frets go lowest string first, `null` muted, counted
  from the capo. A pin that no longer fits its chord is shown with a warning, never
  silently changed. Type: `chart-model/src/pin.rs`.
- Chord-event `id`: 8 chars of `[a-z0-9]`, unique within the song, created by the app or
  importer (`ChordId::from_random_bytes`); never reused or renumbered.
- `form` references sections by key; repeats/endings never duplicate bars.
- Endings: the Nth time the form plays a section, it plays `bars` then `endings[N]`; past
  the last ending, the last one repeats (A A B A with 2 A endings → A1, A2, B, A2).
- `schema_version` is required. Every bump ships a `migrate_vN_to_vN+1` with tests.
- Unknown fields are preserved on round-trip where practical (forward compatibility).

## Setlist file format (`.jset`, JSON)

```json
{ "schema_version": 1, "id": "uuid-v4", "name": "Friday", "songs": [ { "song_id": "uuid-v4" } ] }
```

Songs are referenced by song `id`, not path. Entries are objects so per-gig fields can be
added later. Unknown fields are preserved. The schema version is separate from songs.

## Chart text format (for fast entry and tests)

```
title: Autumn Leaves
key: G minor
form: A A B C

[A]
| Cm7 | F7 | Bbmaj7 | Ebmaj7 |
| Am7b5 | D7b9 | Gm6 | % |
```

`%` repeats the previous bar; two chords in a bar split beats evenly unless given as
`Cm7(2) F7(2)`. Parsing and printing must round-trip.

Also: headers `title composer key style tempo time tags form`; `[A: label]` when the label
differs from the key; endings as lines starting `1. |`, `2. |`; `#` comment lines. The
format is lossy (no chord ids, voicing overrides or unknown fields) and printing is
canonical. Full rules: `crates/chart-model/src/text/mod.rs`. Editing a song as text goes
through `Song::with_chart_text`, which keeps ids, overrides and unknown fields wherever
bars still line up.

## Theory core scope

- Chord symbol grammar: root, quality (maj, m, dim, aug, ø, sus), 6/7/9/11/13, alterations
  (b5 #5 b9 #9 #11 b13), `add`, `alt`, parenthesized lists, slash bass, unicode (♭ ♯ Δ ø °).
- `Chord -> PitchClassSet` and spelled notes (correct enharmonics in context).
- Harmonic analysis: key estimate, roman numeral / function per chord (ii, V, I, secondary
  dominants, tritone subs).
- Extensions by function (e.g. dominant: 9, b9, #9, #11, 13, b13; maj7: 9, #11, 13).
- Substitutions as small, individually testable rules: tritone sub, related ii insertion,
  backdoor ii–V, diminished passing chord, chromatic approach, Coltrane (advanced).
- Piano voicings from templates: shells, rootless A/B, drop-2, upper-structure triads; all
  inversions.
- Guitar fingerings via fretboard search: one note per string, span ≤ 4 frets (configurable),
  must include 3rd and 7th (configurable), ranked by position and voice-leading distance from
  the previous chord.

## Conventions

- Rust: stable, `cargo fmt`, `cargo clippy -D warnings`, `thiserror` for errors,
  `proptest` for property tests. Every substitution rule and voicing template has tests.
- TS: strict mode, ESLint + Prettier, Vitest for logic, no `any` across the IPC boundary.
- Tests live next to code; fixtures in `/fixtures`.
- Small PR-sized steps. Run `cargo test` and `npm test` before calling a step done.
- Ask before adding a heavy dependency or changing the file format.

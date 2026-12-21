# Jazz Chart App — Build Plan for Claude Code

How to use: put `CLAUDE.md` and this file in an empty repo root, start `claude` in that
folder, and paste the prompts below one phase at a time. Review and commit after each phase.

---

## Current status (2026-12-20, session 3)

| Phase | Status | Commits |
|---|---|---|
| 0 Prerequisites | ✅ Done | n/a |
| 1 Scaffold | ✅ Done; CI runs on every push to GitHub (green) | `8ca0a81` |
| 2 Chord parsing | ✅ Done; gap: no `cargo doc` examples | `13326ce` |
| 3 Chart model + text format | ✅ Done | `3777a27`, `0fa55c3`, `fdb3679` |
| 4 Library + commands | ✅ Done (folder picker checked by hand) | `3a8bbc1`, `6e6e374` |
| 5 Editor + rendering | ✅ Done (store, shell, chart rendering, editing, text mode) | `81392f6`, `8cf1012`, `567e422`, `7a72af1` |
| 6 Voicings + fingerings | ✅ Done | `598fe81`, `87ad83f`, `fd7dffb`, `406a71d` |
| 7 Analysis + suggestions | ✅ Done (4 steps) | `70ddf59`, `8c1ca42`, `e180413`, `865b7ec`, `cc8fbbf` |
| 8 Import + export | 🟨 In progress (steps 1–4 of 6 done) | `86bdfc8`, `ab47041`, `6a4d768`, (this step) |
| 9 | ⬜ Not started | n/a |

**Next up:** check a real iReal Pro playlist import (Phase 8 "done when"), then phase 8
step 5, MusicXML (ask about an XML crate first). Each phase below has a
**Status** note listing what's done, what differs from the prompt, and what's missing.

### Decisions made along the way

- **kord:** it needs nightly and misses common jazz spellings, so we wrote our own parser
  and use kord as a reference (`docs/kord-evaluation.md`).
- **Chord conventions** (confirmed): `C11` drops the 3rd; `C13` drops the 11th; `C7alt` =
  1 3 b7 b9 #9 #11 b13. `CΔ`, `C-Δ` and `CmMaj` mean maj7, while `CM` and `Cmaj` mean a
  triad. `CM6` = `C6`. `Cb9` = C-flat 9. The only alterations are b5 #5 b9 #9 #11 b13.
  Standard lead-sheet readings win; rare usages are ignored for now.
- **`.jchart` additions** (approved): chord-event `id` (8 chars `[a-z0-9]`). Endings are
  `{ "bars": [...] }`; pass N plays `endings[N]`, and the last ending repeats.
- **Text format extensions:** headers `title composer key style tempo time tags form`;
  `[A: label]`; `1. |` endings; `#` comments. Printing is canonical; the format is lossy (no
  ids, overrides or unknown fields).
- **Validation:** errors block a save; warnings (bar beats, malformed ids, orphaned
  overrides) don't.
- **Generated TS types** (session 2): `Extra` (unknown fields) is left out of the TS
  types; the keys still ride along on the objects and survive Immer-style copies. App code
  imports the model from `app/src/model.ts`, which names the generated `_Serialize` shapes
  (every field present, as Rust sends them). Fixtures: autumn-leaves kept as a sixth.
- **Phase 4** (session 2):
  - `trash` approved. It's marked unmaintained upstream, so it's used in one place only
    (`trash_file` in `library.rs`).
  - Setlists are `.jset` files holding `{ schema_version, id, name, songs: [{ song_id }] }`.
    Entries are objects so per-gig details can be added later.
  - Commands return typed errors: `{ status: "error", error: CommandError }`.
  - `Library` methods only accept paths inside the library folder.
  - One index file serves whichever folder is open.
  - Workspace `rust-version` raised from 1.85 to 1.94. Tauri already needed 1.92 and the
    dialog plugin needs 1.94.
- **Commit signing:** card key `B7EE5B7BA11A7862` needs the PIN and a tap; never retry
  after "Bad PIN".

---

## Phase 0 — Prerequisites (do these yourself)

```bash
# Rust (stable)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup default stable

# Node 20+ (via nvm, fnm, or your package manager)

# macOS
xcode-select --install

# Linux (Debian/Ubuntu) — Tauri system deps
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev

git init
```

Check the current Tauri prerequisites page for your distro if anything fails.

**Status: ✅ Done.** Node 22, Rust stable and the Linux deps are installed. Differences:
- This apt list differs from the one in our CI workflow and README, which use
  `libsoup-3.0-dev libgtk-3-dev` and leave out `libxdo-dev libssl-dev curl wget file`.
  The app builds and runs either way; align the lists if CI complains.
- `just` isn't installed locally (`cargo install just`).

---

## Phase 1 — Scaffold the workspace

**Prompt:**
> Read CLAUDE.md. Scaffold the repository exactly as laid out there: a Cargo workspace with
> crates `theory-core`, `chart-model`, `chart-io`, `library`, and a Tauri 2 app in `app/`
> using the React + TypeScript + Vite template. Wire `app/src-tauri` into the workspace.
> Add a `ping` command that returns the crate versions and show it in the React UI.
> Set up `cargo fmt`, `clippy -D warnings`, ESLint, Prettier, Vitest, and a `Makefile` or
> `justfile` with `dev`, `test`, `lint`. Add a GitHub Actions CI workflow running tests and
> lint on macOS and Ubuntu.
>
> Then evaluate the `kord` crate: does it build on stable, what does its chord parser cover
> (check against the grammar in CLAUDE.md), and what is its license? Write findings to
> `docs/kord-evaluation.md` and recommend either depending on it or writing our own parser
> using it as reference. Stop and wait for my decision.

**Done when:** `npm run tauri dev` opens a window showing the ping result; CI is green.

**Status: ✅ Done (`8ca0a81`), with two "done when" checks still open.**
- `tauri dev` launched and ran without errors, but nobody has looked at the window yet.
- CI has never run: there's no git remote. The first push will be its first run.
- Kord evaluated; decision: our own parser.
- Extras not in the prompt: the bundle id `com.garethsuarez.guidetone`, a wasm32 check for
  the Tauri-free crates in lint, and a bindings-staleness check in CI.

---

## Phase 2 — Chord parsing and pitch sets (`theory-core`)

**Prompt:**
> Implement the chord-symbol parser in `theory-core` per the grammar in CLAUDE.md (following
> the kord decision in docs/kord-evaluation.md). Types: `Note`, `PitchClass`, `Interval`,
> `Quality`, `Extension`, `Alteration`, `Chord { root, quality, extensions, alterations,
> bass, original_symbol }`. Provide `parse(&str) -> Result<Chord, ParseError>` with good
> error spans, `Chord::pitch_classes()`, `Chord::spelled_notes()` with correct enharmonic
> spelling, and a canonical `Display`. Write table-driven tests for at least 60 symbols,
> including Cmaj7#11, F7alt, Bø7, C°7, D7(b9,b13)/F#, Ebm(maj7), G13sus, C6/9, unicode forms,
> and invalid inputs. Add a proptest that display→parse round-trips.

**Done when:** all tests pass; `cargo doc` has examples for the public API.

**Status: ✅ Done (`13326ce`), with one gap.** All the symbols named in the prompt parse
correctly. The table test has about 70 canonical rows (about 220 spellings), and the
proptest checks the round trip.

Differences from the prompt:
- **Names:**
  - `NoteName` instead of `Note`.
  - `ChordSymbol` instead of `Chord`, with fields `root, quality, major_seventh, extension,
    sus, alterations, added, omitted, alt, bass`.
  - `ChordSymbol::parse` (and `FromStr`) instead of a free `parse()`.
  - `notes()` instead of `spelled_notes()`.
- **No `original_symbol`:** CLAUDE.md says the document stores the symbol as written
  (`ChordEvent.symbol`), and the parser deliberately normalizes. Add the field if the UI
  needs it.
- **Error location:** errors carry a char `position`, not a start–end span.
- **Gap:** `cargo doc` builds cleanly, but there are no doc examples yet.

---

## Phase 3 — Chart model and text format (`chart-model`)

**Prompt:**
> Implement `chart-model` per the file format and invariants in CLAUDE.md: `Song`, `Meta`,
> `Section`, `Bar`, `ChordEvent` (with stable id), `Ending`, `VoicingOverride`, serde JSON,
> `schema_version` with a migration framework (`migrate(value) -> Song`), and preservation of
> unknown fields. Implement the chart text format parser and printer with round-trip tests.
> Add 5 fixture songs in `/fixtures` (use original or public-domain progressions, e.g. a
> blues, rhythm changes, a minor ii–V–i tune, an AABA form, one with first/second endings).
> Generate TypeScript types with tauri-specta (or ts-rs if tauri-specta is a poor fit — tell
> me why) into `app/src/generated/`.

**Done when:** JSON and text round-trip for all fixtures; TS types build in the frontend.

**Status: ✅ Done (`3777a27`, `0fa55c3`, `fdb3679`).**

Done:
- `Song`, `Meta`, `Section`, `Bar`, `ChordEvent` with a stable id, and `Ending`.
- serde JSON, `schema_version` with step-wise migrations, unknown fields kept at every
  level.
- Validation and `played_bars` (both extras).
- The text format parser and printer, with round-trip proptests.
- **Fixtures:** six `.jchart`/`.chart` pairs. Five are original tunes with made-up titles:
  - `tuesday-blues`: jazz blues in F.
  - `quick-changes`: rhythm changes, AABA, with the A turnaround as 1st/2nd endings.
  - `lantern-waltz`: D minor ii–V–i tune in 3/4, with explicit beats.
  - `harbor-lights`: AABA ballad, with unicode symbols (`C7♭9`, `Gø7`).
  - `two-roads`: intro plus an A with endings of different lengths.

  The sixth, `autumn-leaves`, is kept from before.
  `crates/chart-model/tests/fixtures.rs` runs over every pair in the folder:
  - JSON saves byte-identical and validates cleanly.
  - Text prints byte-identical and matches the JSON.
  - Every symbol parses with theory-core.
  - Endings play as specified.
- **TS types:** `specta::Type` derives behind an optional `specta` feature of chart-model,
  so the wasm build stays clean. The app registers `Song`, and the bindings now go to
  `app/src/generated/bindings.ts`. `app/src/model.ts` names the shapes for app code.
  Vitest checks a typed literal and that every fixture fits.

Differences:
- **No `VoicingOverride` type:** overrides are stored as raw JSON until phase 6 defines
  their shape. In TS they are `JsonValue`, a specta-only type. specta refuses to export
  `serde_json::Value` because its numbers may be 64-bit.
- **Migration API:** `Song::from_json` runs the migrations; there's no public
  `migrate(value) -> Song`.
- **Two TS shapes per type:** `#[serde(default)]` gives each type a `_Serialize` shape
  (every field present) and a `_Deserialize` shape (defaults optional). tauri-specta will
  use each one where it belongs once phase 4 adds commands.
- **Text format clarification:** an ending's first bar is always spelled out when
  printed. Parsing still accepts `%` there.

---

## Phase 4 — Library: files, index, save (`library` + Tauri commands)

**Prompt:**
> Implement the hybrid storage in CLAUDE.md. In `library`: scan a user-chosen library folder
> for `*.jchart`, build a SQLite index (rusqlite, bundled) in the app data dir with title,
> composer, key, style, tempo, tags, path, mtime, id; rebuild the index if missing or
> corrupt; watch the folder with `notify` and update incrementally; atomic save (temp file in
> same dir, fsync, rename); setlists as `*.jset` JSON files listing song ids. Expose Tauri
> commands: `choose_library_folder`, `list_songs(query, filters)`, `load_song`, `save_song`,
> `new_song`, `delete_song` (move to trash, not hard delete), `list_setlists`, `save_setlist`.
> Persist the chosen library folder in app config. Write integration tests with a temp dir.

**Done when:** I can pick a folder, see fixtures listed, search by title/key/tag, and edits
saved externally show up without restarting.

**Status: ✅ Done (`3a8bbc1`, `6e6e374`).** The
automated parts of "done when" pass. The folder picker itself has not been clicked through
yet; try it with `just dev`.

Done:
- Folder scan for `*.jchart` and `*.jset`.
- **SQLite index** (rusqlite, bundled) in the app data dir: title, composer, key, style,
  tempo, tags, path, mtime and id, plus size, time signature and load error. It's rebuilt
  when missing, corrupt or from another schema version.
- **Search:** free text plus filters (`SongFilters`: key, style, all of a list of tags;
  case-insensitive). Also distinct keys, styles and tags for filter menus (`Facets`).
- **Watching:** `notify` (through `notify-debouncer-mini`, 300 ms). Any relevant change
  triggers an incremental refresh, which re-reads only files whose mtime or size changed.
  The app then emits `library-changed`, and the UI re-queries. Checked live: an edit made
  outside the app showed up in the running app's index within 2 seconds.
- **Saving:** atomic save, plus validate-before-save.
- **Setlists:** `*.jset` (`Setlist` in chart-model), listed and saved atomically.
- **Commands:** `choose_library_folder`, `current_library`, `list_songs(query, filters)`,
  `library_facets`, `load_song`, `save_song`, `new_song`, `delete_song` (to the system
  trash), `list_setlists`, `save_setlist`. Errors are typed (`CommandError`: `no_library`,
  `invalid` with issues, `outside_library`, `failed`).
- **Safety:** library methods refuse paths outside the folder, with the wrong extension
  or with `..`.
- **Settings:** the library folder is remembered in `settings.json` in the app config dir.
  Unknown settings are kept.
- **UI:** a minimal library screen with folder picker, search box, key and tag filters
  and a song table. Unreadable files are listed with their error.
- **Tests:**
  - Integration tests in `crates/library/tests/library.rs` (temp dirs, fixtures): search,
    save, new, delete, setlists, watcher, config.
  - Vitest tests for App and LibraryView.

Differences:
- **Extra commands** the UI needed: `current_library` and `library_facets`.
- **New songs** start with one empty section `A` and are named after the title
  (`my-tune.jchart`, `my-tune-2.jchart`).
- **`save_setlist(path: null, …)`** creates a new file and assigns an id if it's empty.
  There's no separate `new_setlist`.
- **Trash:** the real-trash test is `#[ignore]`d so test runs don't fill your trash. Run
  it with `cargo test -p guidetone-library --test library -- --ignored`. Other tests
  inject a plain delete.

---

## Phase 5 — Editor UI and chart rendering (React)

**Prompt:**
> Build the editor. Zustand store holding the open `Song` with Immer and patch-based
> undo/redo (Cmd/Ctrl+Z, Shift+Cmd/Ctrl+Z). Library sidebar (search, filters, setlists).
> Chart view: custom SVG renderer for a lead-sheet style chord chart — section labels,
> 4 bars per line by default, barlines, repeats, first/second endings, `%` bar repeats,
> multiple chords per bar, jazz-style chord typography (superscript extensions, ø, Δ option).
> Editing: click a bar to edit its chords inline (validated live via `parse_chord`), add /
> remove / reorder sections and bars, edit form and metadata, and a "text mode" toggle that
> edits the chart text format directly. Dirty-state indicator and save prompt on close.
> Keep the renderer a pure function `Song -> SVG layout` so it can move to Rust later.

**Done when:** I can create, edit, and save a full tune without touching JSON.

**Status: ✅ Done.** Built in four steps, one commit each.

Step 1, store and app shell:
- **Store:** Zustand + Immer in `app/src/document/store.ts`. Each edit keeps its forward
  and inverse patches.
  - Undo and redo: Cmd/Ctrl+Z and Shift+Cmd/Ctrl+Z (Ctrl+Y also redoes). Inside text
    fields these are left to the browser.
  - Typing in one field coalesces into a single undo step.
  - Dirty means the history position differs from the saved one, so undoing back to the
    save clears the dot.
- **Actions:** `app/src/document/actions.ts` handles IPC: open, save (Cmd/Ctrl+S), new
  and delete. Before replacing or closing a song with unsaved changes it asks Save, Don't
  Save or Cancel. This covers opening another song, creating one, changing folder and
  closing the window.
- **Library sidebar:** folder, new song, search, key and tag filters, the song list, and
  setlists with their songs resolved by id. Missing songs are flagged.
- **Editor shell:** toolbar (undo, redo, save, delete), a dirty dot, save warnings and
  errors listed with their paths, a metadata panel (title, composer, key, style, time,
  tempo, tags), and a form summary that the chart view will replace.
- **Permissions:** `core:window:allow-destroy` (close guard) and `dialog:allow-message`.

Step 2, chart rendering:
- **Chord parts in Rust:** `ChordSymbol::parts()` in theory-core splits a chord into
  root, quality, major seventh, extension, sus, alt, alterations, added, omitted, bass
  and spelled notes. `Display` is now built from the parts, so canonical text and the
  parts can't disagree.
- **Commands:** `parse_chord` and `parse_chords` (batched). A symbol that won't parse is
  data, not a command error.
- **`layoutChart(song, parsed, options)`** in `app/src/chart/layout.ts` is a pure
  function returning positioned items:
  - Header: title, composer, style, tempo, key, and time when not 4/4, plus the form.
  - Each section drawn once, in first-played order, starting on its own line with its
    key boxed and its label beside it.
  - 4 bars per line, chords placed by beat, a chord too wide for its beats shrunk.
  - `%` for a repeated bar, except the first bar of an ending.
  - Repeat signs on sections the form plays more than once.
  - 1st/2nd endings as brackets, later endings starting under the first, continuation
    lines without a hook.
  - Double barlines between sections; a final barline only where the form ends,
    otherwise a "→ A" jump.
- **Typography** (`typography.ts`): root and `m` on the baseline; extension and
  modifiers raised (`ø7`, `°7`, `Δ7♯11`, `7alt`); ♭/♯ glyphs; slash bass. Δ7 or maj7 is
  a setting kept in local storage.
- **SVG renderer** (`ChartSvg.tsx`): real repeat signs with dots, final barlines and
  brackets. Symbols that won't parse are drawn as written, red with a wavy underline.
- **Visual check:** all six fixtures rendered (headless Firefox screenshots) and fixed
  until they read correctly.

Steps 3–4:
Step 3, editing:
- **Bar text in Rust:** the text format's bar-cell rules moved into
  `chart-model/src/text/cell.rs` (`parse_bar_cell`, `format_bar_cell`), shared by the
  whole-chart parser and printer. New commands `parse_bar` and `format_bar` give the
  editor exactly the same rules as text files.
- **Edits** (`app/src/document/edits.ts`): pure Immer recipes, each one undo step:
  - set a bar's chords (ids kept by position; an unchanged bar is no edit);
  - insert, append, move and delete bars;
  - add, rename and remove sections; add and remove endings; set the form.
  - Removing chords drops their voicing overrides.
  - New chord ids: 8 chars of `[a-z0-9]`, unique in the song, as in Rust.
- **In the chart:**
  - Click a bar (or focus it and press Enter) to type its chords in place.
  - The input is checked live: bar errors (uneven split, bad beats) block saving the
    bar; unreadable symbols warn and are kept as written.
  - `%` copies the bar before.
  - Enter or Tab saves and goes to the next bar, Shift+Tab to the previous one,
    Escape cancels.
  - The selected bar gets a toolbar: insert before or after, move left or right,
    delete.
- **Form and sections panel** beside the chart:
  - The form as text (`A A B A`), refusing unknown sections.
  - Per section: key (renaming updates the form), label, bar count, how often the
    form plays it, add bar, add or remove endings, remove section.
  - Add section (next free letter, 4 empty bars, appended to the form).
- **Reordering sections** is done by editing the form: the chart draws sections in
  the order the form first plays them.

Step 4, text mode:
- **Merge in Rust:** `Song::with_chart_text(base, text, next_id)` in
  `chart-model/src/text/merge.rs` reads text as a new version of a song. It keeps the
  song's id, schema version, unknown fields at every level, and voicing overrides of
  chords whose ids survive.
  - Chord ids carry over per section's bars and per ending. Unchanged bars are matched
    by longest common subsequence, so inserting or deleting a bar doesn't shift the
    others. A respelled stretch of the same length keeps ids by position.
  - A renamed section key starts with fresh ids.
  - New ids never reuse one the song had.
  - Tested on all six fixtures: applying a song's own text gives back exactly the same
    song.
- **Commands:** `song_to_text` and `song_from_text` (fresh ids from `uuid` v4 bytes; the
  app now depends on `uuid` directly).
- **Text view:** a Chart/Text switch above the editor. Text that reads is applied after
  a 300 ms pause or on blur, one undo step per focus of the text box. A problem shows
  its line, which you can click to select; the chart keeps the last version that read.
  Edits from elsewhere (undo, metadata) reprint the text.
- **Pending edits are flushed before save and leave** (`document/pending.ts`): the text
  view and an open inline bar editor apply what's typed before Save, Ctrl/Cmd+S, opening
  another song or closing the window, so the last keystrokes are never lost.

Differences from the prompt:
- Text mode is a separate view, not side by side with the chart.
- `#` comments typed in text mode are not kept: the document has nowhere to store them.

Known gaps in the chart:
- No D.C. or Fine marks; "→ A" stands in.
- Widths are estimated, not measured.
- ♭/♯ use whatever system font has them.

Not planned yet:
- Reloading the open song when its file changes outside the app.
- Renaming the file when the title changes.
- Creating or editing setlists in the UI.

---

## Phase 6 — Voicings, inversions, fingerings

**Prompt:**
> In `theory-core`: piano voicing generator (shell, rootless A/B, drop-2, upper-structure
> triads, all inversions) within a configurable range, and a guitar fingering search per
> CLAUDE.md (standard tuning, configurable tuning and capo; span limit; required tones;
> ranked by position and voice-leading distance from the previous chord). Expose
> `voicings(symbol, instrument, options, previous)` as a Tauri command. In the UI: a
> diagram panel for the selected chord with a piano keyboard SVG and guitar chord-box SVG
> (custom SVG, or SVGuitar if simpler), next/prev voicing, and "pin this voicing" which
> writes to `voicing_overrides`. Toggle to show diagrams inline under the chart.

**Done when:** every fixture chord shows at least one playable guitar fingering and piano
voicing; proptests assert required tones and span limits.

**Status: ✅ Done (4 steps).**

Steps:
1. Piano voicings in `theory-core`.
2. Guitar fingering search in `theory-core`.
3. `voicings` command; diagram panel (keyboard and chord box), previous/next, pin.
4. Inline diagrams under the chart; the "done when" fixture test.

Decisions:
- **Pins store exact notes** (decided before step 1). `voicing_overrides[chord_id]` holds
  `{"piano": {"notes": [52, 57, 58, 62], "template": "rootless_a"}, "guitar": {"frets":
  [null, 3, 5, 3, 4, null], "tuning": [40, 45, 50, 55, 59, 64], "capo": 0}}`, either part
  optional. A pin stays as chosen even if the generator changes. No schema bump: the
  value shape was undefined and every file has it empty.
- **Diagrams are custom SVG**, no SVGuitar.

Step 1, piano voicings (`crates/theory-core/src/voicing/`):
- **`Palette`:** a chord's guide tones (3rd, or sus 4/2, or a natural 11 in a chord with
  no 3rd; 7th or 6th) and the tensions its function allows, never contradicting what's
  written.
  - Dominant: 9/b9/#9, #11, 13/b13 where the symbol leaves them open. `C7b9` gets no
    natural 9; `7alt` keeps exactly b9 #9 #11 b13.
  - Major 7th and 6th: 9, #11. Minor 7th and 6th: 9, 11.
  - Half-diminished (`ø7` and `m7b5` alike): 11.
  - Triads, dim, aug and power chords: nothing extra.
- **Templates:** shell (1-3-7, 1-7-3), rootless A (3-5-7-9, 13 for the 5 on dominants)
  and B (7-9-3-5), drop 2 (all four inversions), close (every inversion; the fallback
  for any chord), and upper-structure triads on II, bIII, bV, bVI and VI over a 3–7 or
  7–3 shell, only when the chord allows every triad tone.
- Each shape is placed in every octave that fits the range (default E2–C6).
- A slash bass goes underneath.
- Seconds and thirds below C3 are left out (low interval limit).
- **Ranking**, in semitones: the register (distance of the average note from middle C)
  plus a template preference (rootless 0, shell 1, drop 2 2, upper structure 3, close 4).
  With a previous voicing, voice-leading distance is added and the register counts a
  quarter. A ii–V–I chain comes out as the textbook rootless A/B alternation.
- **Tests:**
  - Unit tests: rootless spellings, ii–V voice leading, drop 2 inversions, where upper
    structures are allowed, slash bass, options.
  - A proptest over random symbols: ascending, in range, no mud, only allowed tones,
    guide tones present, bass lowest, never empty.
  - Every fixture chord has a piano voicing (`chart-model/tests/fixtures.rs`).
- Note: tensions are spelled by interval (`#9` of A is B#), per the theory-core rules.

Step 2, guitar fingerings (`crates/theory-core/src/voicing/guitar.rs`):
- **Search:** every window of `max_span` frets up the neck (default 4, up to fret 15);
  each string muted, open, or one allowed tone in the window. Pruned on the way (too
  many tensions, too few strings left, a second inner mute). Under 10 ms per chord in
  release.
- **Options:** tuning (default standard), capo (frets count from it), span, highest
  fret, fewest strings (3), required roles, most tensions (1), target position (3),
  result limit (64).
- **Kept when:**
  - The required roles are present. The default is 3rd, 7th and a new `Colour` role:
    the tones the symbol spells out (written alterations, the 9 of `9` and `6/9`, the
    13 of `13`, `add` tones). All of them when one or two, any two of more; for `alt`,
    any altered tension. Roles compare by pitch (`Cdim13`'s 13 is its bb7).
  - The lowest note is the slash bass, else the root, 3rd, 5th or 7th.
  - At most one inner muted string.
  - At most four fingers, where an index barre counts as one (nothing open or muted
    under it).
- **Fingering output:** frets per string, fingers (1–4), barre, sounding notes with
  their tones and names, and the position (lowest fret) for drawing a chord box.
- **Ranking**, tuned by printing real progressions:
  - Distance from the target position, plus a cost for: strings other than 4, a
    non-root bass (5), tensions (2), doubled notes (1), minor and major seconds
    between neighbours (3 and 1), and an inner mute (2).
  - With a previous chord, voice-leading distance is added and position counts half.
  - The Autumn Leaves chain comes out as root-position shapes moving a step or two.
- **Tests:**
  - Unit tests: standard shapes (3x343x, x3545x, x5756x, x2323x, x32000), the F barre
    with fingers, slash bass, colour tones, capo and drop D, voice leading.
  - A proptest over random symbols and options (capo, span, tuning): span, frets,
    string count, roles, allowed tones, bass, tensions, fingers. 128 cases by default;
    `PROPTEST_CASES` raises it.
  - Every fixture chord has a guitar fingering.

Step 3, the command, diagram panel and pins:
- **Pins are typed** (`chart-model/src/pin.rs`): `VoicingPin { piano, guitar }`,
  `PianoPin { notes, template }`, `GuitarPin { frets, tuning, capo }`. Unknown fields
  are kept at each level.
  - `voicing_overrides` is now `BTreeMap<ChordId, VoicingPin>`, so TS gets real types;
    the `JsonValue` stand-in is gone.
  - Malformed pins are validation errors: empty or unordered notes, frets that don't
    match the tuning, nothing sounding.
  - The format is documented in CLAUDE.md.
- **`theory-core` additions:**
  - `check_notes(chord, notes)` names each note's degree and lists plain problems ("has
    A, which G7#9 doesn't allow", "has no 3rd", "doesn't have E in the bass").
  - `fingering_from_frets` rebuilds a pinned fingering.
  - Major 7ths now allow 13, per CLAUDE.md.
- **`chord_voicings(song, chord_id, settings)`** in `chart-model/src/voicings.rs`
  (chart-model now depends on theory-core; both stay wasm-clean):
  - Finds the chord before in playing order (form and endings rule). Its pin, or else
    its best voicing, is the "previous" the ranking leads from.
  - Returns display-ready views (notes, degrees, names; guitar frets, fingers, barre,
    position) and the chord's pin.
  - The pin is always in the list (first if the generator wouldn't produce it), with
    its problems.
  - Exposed as the `chord_voicings` command.
- **UI** (`app/src/voicing/`):
  - Pure layouts: `keyboardLayout` (whole octaves, at least two; labels drop a row when
    neighbours collide) and `chordBoxLayout` (from the nut when the shape fits five
    frets, else "Nfr"; x/o, fingers, barre, degrees looked up per string).
  - SVG renderers `Keyboard` and `ChordBox`.
  - `VoicingPanel` in the side column, above Form and sections, for the selected bar:
    - chord tabs when a bar has several chords;
    - a Piano/Guitar switch, and capo for guitar (kept in local storage);
    - "leading from Dm7";
    - ‹ › (or ←/→) through the ranked list;
    - "Pin this voicing" / "Unpin" / "Show pinned", each one undo step;
    - a warning with Unpin when the pin no longer fits.
  - The panel keeps showing the voicing you chose as the list re-ranks.
- **Not yet:** piano range and guitar tuning aren't editable in the UI (defaults E2–C6
  and standard tuning; capo is).
- Checked visually: keyboard and chord boxes rendered to images (headless Firefox).

Step 4, diagrams under the chart:
- **`song_diagrams(song, settings)`** walks the song in playing order and gives each
  chord its pin, else its best voicing leading from what the chord before shows. Chords
  come in first-played order, then chords of sections the form doesn't play.
  - A diagram is piano or guitar (with `pinned` and the pin's `problems`), `none` when
    nothing fits, or `error` when the symbol can't be read.
- **`chord_voicings` now leads from the same chain**, not from the previous chord's
  unled best, so the panel's first choice is exactly the chart's diagram (tested).
- **Speed:** a tune's guitar diagrams take 60–160 ms in release. Unoptimized they took
  1.6 s, so `theory-core` is built at `opt-level = 3` in dev and test profiles too
  (200 ms). Both voicing commands are `async`, so the search is off the main thread.
- **UI:** a "Diagrams" checkbox in the chart options (kept in local storage) shows
  cards under the chart, grouped by section, with their own Piano/Guitar switch and capo.
  - Each card shows the symbol, "pinned" or "pin doesn't fit" (with the problems as a
    tooltip), and a compact keyboard with a notes and degrees caption, or a chord box with
    its tab.
  - Clicking a card selects its bar, which opens the voicing panel.
  - Requests wait 200 ms after an edit.
- **Done when:** `every_fixture_chord_has_a_piano_voicing_and_a_guitar_fingering`
  passes; the proptests check required tones and the span limit.

---

## Phase 7 — Analysis and suggestions

**Prompt:**
> Implement harmonic analysis in `theory-core`: key estimation per section, roman numeral /
> function labels, detection of ii–V(–I) units, secondary dominants and tritone subs.
> Implement suggestions as a rule registry: each rule has an id, name, description,
> `applies(context) -> bool`, and `apply(context) -> Vec<Suggestion>` where a suggestion is a
> replacement for a span of chord events. Rules: available extensions by function, tritone
> sub, related ii insertion, backdoor ii–V, diminished passing chord, chromatic approach,
> Coltrane changes (flag as advanced). Also "suggest next chord" from the current context.
> UI: suggestions panel for the selection with preview (render the substituted bars) and
> accept/reject; accepting is a normal undoable edit. Optional roman-numeral overlay on the
> chart. Each rule gets its own test file with before/after progressions.

**Done when:** selecting a ii–V–I offers sensible subs and accepting one is undoable.

**Status: ✅ Done.**

Steps:
1. Analysis: key estimate, roman numerals and functions, ii–V(–I) units, secondary
   dominants, tritone subs. ✅
2. Suggestion rule registry with the substitution rules and their tests. ✅
3. Suggestions panel UI: preview, accept/reject, accepting is one undo step. ✅
4. Roman-numeral overlay on the chart; "suggest next chord". ✅

Step 1, analysis (`crates/theory-core/src/analysis/`, `chart-model/src/analysis.rs`):
- **Keys:** `Key::parse` reads `G minor`, `Bb`, `Gm`, `F# min`, `E♭ Major`.
  - `estimate_key` scores all 24 keys. The score adds up:
    - fit of the chord tones (root, 3rd, 5th and 7th);
    - beats on the tonic chord;
    - V–I and subV–I cadences;
    - starting or ending on the tonic.
  - The chart's key gets +0.25, so a section leaves it only when another key is clearly
    better.
  - A bare m7 counts half as a minor tonic, since it is usually a ii.
  - In a blues (starts on I7, has IV7) the I7 is the tonic and both chords count as in the
    key.
- **Numerals** follow lead-sheet conventions:
  - Degrees are measured against the tonic's major scale, in minor keys too (`bIII`,
    `bVI`, `bVII`).
  - Chromatic roots get the usual names whatever their spelling (`E7` in Eb is `bII7`).
    The tritone is `#IV`, or `bV` when spelled on the 5th's letter.
  - Minor keys take the jazz reading: i, iiø7, bIIImaj7, iv7, V7, bVImaj7, bVII7.
- **Functions:** tonic, predominant, dominant, secondary dominant (`V7/ii`), tritone sub
  (`subV7/I`), backdoor dominant, related ii (`ii7/IV`), tonicized, passing diminished,
  borrowed, unknown.
  - A dominant 7th is named by where it goes. If it goes nowhere in particular, it is
    named by the chord a 5th below when the key has one (`D7#11 Dm7` → `V7/V`), else by
    its degree (the blues `IV7` is predominant).
  - Diatonic chords keep their own numeral even inside a ii–V. Only a non-diatonic ii
    gets `ii7/X`.
- **Units:** standard, tritone-sub and backdoor (iv–bVII7–I).
  - The V can be several dominants on one root (`Bb13sus4 Bb7#9`).
  - A ii–V that doesn't resolve counts only when its target is a chord of the key.
  - A V–I with no ii is a unit too, for "related ii insertion" in step 2.
- **`song_analysis`** gives each section a key (with confidence) and labels each chord.
  - The song is analysed in playing order, looping back to the top, so units across
    section ends and the turnaround are found.
  - A chord is labelled where it is first played. Unplayed sections and endings are
    analysed as their bars plus each ending.
  - Unreadable symbols get an error and are skipped.
- **`analyze_song`** command; TS names in `app/src/model.ts`. No UI yet (step 4).
- **Tests:**
  - Unit tests per key, numeral, function and unit kind.
  - Proptests: every chord gets a label; transposing a passage keeps its labels and units.
  - Fixture tests (`chart-model/tests/analysis.rs`, which also prints every chart with its
    labels): Autumn Leaves in G minor with ii–V–Is into Bb and G minor; the blues reads
    as a blues; the rhythm-changes bridge stays in Bb.
- **Open question:** the Two Roads bridge (`Gm7 C7 Fmaj7 % Fm7 Bb7 …`) comes out in F
  major (confidence 0.21), not C. Both readings are defensible; revisit if the overlay
  makes it look wrong.

Step 2, suggestions (`crates/theory-core/src/suggest/`, `chart-model/src/suggestions.rs`):
- **Registry:** a `Rule` trait (`id`, `name`, `description`, `advanced`,
  `applies(cx)`, `apply(cx)`). `rules()` lists them; `suggest(cx)` runs those that apply,
  without repeats.
  - The `Context` holds the analysed passage in playing order and the selection as an
    index range.
- **Suggestions:** a suggestion is a list of edits. Each edit replaces one chord with
  chords that fill exactly its beats, so bars never change length and the app can apply
  an edit by chord id.
  - An inserted chord takes the second half of the chord it splits (the first half when
    beats are odd).
  - Computed roots get the usual spelling (`B7`, not `Cb7`; `Gb7`, `Db7`).
- **Rules,** each in its own file with before/after tests:
  - **Tritone sub:** `Db7` for `G7`, and `Abm7 Db7` for `Dm7 G7`.
  - **Related ii:** `G7` becomes `Dm7 G7` (or `m7b5` before a minor target), unless the
    ii is already there.
  - **Backdoor:** `Fm7 Bb7` for the ii–V into a major chord; a lone V shares its beats.
  - **Diminished passing chord:** between roots a whole step apart, up or down.
  - **Chromatic approach:** the target's chord type, a half step above.
  - **Extensions by function:** a dominant into major takes 9, 13 or #11; into minor
    b9, b13 or alt. Major chords take maj9, 6/9 or maj7#11; minor 7ths m9 or m11; minor
    tonics m6, m6/9 or mMaj7.
  - **Coltrane** (advanced): ii–V–I with a held I becomes a cycle of major 3rds.
- **`song_suggestions(song, selection)`** reads the song the same way `song_analysis`
  does; that code is now shared. Results use rule names and chord ids, and the replaced
  chords are `BarChord`s.
  - Exposed as the `suggest_substitutions` command. "Suggest next chord" moves to step 4
    with the overlay.
- **Tests:**
  - Rule tests.
  - A proptest: edits are sorted and fill their chord's beats, and symbols round-trip.
  - Every chord of every fixture as a selection gives well-formed suggestions.
  - A test prints what Autumn Leaves gets per bar.
- **Phase 6 fix (guitar):** random proptest cases found chords that got no fingering:
  - `Bbaug7add9add13/Bb` (capo 2) and `Bm(add9)-9/E` (capo 4) at a 3-fret span: the
    written colour tones don't fit. The search now runs again without the colour tones,
    so the 3rd, 7th and bass stay and the chart still shows something (unit test).
  - `Cmno5/E` with the capo at 3 and a 3-fret span: no shape exists at all, so the
    diagram shows nothing. The proptest now requires a fingering only from a 4-fret span
    up; 20,000 cases pass.

Step 3, the suggestions panel (`app/src/suggest/`):
- **`SuggestionsPanel`** sits in the side column under the voicing panel and covers the
  selected bar's chords.
  - It calls `suggest_substitutions` whenever the song or the bar changes.
  - Suggestions are grouped by rule; the rule's description is the heading's tooltip.
    Coltrane changes are under a closed "Advanced".
  - Clicking a suggestion opens its preview: each bar it changes, before (struck
    through) → after, as chart text (`Cmaj7(3) C#dim7(1)` when the beats differ).
  - **Accept** is one undo step, labelled with the suggestion. The list then refreshes
    for the new chords.
  - **Dismiss** hides a suggestion for as long as that bar stays selected.
- **`applySuggestion`** (`document/edits.ts`) replaces each chord in its bar:
  - The replacement with the same symbol keeps the chord's id, else the first one does.
    A pin follows its chord and warns if it no longer fits (never silently changed).
  - New chords get new ids. Several edits in one bar are applied from the last chord
    back.
  - It changes nothing, and returns false, if a chord is gone or respelled since the
    suggestion was made.
- **Tests:** `applySuggestion`, the preview helpers, and the panel (grouping, Advanced,
  preview, accept → one undo step → undo, dismiss, empty bar, failure).
- **Done when** (phase 7): selecting a ii–V–I offers sensible subs and accepting one is
  undoable. The chart-model test `a_ii_v_i_offers_subs` and the panel's accept/undo test
  cover it.
- **Not checked in the running app yet** (no visual check this step).

Step 4, the overlay and next chord:
- **Analysis overlay** (`chart/useAnalysis.ts`, `ChartSvg`):
  - An "Analysis" checkbox by the chart, remembered with the chart settings, off by
    default. Only while it is on, `analyze_song` is asked 200 ms after the last edit.
  - Each readable chord gets its label (`V7/ii`, `subV7/I`) in small italics under the
    symbol, coloured by function: dominants orange, predominants and related iis blue,
    tonics green, the rest grey. The tooltip reads "A7: V7/ii, secondary dominant, in D
    minor".
  - Each section's estimated key goes next to its label ("Bridge · F major").
  - If the command fails, the chart just shows no numerals.
- **Suggest next chord** (`theory-core/src/suggest/next.rs`, `next_chords`): chords that
  usually follow, by what the chord does where it stands, most usual first. See the
  module doc for the list.
  - A dominant resolves (down a 5th, or a half step for a tritone sub) to the key's own
    chord there, so `A7` in C goes to `Dm7`. It can also keep the cycle going, or go
    deceptively to vi (bVI in minor).
  - A ii goes to its V7 or that V's tritone sub. A tonic moves to ii, vi, IV or VI7; a
    minor tonic to iiø, iv, bVI or V7b9.
  - Other major chords go to the minor iv, #iv°7 or V7; a °7 resolves up a half step.
  - The key's I and ii are added last.
- `song_next_chords(song, after)` in chart-model reads the chord where it is first
  played. The command is `suggest_next_chords`.
- **In the UI:** an empty selected bar shows "Next chord · after Cmaj7" in the
  suggestions panel. Each idea shows its reason. Clicking one fills the bar with it for
  the whole bar, as one undo step ("Add A7").
  - `chordBefore` (`document/edits.ts`) finds the chord to follow: the last chord
    before the bar, skipping empty bars, through the section's bars for an ending.
- **Tests:** next-chord rules in theory-core, `song_next_chords`, `chordBefore`, the
  overlay on and off, and next chord in the panel (fill, undo, start of a section).
- **Not checked in the running app yet**, steps 3 and 4 alike.

---

## Phase 8 — Import and export (`chart-io`)

**Prompt:**
> Implement in `chart-io`, each behind a trait `Importer` / `Exporter` with fixtures and
> round-trip tests where the format allows: (1) iReal Pro — parse `irealb://` and
> `irealbook://` URLs and exported HTML playlists, including the obfuscated chord string,
> section markers, repeats, endings, and time signatures; export a single song back to an
> `irealb://` URL. (2) ChordPro — import/export `{title}`, `{key}`, sections, and inline
> chords. (3) MusicXML — export harmony elements with measures and sections; import harmony
> from MusicXML lead sheets. (4) PDF — export the rendered chart via the webview print
> pipeline with a clean print stylesheet. Add Tauri commands and File menu items for
> import (single file, URL paste, batch playlist into the library) and export. Report
> unparseable chords per bar instead of failing the whole import.

**Done when:** a real iReal Pro playlist imports into the library with a per-song report.

**Status: 🟨 In progress (steps 1–4 done; real-playlist check pending).**

Steps:
1. iReal Pro import in `chart-io`: links, HTML playlists, obfuscation, sections,
   repeats, endings, time signatures, a per-song report. ✅
2. Importing in the app: Tauri commands and an Import panel for a file, a pasted link,
   and a whole playlist into the library, with the per-song report. Check it with a real
   iReal Pro export. ✅ (real-playlist check pending)
3. iReal Pro export: a song as an `irealb://` link, round-tripping with step 1. ✅
4. ChordPro import and export. ✅
5. MusicXML export and import (needs an XML crate: ask first).
6. PDF export through the webview's print, with a print stylesheet.

Step 1, iReal Pro import (`crates/chart-io/src/ireal/`):
- **Traits** (`lib.rs`):
  - `Importer` has `name`, `detects` and `import`. An import returns songs, failed
    songs (with a reason) and the playlist name.
  - Ids come from the caller through an `Ids` trait (song ids and chord ids), so the
    crate stays free of randomness and wasm-clean.
  - Each song has `notes`: a `BarPlace` (section, ending, index) for each chord that
    doesn't parse, and song-level notes for what was left out.
- **Links:** `irealb://` and `irealbook://`, alone or found in an HTML page.
  - Percent-decoded, keeping `+` (the augmented sign). Songs are split on `===`, with
    the playlist name last.
  - Fields: current format title, composer, style, key, chart (found by its
    `1r34LbKcu7` prefix) and tempo two fields after it; older format title, composer,
    style, key, chart.
  - Conventions undone: "Kosma Joseph" → "Joseph Kosma" (two words only), "Girl From
    Ipanema, The" → "The Girl From Ipanema", `G-` → "G minor", tempo 0 → none.
- **Obfuscation** (`obfuscation.rs`): the 50-character block swap, which is its own
  inverse (proptest), and the `XyQ`/`LZ`/`Kcl` abbreviations. `irealbook://` charts
  aren't shuffled.
- **Chart** (`chart.rs`): bar lines, cells, `x`/`r`/`n`, marks, `T44`, `N1`, staff
  text, alternate chords. Spaces straight after a closing bar line are layout and are
  dropped; elsewhere a bar of spaces is an empty bar.
- **Beats:** each chord takes its cells (the chord and the spaces after it), scaled to
  the bar. If that isn't whole beats, the bar is split evenly with the odd beat first,
  which gives 2+1 in 3/4.
- **Structure** (`structure.rs`):
  - Sections are split at rehearsal marks: `*i` is Intro, `*V` is Verse, and bars
    before the first mark are an Intro.
  - `{ … }` plays a section twice; `{ … N1 … } N2 …` gives it endings.
  - A section written out again (the last A) reuses its key if it plays what that
    section plays next, otherwise it becomes `A2` with label A.
  - Other repeats are written out as played and reported. The sections then collapse
    again where they repeat.
- **Symbols** (`symbol.rs`):
  - `^7` → maj7, `-` → m, `h7` → m7b5, `o7` → dim7, `-^7` → mMaj7, `69` → 6/9,
    `2` → add9, `-b6` → m(b13); `W/G` is the chord before over G.
  - Every iReal quality parses except `7susadd3`, which is reported.
- **Reported, not imported:** staff text (`<D.C. al Coda>`, `<3x>`), segno and coda
  signs, N.C. part-way through a bar (N.C. for a whole bar is an empty bar), and time
  signature changes. A song has one time signature, so those bars carry their own
  beat count and validation warns.
- **Fixtures** (`fixtures/ireal/`): five fixture tunes as an HTML playlist plus the
  blues as an `irealbook://` link. They import with the same form shape, sections and
  played bars as the `.chart` fixtures (compared by notes, not spelling), with no
  notes and no validation issues.
- **Caveat:** the fixtures were encoded from the documented format, not exported from
  iReal Pro. Step 2's "done when" needs a real playlist.

Step 2, importing in the app:
- **Library** (`crates/library`):
  - `Library::add_song(song, folder)` saves a song as a new file named after its
    title, in the library folder or a subfolder (`Jazz Standards` → `jazz-standards/`),
    and indexes it. `new_song` uses it too. Scanning is recursive, so subfolders are
    part of the library.
  - `read_import(text)` picks the importer that recognises the text (only iReal Pro
    so far) and gives it `RandomIds`: UUID v4 songs and random chord ids, never
    repeated within one import.
- **Commands:**
  - `read_import_file` opens a file dialog (.html, .htm, .txt, up to 64 MB) and
    returns the file's name and text.
  - `preview_import(text)` returns the songs with their reports, the failed songs and
    the playlist name, without saving anything.
  - `import_songs(songs, folder)` saves them, one result per song, and a failure
    doesn't stop the rest.
  - chart-io's report types get serde and an optional `specta` feature. `BarPlace`
    indices are `u32`, since specta won't export `usize`.
- **UI** (`library/ImportDialog.tsx`): "Import…" next to "New song" in the library
  sidebar opens a panel.
  - **Source:** choose a file, or paste a link.
  - **Preview:** the playlist name, a count, and "Save into folder" (defaulting to the
    playlist name; empty means the library folder). Each song has a checkbox, title,
    composer · key · style and its notes. Bar notes read like "Bar 3 of A, ending 2:
    …". Songs whose title is already in the library start unticked, marked "already
    in your library", so importing a playlist again doesn't duplicate it. Songs that
    couldn't be read are listed with the reason.
  - **Import N songs** saves them and shows "Imported N songs into “…”", plus any that
    weren't saved. The library list refreshes.
- **Differs from the prompt:** there's no native File menu yet. The app has no menus
  at all, and replacing Tauri's default menu means rebuilding its Edit menu too, so
  import is a sidebar button for now. A real menu bar fits Phase 9.
- **Not done yet:** the done-when check with a real iReal Pro playlist, and a look at
  the panel in the running app.

Step 3, iReal Pro export (`crates/chart-io/src/ireal/export.rs`):
- **`Exporter` trait** (`name`, `export`). An `Export` is the text plus `notes`, using
  the same `Note` type as imports.
- **Fields:**
  - The title moves a leading article last; an empty title becomes "Untitled".
  - The composer becomes "Last First", or "Composer Unknown" if empty (the importer
    reads that back as no composer). An empty field would put `===`, the song
    separator, into the song.
  - Style defaults to Medium Swing. The key becomes `G-`/`Bb`; a key that doesn't
    read becomes C, reported. Then the tempo.
- **Chart:** sections are written in form order with rehearsal marks.
  - Marks come from the label or key: `*A`–`*D` (a letter and digits, so A2 is `*A`),
    `*i` for an intro, `*V` for a verse. Any other section gets its label as staff
    text, and is reported.
  - A run of plays equal to the section's ending count becomes `{ … |N1 … } N2 … ]`,
    and two plays without endings become `{ … }`. Every other play is written out,
    with that pass's ending.
  - In a bar, a chord takes as many cells as beats, with `,` after a one-beat chord.
    A bar the same as the one before is `x` (but not first in an ending), and an empty
    bar is `n` (N.C.). Then the abbreviations, the scramble and percent-encoding.
- **Chords** are rebuilt from `ChordSymbol::parts()` in iReal's code: `-`, `o`, `h`,
  `+`, `^`, `69`, alterations, `alt`, `sus`, `add`, `/bass`.
  - A plain triad with `#5` becomes `+`; minor with `b13` becomes `-b6`.
  - Other alterations on a triad, and omitted tones, are left out and reported.
  - Unparseable symbols are written as they stand, and reported.
- **Round trip:** every `.chart` fixture exports and reads back with the same meta,
  form shape, section count and played bars, with no notes. A proptest of random
  songs (sections with 0, 2 or 3 endings, random forms) reads back to the same played
  bars; it also passed with 20,000 cases.
- **App:**
  - `export_ireal(song)` command.
  - "Export…" in the editor toolbar opens a panel with the link (the song as it
    stands, unsaved edits included). Copy link uses the clipboard, and says so if it
    can't. The notes are listed with their bars.
- **Not checked:** opening an exported link in iReal Pro itself.

Step 4, ChordPro (`crates/chart-io/src/chordpro/`), plus shared pieces:
- **Shared** (`sections.rs`): what iReal did privately now serves both formats.
  - `build` reads bars (named, with repeat signs and ending numbers) into sections and
    a form.
  - `blocks` plans how the form is written: `Endings`, `Twice` or `Once`. Both
    exporters use it.
  - `beats` shares a bar's beats out by cells.
  - A `Name` is a key plus a label (`Verse 1` → key `Verse1`). Sections are reused by
    matching base keys.
- **Reading** (`read.rs`):
  - Directives: title, composer, key (`Gm` → G minor), tempo, time, `meta: style` and
    `meta: tag`.
  - Sections: `start_of_…`/`end_of_…` and the short forms, with a label from the
    value or `label="…"`.
  - `{chorus}` plays the last chorus again, and `{new_song}`/`{ns}` splits songs. Tab
    and other non-chord blocks are skipped.
  - **Grids:** `|`, `||`, `|.`, `|:`, `:|`, `:|:`, `|1`, `:|2`, `|2>`. Cells: `.`/`/`
    hold, `%` and `%%` repeat, `C~G` is two chords in a cell. Labels before the first
    bar line and comments after the last are skipped.
  - **Lyric lines:** with `|` outside brackets, the chords between two bar lines share
    a bar; otherwise each chord gets a bar, a guess that is reported. `[*…]` is an
    annotation and `[N.C.]` an empty bar.
  - Paragraphs outside sections are sections named A. The lyrics themselves are
    dropped: a chord chart has nowhere to keep them.
- **Writing** (`write.rs`):
  - Directives, then one `{start_of_grid label="…"}` per block, four bars a line.
  - Cells are chord-then-dots per beat, `%` for a repeated bar and dots for an empty
    one.
  - `|:` … `|1` … `:|` `|2` … for endings, and `|:` … `:|` for twice. A bar line at a
    line break is split: its end-repeat part ends the line, and its start-repeat and
    ending number open the next.
- **Fixtures** (`fixtures/chordpro/`): Quick Changes as a grid (repeat, endings, `%`, a
  label and a trailing comment), and Tuesday Blues as a lyric sheet with bar lines.
  The words are made up. Both read back to the `.chart` fixtures' played bars.
- **Round trip:** every fixture, and a proptest of random songs, which also passed
  with 20,000 cases (as did iReal's).
- **App:**
  - Import also reads ChordPro, from `.cho/.chordpro/.chopro/.crd/.pro` files or
    pasted text.
  - Export has a format choice, iReal Pro or ChordPro, with Copy and Save…:
    `export_song(song, format)` and `save_export(song, format)`. The latter asks
    where to save and writes atomically. iReal saves as an HTML page holding the link
    (`ireal::html_page`), the shape of iReal's own export, which also imports back.
    ChordPro saves as `.cho`.
  - `export_ireal` is replaced by `export_song`.
- **Not checked:** a ChordPro app reading our grids, and the save dialog in the running
  app.

---

## Phase 9 — Polish, packaging, iPad prep

**Prompt:**
> Add: app menus and keyboard shortcuts, transpose (whole song or section, with correct
> spelling), preferences (instrument, tuning, voicing defaults, chord typography), dark mode,
> debounced autosave, crash-safe recovery of unsaved edits. Package signed builds for macOS
> (.dmg) and Linux (AppImage + .deb). Then audit iPad readiness: touch target sizes,
> hover-only interactions, file access via the app Documents folder / Files app, and run
> `tauri ios init`. Write `docs/ipad-port.md` listing what works and what needs changes.

**Status: ⬜ Not started.**

---

## Later ideas

- MIDI playback of the chart with chosen voicings (Rust side or Tone.js).
- Rust-side chart layout returning SVG (shared by desktop, iPad and a WASM web build).
- Sync / collaboration via Automerge.
- Practice features: loop sections, tempo trainer, random-key drills.


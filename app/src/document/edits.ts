// Structural edits to a song, as Immer recipes: each takes the draft and changes it in
// place, and runs inside `useDocument.getState().edit(label, …)` as one undoable step.
// Pure apart from `newChordId`'s randomness, so they are easy to test.
import type { Draft } from "immer";
import type { BarRef } from "../barRef";
import type {
  Bar,
  BarChord,
  ChordEvent,
  GuitarPin,
  PianoPin,
  Section,
  Song,
  SuggestionView,
} from "../model";

const ALPHABET = "abcdefghijklmnopqrstuvwxyz0123456789";

/** Every chord id in the song. */
export function chordIds(song: Song): Set<string> {
  const ids = new Set<string>();
  for (const section of Object.values(song.sections)) {
    for (const bar of [...section.bars, ...section.endings.flatMap((e) => e.bars)]) {
      for (const chord of bar.chords) ids.add(chord.id);
    }
  }
  return ids;
}

/**
 * A fresh chord id not in `taken`: 8 chars of `[a-z0-9]`, made the same way as Rust's
 * `ChordId::from_random_bytes` (each random byte mod 36).
 */
export function newChordId(taken: Set<string>): string {
  for (;;) {
    const bytes = crypto.getRandomValues(new Uint8Array(8));
    const id = Array.from(bytes, (b) => ALPHABET.charAt(b % 36)).join("");
    if (!taken.has(id)) {
      taken.add(id);
      return id;
    }
  }
}

/** The bar list `ref` points into (a section's bars or one ending's), if it exists. */
export function barList(song: Song | Draft<Song>, ref: Omit<BarRef, "index">): Bar[] | undefined {
  const section = song.sections[ref.section];
  if (!section) return undefined;
  return ref.ending === null ? section.bars : section.endings[ref.ending]?.bars;
}

/** Where each chord is: chord id → its bar. */
export function chordBars(song: Song): Map<string, BarRef> {
  const out = new Map<string, BarRef>();
  for (const [key, section] of Object.entries(song.sections)) {
    const lists: [number | null, Bar[]][] = [
      [null, section.bars],
      ...section.endings.map((e, i): [number, Bar[]] => [i, e.bars]),
    ];
    for (const [ending, bars] of lists) {
      bars.forEach((bar, index) => {
        for (const chord of bar.chords) out.set(chord.id, { section: key, ending, index });
      });
    }
  }
  return out;
}

export function barAt(song: Song, ref: BarRef): Bar | undefined {
  return barList(song, ref)?.[ref.index];
}

/**
 * The bar played before `ref`, which `%` repeats: the previous bar in the same list, or
 * for an ending's first bar, the section's last bar.
 */
export function previousBar(song: Song, ref: BarRef): Bar | undefined {
  if (ref.index > 0) return barList(song, ref)?.[ref.index - 1];
  if (ref.ending !== null) return song.sections[ref.section]?.bars.at(-1);
  return undefined;
}

/**
 * The last chord written before `ref`: in earlier bars of its list, then (for an ending)
 * the section's own bars. Empty bars are skipped. Undefined at the start of a section.
 */
export function chordBefore(song: Song, ref: BarRef): ChordEvent | undefined {
  const list = barList(song, ref) ?? [];
  const earlier = [
    ...(ref.ending === null ? [] : (song.sections[ref.section]?.bars ?? [])),
    ...list.slice(0, ref.index),
  ];
  for (let i = earlier.length - 1; i >= 0; i--) {
    const last = earlier[i]?.chords.at(-1);
    if (last) return last;
  }
  return undefined;
}

function dropOverrides(draft: Draft<Song>, ids: Iterable<string>) {
  for (const id of ids) {
    // eslint-disable-next-line @typescript-eslint/no-dynamic-delete
    delete draft.voicing_overrides[id];
  }
}

/**
 * Replaces a bar's chords. Chords keep their ids position by position (so a voicing
 * chosen for "the second chord of bar 3" survives a respelling); extra chords get new
 * ids, and removed chords' voicing overrides go with them.
 */
export function setBarChords(draft: Draft<Song>, ref: BarRef, chords: readonly BarChord[]) {
  const bar = barList(draft, ref)?.[ref.index];
  if (!bar) return;
  const spelled = (list: readonly BarChord[]) =>
    list.map((c) => `${c.symbol}(${String(c.beats)})`).join(" ");
  if (spelled(bar.chords) === spelled(chords)) return; // not an edit: no undo step, not dirty
  const taken = chordIds(draft);
  const removed = bar.chords.slice(chords.length).map((c) => c.id);
  bar.chords = chords.map((c, i) => ({
    ...(bar.chords[i] ?? { id: newChordId(taken) }),
    symbol: c.symbol,
    beats: c.beats,
  }));
  dropOverrides(draft, removed);
}

/** Inserts an empty bar before or after `ref`; returns the new bar's ref. */
export function insertBar(
  draft: Draft<Song>,
  ref: BarRef,
  where: "before" | "after",
): BarRef | undefined {
  const bars = barList(draft, ref);
  if (!bars) return undefined;
  const index = where === "before" ? ref.index : Math.min(ref.index + 1, bars.length);
  bars.splice(index, 0, { chords: [] });
  return { ...ref, index };
}

/** Adds an empty bar at the end of a section's bars or one of its endings. */
export function appendBar(draft: Draft<Song>, list: Omit<BarRef, "index">): BarRef | undefined {
  const bars = barList(draft, list);
  if (!bars) return undefined;
  bars.push({ chords: [] });
  return { ...list, index: bars.length - 1 };
}

export function deleteBar(draft: Draft<Song>, ref: BarRef) {
  const bars = barList(draft, ref);
  const [removed] = bars?.splice(ref.index, 1) ?? [];
  if (removed)
    dropOverrides(
      draft,
      removed.chords.map((c) => c.id),
    );
}

/** Moves a bar one place left (-1) or right (+1) within its list; returns its new ref. */
export function moveBar(draft: Draft<Song>, ref: BarRef, delta: -1 | 1): BarRef | undefined {
  const bars = barList(draft, ref);
  const to = ref.index + delta;
  if (!bars || to < 0 || to >= bars.length) return undefined;
  const [bar] = bars.splice(ref.index, 1);
  if (bar) bars.splice(to, 0, bar);
  return { ...ref, index: to };
}

/** True for keys the text format can write: not empty, no spaces, `:`, `[` or `]`. */
export function isSectionKey(key: string): boolean {
  return key !== "" && !/[\s:[\]]/.test(key);
}

/** The first of A, B, C, … not used yet. */
export function nextSectionKey(song: Song): string {
  for (let i = 0; ; i++) {
    const key = i < 26 ? String.fromCharCode(65 + i) : `S${String(i - 25)}`;
    if (!(key in song.sections)) return key;
  }
}

/** Adds a section with four empty bars and plays it once at the end of the form. */
export function addSection(draft: Draft<Song>, key: string, label = key) {
  if (key in draft.sections) return;
  const section: Section = {
    label,
    bars: Array.from({ length: 4 }, () => ({ chords: [] })),
    endings: [],
  };
  draft.sections[key] = section;
  draft.form.push(key);
}

/** Removes a section, its places in the form and its chords' voicing overrides. */
export function removeSection(draft: Draft<Song>, key: string) {
  const section = draft.sections[key];
  if (!section) return;
  dropOverrides(
    draft,
    [...section.bars, ...section.endings.flatMap((e) => e.bars)].flatMap((b) =>
      b.chords.map((c) => c.id),
    ),
  );
  // eslint-disable-next-line @typescript-eslint/no-dynamic-delete
  delete draft.sections[key];
  draft.form = draft.form.filter((k) => k !== key);
}

/** Renames a section's key everywhere (the map and the form). */
export function renameSectionKey(draft: Draft<Song>, from: string, to: string) {
  const section = draft.sections[from];
  if (!section || from === to || to in draft.sections || !isSectionKey(to)) return;
  draft.sections[to] = section;
  // eslint-disable-next-line @typescript-eslint/no-dynamic-delete
  delete draft.sections[from];
  draft.form = draft.form.map((k) => (k === from ? to : k));
  if (section.label === from) section.label = to;
}

/** Adds an ending with one empty bar. */
export function addEnding(draft: Draft<Song>, key: string) {
  draft.sections[key]?.endings.push({ bars: [{ chords: [] }] });
}

export function removeEnding(draft: Draft<Song>, key: string, ending: number) {
  const section = draft.sections[key];
  const [removed] = section?.endings.splice(ending, 1) ?? [];
  if (removed)
    dropOverrides(
      draft,
      removed.bars.flatMap((b) => b.chords.map((c) => c.id)),
    );
}

/** Parses a typed form (`A A B A`); lists keys that aren't sections. */
export function parseForm(
  text: string,
  song: Song,
): { status: "ok"; form: string[] } | { status: "error"; unknown: string[] } {
  const form = text.split(/\s+/).filter((k) => k !== "");
  const unknown = [...new Set(form.filter((k) => !(k in song.sections)))];
  return unknown.length > 0 ? { status: "error", unknown } : { status: "ok", form };
}

/** Pins a voicing for one instrument, keeping the chord's pin for the other. */
export function pinVoicing(
  draft: Draft<Song>,
  chordId: string,
  pin: { piano: PianoPin } | { guitar: GuitarPin },
) {
  const current = draft.voicing_overrides[chordId] ?? {};
  draft.voicing_overrides[chordId] = { ...current, ...pin };
}

/** Removes one instrument's pin; the entry goes when nothing is left in it. */
export function unpinVoicing(draft: Draft<Song>, chordId: string, instrument: "piano" | "guitar") {
  const current = draft.voicing_overrides[chordId];
  if (!current) return;
  // eslint-disable-next-line @typescript-eslint/no-dynamic-delete
  delete current[instrument];
  if (Object.keys(current).length === 0) {
    // eslint-disable-next-line @typescript-eslint/no-dynamic-delete
    delete draft.voicing_overrides[chordId];
  }
}

/**
 * Applies a reharmonization suggestion: each edit replaces one chord (by id) with chords
 * filling its beats, in place in its bar. The replacement with the same symbol keeps the
 * chord's id (and its pinned voicing), else the first one does, so a pin follows its
 * chord and warns if it no longer fits; the others get new ids. Returns false, changing
 * nothing, when a chord the suggestion names is gone (the song changed since).
 */
export function applySuggestion(draft: Draft<Song>, suggestion: Pick<SuggestionView, "edits">) {
  const places = suggestion.edits.map((edit) => {
    for (const section of Object.values(draft.sections)) {
      for (const bar of [...section.bars, ...section.endings.flatMap((e) => e.bars)]) {
        const index = bar.chords.findIndex((c) => c.id === edit.chord_id);
        if (index >= 0) return { bar, index, edit };
      }
    }
    return undefined;
  });
  if (places.some((p) => p === undefined || p.bar.chords[p.index]?.symbol !== p.edit.before)) {
    return false;
  }
  const taken = chordIds(draft);
  // Last chord first, so splicing doesn't move the chords still to replace in a bar.
  const ordered = places.filter((p) => p !== undefined).sort((a, b) => b.index - a.index);
  for (const place of ordered) {
    const { bar, index, edit } = place;
    const original = bar.chords[index];
    if (!original) continue;
    const same = edit.chords.findIndex((c) => c.symbol === original.symbol);
    const keep = same >= 0 ? same : 0;
    const replacement = edit.chords.map((c, i) =>
      i === keep
        ? { ...original, symbol: c.symbol, beats: c.beats }
        : { id: newChordId(taken), symbol: c.symbol, beats: c.beats },
    );
    bar.chords.splice(index, 1, ...replacement);
  }
  return true;
}

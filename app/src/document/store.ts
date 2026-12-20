// The open song and its edit history. Pure state: no IPC here (see actions.ts), so it is
// easy to test.
//
// Every edit is an Immer producer. We keep the forward and inverse patches of each edit,
// so undo/redo replays small diffs instead of storing whole copies of the song.
import { applyPatches, enablePatches, produceWithPatches, type Draft, type Patch } from "immer";
import { create } from "zustand";
import type { Song } from "../model";

enablePatches();

/** One undoable edit. */
export interface HistoryEntry {
  /** Unique per edit; identifies the document state right after it. */
  id: number;
  label: string;
  /** Edits with the same key in a row merge into one step (typing in one field). */
  coalesce?: string;
  patches: Patch[];
  inverse: Patch[];
}

export interface OpenDocument {
  /** The `.jchart` file this song was loaded from and saves to. */
  path: string;
  song: Song;
}

export interface DocumentState {
  doc: OpenDocument | null;
  past: HistoryEntry[];
  future: HistoryEntry[];
  /** The history position (entry id, or 0 for "as opened") that matches the file. */
  savedAt: number;

  /** Shows `song` from `path` as a clean document with empty history. */
  open: (path: string, song: Song) => void;
  close: () => void;
  /**
   * Applies `recipe` to the song as one undoable step. No-op edits are not recorded.
   * With `coalesce`, an edit right after another with the same key joins its step
   * (unless that step is the saved state), so typing a word undoes as one.
   */
  edit: (label: string, recipe: (draft: Draft<Song>) => void, coalesce?: string) => void;
  undo: () => void;
  redo: () => void;
  /** Records that the file now matches history position `at` (see `position`). */
  markSaved: (at: number) => void;
}

let nextId = 1;

/** The current history position: the id of the last applied edit, or 0. */
export function position(state: Pick<DocumentState, "past">): number {
  return state.past.at(-1)?.id ?? 0;
}

export function isDirty(state: Pick<DocumentState, "doc" | "past" | "savedAt">): boolean {
  return state.doc !== null && position(state) !== state.savedAt;
}

export const useDocument = create<DocumentState>()((set, get) => ({
  doc: null,
  past: [],
  future: [],
  savedAt: 0,

  open: (path, song) => {
    set({ doc: { path, song }, past: [], future: [], savedAt: 0 });
  },

  close: () => {
    set({ doc: null, past: [], future: [], savedAt: 0 });
  },

  edit: (label, recipe, coalesce) => {
    const { doc, past, savedAt } = get();
    if (!doc) return;
    const [song, patches, inverse] = produceWithPatches(doc.song, recipe);
    if (patches.length === 0) return;
    const last = past.at(-1);
    const merge = coalesce !== undefined && last?.coalesce === coalesce && last.id !== savedAt;
    const entry: HistoryEntry = merge
      ? {
          id: nextId++,
          label,
          coalesce,
          patches: [...last.patches, ...patches],
          inverse: [...inverse, ...last.inverse],
        }
      : { id: nextId++, label, coalesce, patches, inverse };
    set({
      doc: { ...doc, song },
      past: merge ? [...past.slice(0, -1), entry] : [...past, entry],
      future: [],
    });
  },

  undo: () => {
    const { doc, past, future } = get();
    const entry = past.at(-1);
    if (!doc || !entry) return;
    set({
      doc: { ...doc, song: applyPatches(doc.song, entry.inverse) },
      past: past.slice(0, -1),
      future: [entry, ...future],
    });
  },

  redo: () => {
    const { doc, past, future } = get();
    const entry = future[0];
    if (!doc || !entry) return;
    set({
      doc: { ...doc, song: applyPatches(doc.song, entry.patches) },
      past: [...past, entry],
      future: future.slice(1),
    });
  },

  markSaved: (at) => {
    set({ savedAt: at });
  },
}));

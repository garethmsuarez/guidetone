// Document operations that talk to Rust: open, save, new, delete. They update the store
// and return what happened so the UI can report it.
import { commands } from "../generated/bindings";
import { errorMessage, type CommandError, type Issue } from "../model";
import { flushPendingEdits } from "./pending";
import { askSaveChanges, confirmDelete } from "./prompts";
import { isDirty, position, useDocument } from "./store";

export type Outcome =
  | { status: "ok"; warnings: Issue[] }
  | { status: "cancelled" }
  | { status: "error"; message: string; issues: Issue[] };

const ok = (warnings: Issue[] = []): Outcome => ({ status: "ok", warnings });
const failed = (error: CommandError): Outcome => ({
  status: "error",
  message: errorMessage(error),
  issues: error.kind === "invalid" ? error.issues : [],
});
const crashed = (err: unknown): Outcome => ({ status: "error", message: String(err), issues: [] });

/** Saves the open song to its file. */
export async function saveCurrent(): Promise<Outcome> {
  await flushPendingEdits();
  const state = useDocument.getState();
  if (!state.doc) return { status: "cancelled" };
  const at = position(state);
  const { path, song } = state.doc;
  try {
    const result = await commands.saveSong(path, song);
    if (result.status === "error") return failed(result.error);
    // Only if the document is still the one we saved (edits may have landed meanwhile,
    // in which case it stays dirty).
    if (useDocument.getState().doc?.path === path) useDocument.getState().markSaved(at);
    return ok(result.data);
  } catch (err) {
    return crashed(err);
  }
}

/**
 * If the open song has unsaved changes, asks whether to save them. Resolves `true` when
 * it's fine to replace or close the document.
 */
export async function confirmLeave(): Promise<boolean> {
  await flushPendingEdits();
  const state = useDocument.getState();
  if (!state.doc || !isDirty(state)) return true;
  const choice = await askSaveChanges(state.doc.song.meta.title || "Untitled");
  if (choice === "cancel") return false;
  if (choice === "discard") return true;
  return (await saveCurrent()).status === "ok";
}

/** Opens the song at `path`, after offering to save the current one. */
export async function openSong(path: string): Promise<Outcome> {
  if (useDocument.getState().doc?.path === path) return ok();
  if (!(await confirmLeave())) return { status: "cancelled" };
  try {
    const result = await commands.loadSong(path);
    if (result.status === "error") return failed(result.error);
    useDocument.getState().open(path, result.data);
    return ok();
  } catch (err) {
    return crashed(err);
  }
}

/** Creates a song file named after `title` and opens it. */
export async function createSong(title: string): Promise<Outcome> {
  if (!(await confirmLeave())) return { status: "cancelled" };
  try {
    const result = await commands.newSong(title);
    if (result.status === "error") return failed(result.error);
    useDocument.getState().open(result.data.path, result.data.song);
    return ok();
  } catch (err) {
    return crashed(err);
  }
}

/** Moves the open song's file to the trash (after asking) and closes it. */
export async function deleteCurrent(): Promise<Outcome> {
  const doc = useDocument.getState().doc;
  if (!doc) return { status: "cancelled" };
  if (!(await confirmDelete(doc.song.meta.title || "Untitled"))) return { status: "cancelled" };
  try {
    const result = await commands.deleteSong(doc.path);
    if (result.status === "error") return failed(result.error);
    useDocument.getState().close();
    return ok();
  } catch (err) {
    return crashed(err);
  }
}

// Native dialogs, kept behind small functions so tests can replace them.
import { message } from "@tauri-apps/plugin-dialog";

export type SaveChoice = "save" | "discard" | "cancel";

const SAVE = "Save";
const DISCARD = "Don’t Save";

/** Asks whether to save unsaved changes to `title` before going on. */
export async function askSaveChanges(title: string): Promise<SaveChoice> {
  const answer = await message(`Do you want to save the changes you made to “${title}”?`, {
    title: "Unsaved changes",
    kind: "warning",
    buttons: { yes: SAVE, no: DISCARD, cancel: "Cancel" },
  });
  if (answer === SAVE || answer === "Yes") return "save";
  if (answer === DISCARD || answer === "No") return "discard";
  return "cancel";
}

/** Asks before moving `title` to the trash. */
export async function confirmDelete(title: string): Promise<boolean> {
  const answer = await message(`Move “${title}” to the Trash?`, {
    title: "Delete song",
    kind: "warning",
    buttons: { ok: "Move to Trash", cancel: "Cancel" },
  });
  return answer === "Move to Trash" || answer === "Ok";
}

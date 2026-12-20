import { useEffect } from "react";
import { saveCurrent } from "./document/actions";
import { useDocument } from "./document/store";

/** True inside text fields, where the browser's own undo should win. */
function isEditable(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return (
    target.isContentEditable ||
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    target instanceof HTMLSelectElement
  );
}

/**
 * Cmd/Ctrl+Z undo, Shift+Cmd/Ctrl+Z (or Ctrl+Y) redo, Cmd/Ctrl+S save. Undo and redo
 * are left to the browser while typing in a field.
 */
export function useShortcuts(onSaved?: (outcome: Awaited<ReturnType<typeof saveCurrent>>) => void) {
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || e.altKey) return;
      const key = e.key.toLowerCase();
      if (key === "s") {
        e.preventDefault();
        void saveCurrent().then((outcome) => onSaved?.(outcome));
        return;
      }
      if (isEditable(e.target)) return;
      if (key === "z" && !e.shiftKey) {
        e.preventDefault();
        useDocument.getState().undo();
      } else if ((key === "z" && e.shiftKey) || (key === "y" && e.ctrlKey)) {
        e.preventDefault();
        useDocument.getState().redo();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [onSaved]);
}

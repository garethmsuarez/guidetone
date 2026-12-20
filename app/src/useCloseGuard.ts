import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect } from "react";
import { confirmLeave } from "./document/actions";

/** Offers to save unsaved changes when the window is closed. */
export function useCloseGuard() {
  useEffect(() => {
    let disposed = false;
    let stop: (() => void) | undefined;
    getCurrentWindow()
      .onCloseRequested(async (event) => {
        if (!(await confirmLeave())) event.preventDefault();
      })
      .then((unlisten) => {
        if (disposed) unlisten();
        else stop = unlisten;
      })
      .catch((err: unknown) => {
        console.error("close guard unavailable:", err);
      });
    return () => {
      disposed = true;
      stop?.();
    };
  }, []);
}

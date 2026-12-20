import { useEffect, useState } from "react";
import { events } from "../generated/bindings";

/** A number that goes up each time the library folder changes on disk. */
export function useLibraryRevision(): number {
  const [revision, setRevision] = useState(0);
  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void events.libraryChanged
      .listen(() => {
        setRevision((r) => r + 1);
      })
      .then((stop) => {
        if (disposed) stop();
        else unlisten = stop;
      });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);
  return revision;
}

// Edits still on their way into the document: text typed in an editor that applies after
// a pause or on Enter. Saving or leaving the song flushes them first, so the last
// keystrokes are never lost.

type Flush = () => Promise<void>;

const flushers = new Set<Flush>();

/** Registers a flush for an open editor; call the result when it closes. */
export function registerFlush(flush: Flush): () => void {
  flushers.add(flush);
  return () => {
    flushers.delete(flush);
  };
}

/** Applies every pending edit. A flush that fails leaves its edit unapplied. */
export async function flushPendingEdits(): Promise<void> {
  await Promise.allSettled([...flushers].map((flush) => flush()));
}

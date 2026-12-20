import { useEffect, useMemo, useState } from "react";
import { commands } from "../generated/bindings";
import type { ParsedChord } from "./layout";

// Parse results never change for a given symbol, so they are cached for the session.
const cache = new Map<string, ParsedChord>();

/** Test hook: forget cached parses. */
export function clearParseCache() {
  cache.clear();
}

/**
 * Parsed chords for `symbols`, asking Rust only about symbols not seen before. Missing
 * entries mean "not parsed yet"; the chart shows them as written meanwhile. The
 * returned map is a new object whenever results arrive, so it works as a memo key.
 */
export function useParsedChords(symbols: readonly string[]): ReadonlyMap<string, ParsedChord> {
  const [version, setVersion] = useState(0);
  const missing = [...new Set(symbols)].filter((s) => !cache.has(s));
  const key = missing.join("\u0000");

  useEffect(() => {
    if (missing.length === 0) return;
    let stale = false;
    commands
      .parseChords(missing)
      .then((results) => {
        missing.forEach((symbol, i) => {
          const result = results[i];
          if (result) cache.set(symbol, result);
        });
        if (!stale) setVersion((v) => v + 1);
      })
      .catch((err: unknown) => {
        console.error("parse_chords failed:", err);
      });
    return () => {
      stale = true;
    };
    // `key` identifies `missing`.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);

  // A fresh map when results arrive (`version`) or the symbols change (`key`).
  // eslint-disable-next-line react-hooks/exhaustive-deps
  return useMemo(() => new Map(cache), [version, key]);
}

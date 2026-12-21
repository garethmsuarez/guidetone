// The song's harmonic analysis (keys, numerals, functions), asked of Rust a moment after
// the last edit, and only while it is shown.
import { useEffect, useMemo, useState } from "react";
import type { BarRef } from "../barRef";
import { commands } from "../generated/bindings";
import type { FunctionName, Song, SongAnalysis } from "../model";

/** Waits this long after an edit before asking again (typing edits often). */
const DEBOUNCE_MS = 200;

/** What the chart shows under a chord. */
export interface Numeral {
  /** `V7/ii`. */
  label: string;
  function: FunctionName;
  /** The key the chord points into: `D minor`. */
  key: string;
}

/** Plain words for a function: `secondary dominant`. */
export function functionWords(f: FunctionName): string {
  return f === "related_ii" ? "related ii" : f.replaceAll("_", " ");
}

/** A chord's place: `A/0/2:1` (section, ending, bar, chord index). */
export function chordPlace(bar: BarRef, chord: number): string {
  return `${bar.section}/${String(bar.ending ?? "")}/${String(bar.index)}:${String(chord)}`;
}

/**
 * The analysis of `song` while `enabled`, as numerals by chord place, and each
 * section's key. Keeps showing the last answer while a new one is on its way.
 */
export function useAnalysis(song: Song, enabled: boolean) {
  const [analysis, setAnalysis] = useState<SongAnalysis | null>(null);

  useEffect(() => {
    if (!enabled) return;
    let stale = false;
    const timer = setTimeout(() => {
      commands
        .analyzeSong(song)
        .then((result) => {
          if (!stale) setAnalysis(result);
        })
        .catch(() => {
          // The overlay is an aid: on failure the chart just shows no numerals.
          if (!stale) setAnalysis(null);
        });
    }, DEBOUNCE_MS);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [song, enabled]);

  return useMemo(() => {
    const numerals = new Map<string, Numeral>();
    const keys = new Map<string, string>();
    if (!enabled || !analysis) return { numerals, keys };
    const labels = new Map(analysis.chords.map((c) => [c.chord_id, c.analysis]));
    for (const [section, s] of Object.entries(song.sections)) {
      const lists: [number | null, typeof s.bars][] = [
        [null, s.bars],
        ...s.endings.map((e, i): [number, typeof s.bars] => [i, e.bars]),
      ];
      for (const [ending, bars] of lists) {
        bars.forEach((bar, index) => {
          bar.chords.forEach((chord, i) => {
            const a = labels.get(chord.id);
            if (a?.kind === "chord") {
              numerals.set(chordPlace({ section, ending, index }, i), {
                label: a.label,
                function: a.function,
                key: a.key,
              });
            }
          });
        });
      }
    }
    for (const s of analysis.sections) keys.set(s.section, s.key);
    return { numerals, keys };
  }, [song, analysis, enabled]);
}

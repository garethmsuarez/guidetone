// Previews of a suggestion: the bars it changes, before and after, as chart text.
import { produce } from "immer";
import { sameBar, type BarRef } from "../barRef";
import { applySuggestion, barAt, chordBars } from "../document/edits";
import type { Bar, Song, SuggestionView } from "../model";

/** A bar as chart text: `Dm7 G7`, or `Cmaj7(3) C#dim7(1)` when the beats differ. */
export function barText(bar: Bar | undefined): string {
  const chords = bar?.chords ?? [];
  if (chords.length === 0) return "–";
  const even = chords.every((c) => c.beats === chords[0]?.beats);
  return chords.map((c) => (even ? c.symbol : `${c.symbol}(${String(c.beats)})`)).join(" ");
}

/** The bars a suggestion changes, before and after, in chart order. */
export function previewBars(
  song: Song,
  suggestion: SuggestionView,
): { bar: BarRef; before: string; after: string }[] {
  const after = produce(song, (d) => {
    applySuggestion(d, suggestion);
  });
  const where = chordBars(song);
  const refs: BarRef[] = [];
  for (const edit of suggestion.edits) {
    const ref = where.get(edit.chord_id);
    if (ref && !refs.some((r) => sameBar(r, ref))) refs.push(ref);
  }
  return refs.map((ref) => ({
    bar: ref,
    before: barText(barAt(song, ref)),
    after: barText(barAt(after, ref)),
  }));
}

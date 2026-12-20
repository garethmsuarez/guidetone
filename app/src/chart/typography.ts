// Jazz chord typography: the root at full size, the quality beside it, the extension and
// its modifiers raised (C m⁷♭⁵, B♭Δ⁷, Fø⁷, G⁷ᵃˡᵗ). Pure functions over the parts Rust
// parsed; no measuring of real text, so layout stays deterministic and testable.
import type { ChordParts_Serialize } from "../generated/bindings";

export type ChordParts = ChordParts_Serialize;

/** How to write a major seventh: `CΔ7` or `Cmaj7`. */
export type MajorSeventhStyle = "triangle" | "maj";

export interface ChordStyle {
  majorSeventh: MajorSeventhStyle;
}

/** A piece of chord text, either on the baseline or raised and smaller. */
export interface Run {
  text: string;
  raised: boolean;
}

/** `Bb` → `B♭`, `F#` → `F♯`, `b9` → `♭9`. */
export function accidentals(text: string): string {
  return text.replace(/b/g, "♭").replace(/#/g, "♯");
}

/** Note names: only the accidentals after the letter change (`Bb` → `B♭`). */
function noteName(name: string): string {
  return name.charAt(0) + accidentals(name.slice(1));
}

/** The chord as runs: baseline root and quality, raised extension and modifiers. */
export function chordRuns(parts: ChordParts, style: ChordStyle): Run[] {
  const base: string[] = [noteName(parts.root)];
  const raised: string[] = [];

  switch (parts.quality) {
    case "m":
      base.push("m");
      break;
    case "+":
      base.push("+");
      break;
    case "dim":
      raised.push("°");
      break;
    case "ø":
      raised.push("ø");
      break;
    case "5":
      raised.push("5");
      break;
    default:
      break;
  }

  if (parts.major_seventh !== "") {
    raised.push(style.majorSeventh === "triangle" ? "Δ" : "maj");
  }
  // Half-diminished and diminished sevenths read as ø7 / °7.
  raised.push(parts.extension);
  if (parts.sus !== null) raised.push(parts.sus);
  if (parts.alt) raised.push("alt");
  raised.push(...parts.alterations.map(accidentals));
  raised.push(...parts.added.map((a) => `add${accidentals(a)}`));
  raised.push(...parts.omitted.map((o) => `no${o}`));

  const runs: Run[] = [{ text: base.join(""), raised: false }];
  const up = raised.join("");
  if (up !== "") runs.push({ text: up, raised: true });
  if (parts.bass !== null) runs.push({ text: `/${noteName(parts.bass)}`, raised: false });
  return runs;
}

/** Raised text size, as a fraction of the base size. */
export const RAISED_SCALE = 0.62;
/** How far raised text sits above the baseline, as a fraction of the base size. */
export const RAISED_SHIFT = 0.42;

/** Approximate advance of one character, as a fraction of its font size. */
const CHAR_WIDTH = 0.6;

/** Estimated width of `runs` at base font size `size`. */
export function runsWidth(runs: readonly Run[], size: number): number {
  return runs.reduce(
    (w, run) => w + run.text.length * CHAR_WIDTH * size * (run.raised ? RAISED_SCALE : 1),
    0,
  );
}

// The chart as positioned shapes: a pure function of the song, its parsed chords and
// a few options. No DOM, no measuring, so it is easy to test and could move to Rust.
//
// Each section is drawn once, in the order the form first plays it (sections not in the
// form follow). A section the form plays more than once gets repeat signs; its endings
// are drawn as 1st/2nd-time brackets, each later ending starting under the first one.
// Where the form goes on to a section other than the next one drawn, the section ends
// with "→ A"; the final barline goes only where the form ends.
import type { ParsedChord_Serialize } from "../generated/bindings";
import type { Bar, Section, Song } from "../model";
import { chordRuns, runsWidth, type ChordStyle, type Run } from "./typography";

export type ParsedChord = ParsedChord_Serialize;

export interface LayoutOptions extends ChordStyle {
  /** Drawing width in px; the SVG scales to fit its container. */
  width: number;
  barsPerLine: number;
}

export const DEFAULT_OPTIONS: LayoutOptions = {
  width: 840,
  barsPerLine: 4,
  majorSeventh: "triangle",
};

/** Where a bar lives in the song. */
export interface BarRef {
  section: string;
  /** Index into `endings`, or `null` for the section's own bars. */
  ending: number | null;
  index: number;
}

export type BarlineStyle =
  "single" | "section" | "final" | "repeat-start" | "repeat-end" | "repeat-both";

export type LayoutItem =
  | {
      kind: "text";
      x: number;
      y: number;
      text: string;
      size: number;
      role: "title" | "subtitle" | "info" | "jump";
      anchor: "start" | "middle" | "end";
    }
  | {
      kind: "section-label";
      x: number;
      y: number;
      /** The section key, boxed (`A`, `B`). */
      section: string;
      /** The section's label, when it says more than the key (`Bridge`). */
      label: string | null;
    }
  | { kind: "barline"; x: number; y: number; height: number; style: BarlineStyle }
  | {
      kind: "chord";
      x: number;
      y: number;
      size: number;
      runs: Run[];
      symbol: string;
      /** Set when Rust couldn't parse the symbol; drawn as written, marked. */
      error: string | null;
      bar: BarRef;
      chord: number;
    }
  | { kind: "repeat-bar"; x: number; y: number; bar: BarRef }
  | {
      kind: "volta";
      x1: number;
      x2: number;
      y: number;
      label: string | null;
      /** No hook down at the right end: the ending goes on, or is the last one. */
      open: boolean;
      /** Continues the same ending from the line above: no hook at the left. */
      continued: boolean;
    }
  | { kind: "bar"; x: number; y: number; width: number; height: number; bar: BarRef };

export interface ChartLayout {
  width: number;
  height: number;
  items: LayoutItem[];
}

const MARGIN = 24;
const GUTTER = 36; // section labels
const HEADER = 116;
const ROW = 72; // one line of bars
const STAFF = 48; // barline height
const CHORD_SIZE = 22;
const CHORD_BASELINE = 31; // below the top of the staff
const BAR_PAD = 8;
const REPEAT_INSET = 14; // clears the dots of a start-repeat barline

/** Sections in drawing order: as the form first plays them, then the rest by key. */
export function sectionOrder(song: Song): string[] {
  const order: string[] = [];
  for (const key of song.form) {
    if (key in song.sections && !order.includes(key)) order.push(key);
  }
  for (const key of Object.keys(song.sections).sort()) {
    if (!order.includes(key)) order.push(key);
  }
  return order;
}

function beatsPerBar(timeSignature: string): number {
  const n = Number.parseInt(timeSignature.split("/")[0] ?? "", 10);
  return Number.isFinite(n) && n > 0 ? n : 4;
}

/** What a bar plays, as text: symbols with their beats. */
function barKey(bar: Bar): string {
  return bar.chords.map((c) => `${c.symbol}(${String(c.beats)})`).join(" ");
}

/** True if `a` plays exactly what `b` does (and isn't empty): drawn as `%`. */
function sameChords(a: Bar, b: Bar): boolean {
  return a.chords.length > 0 && barKey(a) === barKey(b);
}

const STRENGTH: Record<BarlineStyle, number> = {
  single: 0,
  section: 1,
  final: 2,
  "repeat-start": 3,
  "repeat-end": 3,
  "repeat-both": 4,
};

/** Two barline styles meeting at one x. */
function mergeBarlines(a: BarlineStyle, b: BarlineStyle): BarlineStyle {
  const pair = new Set([a, b]);
  if (pair.has("repeat-start") && pair.has("repeat-end")) return "repeat-both";
  return STRENGTH[a] >= STRENGTH[b] ? a : b;
}

export function layoutChart(
  song: Song,
  parsed: ReadonlyMap<string, ParsedChord>,
  options: LayoutOptions = DEFAULT_OPTIONS,
): ChartLayout {
  const { width, barsPerLine } = options;
  const items: LayoutItem[] = [];
  const barWidth = (width - 2 * MARGIN - GUTTER) / barsPerLine;
  const left = MARGIN + GUTTER;
  const beats = beatsPerBar(song.meta.time_signature);

  // Header.
  const { meta } = song;
  items.push({
    kind: "text",
    x: width / 2,
    y: 40,
    text: meta.title || "Untitled",
    size: 26,
    role: "title",
    anchor: "middle",
  });
  if (meta.composer) {
    items.push({
      kind: "text",
      x: width - MARGIN,
      y: 66,
      text: meta.composer,
      size: 14,
      role: "subtitle",
      anchor: "end",
    });
  }
  const info = [
    meta.style,
    meta.tempo !== undefined ? `♩ = ${String(meta.tempo)}` : "",
    meta.key,
    meta.time_signature !== "4/4" ? meta.time_signature : "",
  ].filter((s) => s !== "");
  if (info.length > 0) {
    items.push({
      kind: "text",
      x: MARGIN,
      y: 66,
      text: info.join(" · "),
      size: 14,
      role: "info",
      anchor: "start",
    });
  }
  if (song.form.length > 0) {
    items.push({
      kind: "text",
      x: MARGIN,
      y: 86,
      text: `Form: ${song.form.join(" ")}`,
      size: 13,
      role: "info",
      anchor: "start",
    });
  }

  // Barlines are collected per (line, slot boundary) so neighbours share one line.
  const barlines = new Map<string, { line: number; slot: number; style: BarlineStyle }>();
  const addBarline = (line: number, slot: number, style: BarlineStyle) => {
    const key = `${String(line)}:${String(slot)}`;
    const old = barlines.get(key);
    barlines.set(key, { line, slot, style: old ? mergeBarlines(old.style, style) : style });
  };
  const lineY = (line: number) => HEADER + line * ROW;
  const slotX = (slot: number) => left + slot * barWidth;

  let line = -1;
  let slot = 0;
  const newLine = () => {
    line += 1;
    slot = 0;
  };

  /** Places `bars` from the current position; returns their (line, slot) spans per line. */
  const placeBars = (
    section: string,
    bars: readonly Bar[],
    ending: number | null,
    previous: Bar | null,
    firstInset = 0,
    lastInset = 0,
  ) => {
    const spans: { line: number; from: number; to: number }[] = [];
    bars.forEach((bar, index) => {
      if (slot === barsPerLine) newLine();
      const x = slotX(slot);
      const y = lineY(line);
      const ref: BarRef = { section, ending, index };
      items.push({ kind: "bar", x, y, width: barWidth, height: STAFF, bar: ref });

      const span = spans.at(-1);
      if (span?.line === line) span.to = slot + 1;
      else spans.push({ line, from: slot, to: slot + 1 });

      addBarline(line, slot, "single");
      addBarline(line, slot + 1, "single");

      const before = index > 0 ? bars[index - 1] : ending === null ? previous : null;
      if (before && sameChords(bar, before)) {
        items.push({ kind: "repeat-bar", x: x + barWidth / 2, y: y + CHORD_BASELINE, bar: ref });
      } else {
        const total = Math.max(
          beats,
          bar.chords.reduce((sum, c) => sum + c.beats, 0),
        );
        let beat = 0;
        bar.chords.forEach((chord, i) => {
          const result = parsed.get(chord.symbol);
          const runs =
            result?.status === "ok"
              ? chordRuns(result.parts, options)
              : [{ text: chord.symbol, raised: false }];
          const inset = index === 0 ? firstInset : 0;
          const insetEnd = index === bars.length - 1 ? lastInset : 0;
          const inner = barWidth - 2 * BAR_PAD - inset - insetEnd;
          const cx = x + BAR_PAD + inset + (beat / total) * inner;
          // Squeeze the size down if the chord would overrun its share of the bar.
          const room = (chord.beats / total) * inner - 4;
          const natural = runsWidth(runs, CHORD_SIZE);
          const size =
            natural > room && room > 0 ? Math.max(12, (CHORD_SIZE * room) / natural) : CHORD_SIZE;
          items.push({
            kind: "chord",
            x: cx,
            y: y + CHORD_BASELINE,
            size,
            runs,
            symbol: chord.symbol,
            error: result?.status === "error" ? result.message : null,
            bar: ref,
            chord: i,
          });
          beat += chord.beats;
        });
      }
      slot += 1;
    });
    return spans;
  };

  const order = sectionOrder(song);
  const formEnd = song.form.at(-1);
  order.forEach((key, sectionIndex) => {
    const section: Section | undefined = song.sections[key];
    if (!section) return;
    const repeated = song.form.filter((k) => k === key).length > 1;
    const nextDrawn = order[sectionIndex + 1];
    const isLast = sectionIndex === order.length - 1;
    // Where the form goes after this section, other than repeating it or going on to
    // the next section drawn.
    const jumps = [
      ...new Set(
        song.form.flatMap((k, i) => {
          const next = song.form[i + 1];
          return k === key && next !== undefined && next !== key && next !== nextDrawn
            ? [next]
            : [];
        }),
      ),
    ];
    /** The barline and annotation that close the section at the current position. */
    const close = () => {
      if (isLast && formEnd === key) addBarline(line, slot, "final");
      else if (!isLast || jumps.length > 0) addBarline(line, slot, "section");
      if (jumps.length > 0) {
        items.push({
          kind: "text",
          x: slotX(slot) - 4,
          y: lineY(line) - 6,
          text: `→ ${jumps.join(" / ")}`,
          size: 13,
          role: "jump",
          anchor: "end",
        });
      }
    };

    newLine();
    items.push({
      kind: "section-label",
      x: MARGIN,
      y: lineY(line) + CHORD_BASELINE,
      section: key,
      label: section.label && section.label !== key ? section.label : null,
    });
    const startLine = line;
    addBarline(startLine, 0, repeated ? "repeat-start" : sectionIndex > 0 ? "section" : "single");

    const endsInRepeat = repeated && section.endings.length === 0;
    placeBars(
      key,
      section.bars,
      null,
      null,
      repeated ? REPEAT_INSET : 0,
      endsInRepeat ? REPEAT_INSET : 0,
    );
    const afterMain = { line, slot };
    if (section.endings.length === 0) {
      if (repeated) addBarline(line, slot, "repeat-end");
      close();
      return;
    }

    // Endings: the first continues after the bars; later ones start on a new line
    // under it. A full line wraps the first ending onto the next line.
    const endingSlot = afterMain.slot === barsPerLine ? 0 : afterMain.slot;
    const lastBar = section.bars.at(-1) ?? null;
    section.endings.forEach((ending, e) => {
      if (e === 0) {
        if (slot === barsPerLine) newLine();
      } else {
        newLine();
        slot = endingSlot;
      }
      const startSlot = slot;
      const startLineOfEnding = line;
      const lastEnding = e === section.endings.length - 1;
      const spans = placeBars(key, ending.bars, e, lastBar, 0, lastEnding ? 0 : REPEAT_INSET);
      if (ending.bars.length === 0)
        spans.push({ line: startLineOfEnding, from: startSlot, to: startSlot + 1 });
      spans.forEach((span, i) => {
        items.push({
          kind: "volta",
          x1: slotX(span.from) + 2,
          x2: slotX(span.to) - 6,
          y: lineY(span.line) - 8,
          label: i === 0 ? `${String(e + 1)}.` : null,
          open: i < spans.length - 1 || e === section.endings.length - 1,
          continued: i > 0,
        });
      });
      if (!lastEnding) addBarline(line, slot, "repeat-end");
      else close();
    });
  });

  for (const { line: l, slot: s, style } of barlines.values()) {
    items.push({ kind: "barline", x: slotX(s), y: lineY(l), height: STAFF, style });
  }

  const lines = line + 1;
  return { width, height: HEADER + lines * ROW + MARGIN, items };
}

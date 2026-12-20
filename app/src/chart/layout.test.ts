import { describe, expect, it } from "vitest";
import type { Song } from "../model";
import {
  DEFAULT_OPTIONS,
  layoutChart,
  sectionOrder,
  type LayoutItem,
  type ParsedChord,
} from "./layout";

const fixtures = import.meta.glob<string>("../../../fixtures/*.jchart", {
  query: "?raw",
  import: "default",
  eager: true,
});

function fixture(name: string): Song {
  const text = fixtures[`../../../fixtures/${name}.jchart`];
  if (!text) throw new Error(`no fixture ${name}`);
  return JSON.parse(text) as Song;
}

const NONE = new Map<string, ParsedChord>();

/** The value, or a test failure if it is missing. */
function must<T>(value: T | undefined | null): T {
  if (value === undefined || value === null) throw new Error("expected a value");
  return value;
}

type Of<K extends LayoutItem["kind"]> = Extract<LayoutItem, { kind: K }>;
function items<K extends LayoutItem["kind"]>(song: Song, kind: K, parsed = NONE): Of<K>[] {
  return layoutChart(song, parsed).items.filter((i): i is Of<K> => i.kind === kind);
}

describe("layoutChart", () => {
  it("draws sections in first-played order, then the rest", () => {
    const song = fixture("two-roads");
    expect(sectionOrder(song)).toEqual(["I", "A", "B"]);
    expect(sectionOrder({ ...song, form: ["B"] })).toEqual(["B", "A", "I"]);
    expect(items(song, "section-label").map((l) => [l.section, l.label])).toEqual([
      ["I", "Intro"],
      ["A", null],
      ["B", "Bridge"],
    ]);
  });

  it("lays out rhythm changes: repeats, aligned endings, % bars, final barline", () => {
    const song = fixture("quick-changes");
    const layout = layoutChart(song, NONE);
    const bars = layout.items.filter((i): i is Of<"bar"> => i.kind === "bar");
    const rowOf = (y: number) => Math.round((y - must(bars[0]).y) / 72);
    const slotOf = (x: number) => Math.round((x - must(bars[0]).x) / must(bars[0]).width);
    const where = (section: string, ending: number | null, index: number) => {
      const bar = bars.find(
        (b) => b.bar.section === section && b.bar.ending === ending && b.bar.index === index,
      );
      return bar && [rowOf(bar.y), slotOf(bar.x)];
    };

    // A: 6 bars, ending 1 continues the second line, ending 2 starts under it.
    expect(where("A", null, 5)).toEqual([1, 1]);
    expect(where("A", 0, 0)).toEqual([1, 2]);
    expect(where("A", 1, 0)).toEqual([2, 2]);
    // B starts on its own line.
    expect(where("B", null, 0)).toEqual([3, 0]);

    const voltas = items(song, "volta");
    expect(voltas.map((v) => v.label)).toEqual(["1.", "2."]);
    expect(voltas.map((v) => v.open)).toEqual([false, true]);
    expect(voltas.map((v) => v.continued)).toEqual([false, false]);

    // The first chord clears the start-repeat dots.
    const first = items(song, "chord").find((c) => c.bar.index === 0 && c.bar.ending === null);
    const second = items(song, "chord").find((c) => c.bar.index === 1 && c.bar.ending === null);
    expect(must(first).x - must(bars[0]).x).toBeGreaterThan(must(second).x - must(bars[1]).x);
    expect(must(voltas[0]).x1).toBeCloseTo(must(voltas[1]).x1);

    const styles = items(song, "barline").map((b) => b.style);
    expect(styles.filter((s) => s === "repeat-start")).toHaveLength(1);
    expect(styles.filter((s) => s === "repeat-end")).toHaveLength(1);
    expect(styles.filter((s) => s === "section")).toHaveLength(3); // end of A, start and end of B
    expect(styles.filter((s) => s === "final")).toHaveLength(0);

    // Bridge: D7 | % | G7 | % | …
    const repeats = items(song, "repeat-bar").map((r) => `${r.bar.section}${String(r.bar.index)}`);
    expect(repeats).toEqual(["B1", "B3", "B5", "B7"]);
    expect(layout.height).toBeGreaterThan(116 + 5 * 72);
    // The form ends on A, drawn first: the bridge closes with a jump back, not "final".
    expect(
      items(song, "text")
        .filter((t) => t.role === "jump")
        .map((t) => t.text),
    ).toEqual(["→ A"]);
  });

  it("puts the final barline where the form ends", () => {
    const song = fixture("two-roads"); // I A A B
    expect(items(song, "barline").filter((b) => b.style === "final")).toHaveLength(1);
    expect(items(song, "text").filter((t) => t.role === "jump")).toEqual([]);
  });

  it("spells out an ending's first bar even if it repeats the bar before", () => {
    const song = fixture("two-roads");
    // A ends with Dm7 and ending 1 starts with Dm7.
    const ending = items(song, "chord").find((c) => c.bar.section === "A" && c.bar.ending === 0);
    expect(ending?.symbol).toBe("Dm7");
    expect(items(song, "repeat-bar").some((r) => r.bar.ending === 0 && r.bar.index === 0)).toBe(
      false,
    );
    // Ending 2 (6 bars) wraps: its second bracket segment continues the first.
    const second = items(song, "volta").filter((v) => v.label !== "1.");
    expect(second.map((v) => [v.label, v.continued])).toEqual([
      ["2.", false],
      [null, true],
    ]);
  });

  it("places chords by beat, in 4/4 and 3/4", () => {
    const blues = fixture("tuesday-blues");
    const bar3 = items(blues, "chord").filter((c) => c.bar.index === 3);
    expect(bar3.map((c) => c.symbol)).toEqual(["Cm7", "F7"]);
    const barX = must(items(blues, "bar").find((b) => b.bar.index === 3)).x;
    const inner = must(items(blues, "bar")[0]).width - 16;
    expect(must(bar3[1]).x - (barX + 8)).toBeCloseTo(inner / 2);

    const waltz = fixture("lantern-waltz");
    const split = items(waltz, "chord").filter((c) => c.bar.section === "B" && c.bar.index === 4);
    expect(split.map((c) => c.symbol)).toEqual(["Em7b5", "A7b9"]);
    expect(must(split[1]).x - must(split[0]).x).toBeCloseTo((inner * 2) / 3);
  });

  it("uses parsed parts when present and marks symbols that failed to parse", () => {
    const song = fixture("tuesday-blues");
    const parsed = new Map<string, ParsedChord>([
      [
        "F7",
        {
          status: "ok",
          canonical: "F7",
          parts: {
            root: "F",
            quality: "",
            major_seventh: "",
            extension: "7",
            sus: null,
            alt: false,
            alterations: [],
            added: [],
            omitted: [],
            bass: null,
            notes: [],
          },
        },
      ],
      ["Bb7", { status: "error", message: "nope", position: 0 }],
    ]);
    const chords = items(song, "chord", parsed);
    const f7 = must(chords.find((c) => c.symbol === "F7"));
    expect(f7.runs).toEqual([
      { text: "F", raised: false },
      { text: "7", raised: true },
    ]);
    const bb7 = must(chords.find((c) => c.symbol === "Bb7"));
    expect(bb7.error).toBe("nope");
    expect(bb7.runs).toEqual([{ text: "Bb7", raised: false }]);
  });

  it("shows the header and handles an empty song", () => {
    const song = fixture("harbor-lights");
    const texts = items(song, "text").map((t) => t.text);
    expect(texts[0]).toBe("Harbor Lights at Dawn");
    expect(texts).toContain("Ballad · ♩ = 64 · Eb major");
    expect(texts).toContain("Form: A A B A");

    const empty: Song = { ...song, form: [], sections: {} };
    const layout = layoutChart(empty, NONE, DEFAULT_OPTIONS);
    expect(layout.items.filter((i) => i.kind === "bar")).toEqual([]);
    expect(layout.height).toBeGreaterThan(0);
  });
});

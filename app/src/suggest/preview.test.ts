import { describe, expect, it } from "vitest";
import type { Song, SuggestionView } from "../model";
import { barText, previewBars } from "./preview";

const song: Song = {
  schema_version: 1,
  id: "s",
  meta: { title: "T", composer: "", key: "C", style: "", time_signature: "4/4", tags: [] },
  form: ["A"],
  sections: {
    A: {
      label: "A",
      bars: [
        { chords: [{ id: "d0000000", symbol: "Dm7", beats: 4 }] },
        { chords: [{ id: "g0000000", symbol: "G7", beats: 4 }] },
        { chords: [{ id: "c0000000", symbol: "Cmaj7", beats: 4 }] },
      ],
      endings: [],
    },
  },
  voicing_overrides: {},
};

const backdoor: SuggestionView = {
  rule: "backdoor",
  rule_name: "Backdoor ii–V",
  description: "",
  advanced: false,
  title: "Fm7 Bb7 for Dm7 G7",
  edits: [
    { chord_id: "d0000000", before: "Dm7", chords: [{ symbol: "Fm7", beats: 4 }] },
    { chord_id: "g0000000", before: "G7", chords: [{ symbol: "Bb7", beats: 4 }] },
  ],
};

describe("barText", () => {
  it("writes beats only when they differ", () => {
    expect(barText({ chords: [{ id: "a", symbol: "Dm7", beats: 4 }] })).toBe("Dm7");
    expect(
      barText({
        chords: [
          { id: "a", symbol: "Dm7", beats: 2 },
          { id: "b", symbol: "G7", beats: 2 },
        ],
      }),
    ).toBe("Dm7 G7");
    expect(
      barText({
        chords: [
          { id: "a", symbol: "Cmaj7", beats: 3 },
          { id: "b", symbol: "C#dim7", beats: 1 },
        ],
      }),
    ).toBe("Cmaj7(3) C#dim7(1)");
    expect(barText({ chords: [] })).toBe("–");
  });
});

describe("previewBars", () => {
  it("lists each changed bar once, before and after", () => {
    expect(previewBars(song, backdoor)).toEqual([
      { bar: { section: "A", ending: null, index: 0 }, before: "Dm7", after: "Fm7" },
      { bar: { section: "A", ending: null, index: 1 }, before: "G7", after: "Bb7" },
    ]);
  });

  it("shows a split bar", () => {
    const ii: SuggestionView = {
      ...backdoor,
      edits: [
        {
          chord_id: "g0000000",
          before: "G7",
          chords: [
            { symbol: "Dm7", beats: 2 },
            { symbol: "G7", beats: 2 },
          ],
        },
      ],
    };
    expect(previewBars(song, ii)).toEqual([
      { bar: { section: "A", ending: null, index: 1 }, before: "G7", after: "Dm7 G7" },
    ]);
  });
});

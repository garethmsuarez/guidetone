import { describe, expect, it } from "vitest";
import { accidentals, chordRuns, runsWidth, type ChordParts } from "./typography";

function parts(p: Partial<ChordParts> & { root: string }): ChordParts {
  return {
    quality: "",
    major_seventh: "",
    extension: "",
    sus: null,
    alt: false,
    alterations: [],
    added: [],
    omitted: [],
    bass: null,
    notes: [],
    ...p,
  };
}

const text = (p: ChordParts, majorSeventh: "triangle" | "maj" = "triangle") =>
  chordRuns(p, { majorSeventh }).map((r) => (r.raised ? `^${r.text}` : r.text));

describe("chord typography", () => {
  it("raises extensions and modifiers and keeps root and m on the baseline", () => {
    expect(text(parts({ root: "C", quality: "m", extension: "7", alterations: ["b5"] }))).toEqual([
      "Cm",
      "^7♭5",
    ]);
    expect(text(parts({ root: "D", extension: "7", alterations: ["b9"], bass: "F#" }))).toEqual([
      "D",
      "^7♭9",
      "/F♯",
    ]);
    expect(text(parts({ root: "G", extension: "7", alt: true }))).toEqual(["G", "^7alt"]);
    expect(text(parts({ root: "C", extension: "6/9" }))).toEqual(["C", "^6/9"]);
    expect(text(parts({ root: "C" }))).toEqual(["C"]);
    expect(text(parts({ root: "C", quality: "+", extension: "7" }))).toEqual(["C+", "^7"]);
  });

  it("raises the half-diminished and diminished signs with the seventh", () => {
    expect(text(parts({ root: "F#", quality: "ø", extension: "7" }))).toEqual(["F♯", "^ø7"]);
    expect(text(parts({ root: "C", quality: "dim", extension: "7" }))).toEqual(["C", "^°7"]);
    expect(text(parts({ root: "C", quality: "dim" }))).toEqual(["C", "^°"]);
  });

  it("writes the major seventh as Δ or maj", () => {
    const bbmaj7 = parts({
      root: "Bb",
      major_seventh: "maj",
      extension: "7",
      alterations: ["#11"],
    });
    expect(text(bbmaj7)).toEqual(["B♭", "^Δ7♯11"]);
    expect(text(bbmaj7, "maj")).toEqual(["B♭", "^maj7♯11"]);
    expect(text(parts({ root: "Eb", quality: "m", major_seventh: "Maj", extension: "7" }))).toEqual(
      ["E♭m", "^Δ7"],
    );
  });

  it("spells sus, add and no", () => {
    expect(text(parts({ root: "G", extension: "13", sus: "sus4" }))).toEqual(["G", "^13sus4"]);
    expect(text(parts({ root: "C", added: ["9"], omitted: ["3"] }))).toEqual(["C", "^add9no3"]);
  });

  it("converts accidentals and estimates width", () => {
    expect(accidentals("b9#11")).toBe("♭9♯11");
    const wide = runsWidth(
      [
        { text: "Cm", raised: false },
        { text: "7♭5", raised: true },
      ],
      20,
    );
    const narrow = runsWidth([{ text: "C", raised: false }], 20);
    expect(wide).toBeGreaterThan(narrow);
  });
});

import { produce } from "immer";
import { describe, expect, it } from "vitest";
import type { Song } from "../model";
import {
  addEnding,
  applySuggestion,
  addSection,
  appendBar,
  chordBars,
  chordBefore,
  chordIds,
  deleteBar,
  insertBar,
  moveBar,
  newChordId,
  nextSectionKey,
  parseForm,
  pinVoicing,
  previousBar,
  removeEnding,
  removeSection,
  renameSectionKey,
  setBarChords,
  unpinVoicing,
} from "./edits";
import type { BarRef } from "../barRef";

/** A pinned piano voicing. */
function pin(notes: number[]) {
  return { piano: { notes } };
}

function song(): Song {
  return {
    schema_version: 1,
    id: "s",
    meta: { title: "T", composer: "", key: "", style: "", time_signature: "4/4", tags: [] },
    form: ["A", "A", "B"],
    sections: {
      A: {
        label: "A",
        bars: [
          {
            chords: [
              { id: "aaaaaaa0", symbol: "Cm7", beats: 2 },
              { id: "aaaaaaa1", symbol: "F7", beats: 2 },
            ],
          },
          { chords: [{ id: "aaaaaaa2", symbol: "Bbmaj7", beats: 4 }] },
        ],
        endings: [{ bars: [{ chords: [{ id: "aaaaaaa3", symbol: "G7", beats: 4 }] }] }],
      },
      B: { label: "Bridge", bars: [{ chords: [] }], endings: [] },
    },
    voicing_overrides: { aaaaaaa1: pin([53, 57, 63]), aaaaaaa3: pin([50, 55, 58, 62]) },
  };
}

const A0: BarRef = { section: "A", ending: null, index: 0 };
const symbols = (s: Song, ref: Omit<BarRef, "index">) =>
  (ref.ending === null
    ? s.sections[ref.section]?.bars
    : s.sections[ref.section]?.endings[ref.ending]?.bars
  )?.map((b) => b.chords.map((c) => c.symbol).join(" "));

describe("song edits", () => {
  it("makes well-formed, unique chord ids", () => {
    const taken = new Set(["aaaaaaaa"]);
    const ids = Array.from({ length: 200 }, () => newChordId(taken));
    expect(ids.every((id) => /^[a-z0-9]{8}$/.test(id))).toBe(true);
    expect(new Set(ids).size).toBe(200);
  });

  it("sets a bar's chords, keeping ids by position and dropping removed overrides", () => {
    const next = produce(song(), (d) => {
      setBarChords(d, A0, [{ symbol: "Cm9", beats: 4 }]);
    });
    expect(next.sections.A?.bars[0]?.chords).toEqual([{ id: "aaaaaaa0", symbol: "Cm9", beats: 4 }]);
    expect(next.voicing_overrides).toEqual({ aaaaaaa3: pin([50, 55, 58, 62]) });

    const more = produce(next, (d) => {
      setBarChords(d, A0, [
        { symbol: "Cm9", beats: 2 },
        { symbol: "F13", beats: 2 },
      ]);
    });
    const [first, second] = more.sections.A?.bars[0]?.chords ?? [];
    expect(first?.id).toBe("aaaaaaa0");
    expect(second?.id).toMatch(/^[a-z0-9]{8}$/);
    expect(
      produce(more, (d) => {
        setBarChords(d, A0, [
          { symbol: "Cm9", beats: 2 },
          { symbol: "F13", beats: 2 },
        ]);
      }),
    ).toBe(more); // the same chords: no change at all
    expect(chordIds(more).size).toBe(4); // aaaaaaa1 went in the first edit
  });

  it("inserts, appends, moves and deletes bars", () => {
    let s = song();
    s = produce(s, (d) => {
      expect(insertBar(d, A0, "after")).toEqual({ ...A0, index: 1 });
    });
    expect(symbols(s, A0)).toEqual(["Cm7 F7", "", "Bbmaj7"]);
    s = produce(s, (d) => {
      expect(moveBar(d, { ...A0, index: 2 }, -1)).toEqual({ ...A0, index: 1 });
      expect(moveBar(d, A0, -1)).toBeUndefined();
    });
    expect(symbols(s, A0)).toEqual(["Cm7 F7", "Bbmaj7", ""]);
    s = produce(s, (d) => {
      appendBar(d, { section: "A", ending: 0 });
      deleteBar(d, A0);
    });
    expect(symbols(s, A0)).toEqual(["Bbmaj7", ""]);
    expect(symbols(s, { section: "A", ending: 0 })).toEqual(["G7", ""]);
    expect(s.voicing_overrides).toEqual({ aaaaaaa3: pin([50, 55, 58, 62]) });
  });

  it("finds the bar % repeats, including across into an ending", () => {
    const s = song();
    expect(previousBar(s, { ...A0, index: 1 })?.chords[0]?.symbol).toBe("Cm7");
    expect(previousBar(s, { section: "A", ending: 0, index: 0 })?.chords[0]?.symbol).toBe("Bbmaj7");
    expect(previousBar(s, A0)).toBeUndefined();
  });

  it("adds, renames and removes sections, keeping the form in step", () => {
    let s = song();
    expect(nextSectionKey(s)).toBe("C");
    s = produce(s, (d) => {
      addSection(d, "C", "Coda");
    });
    expect(s.form).toEqual(["A", "A", "B", "C"]);
    expect(s.sections.C?.bars).toHaveLength(4);

    s = produce(s, (d) => {
      renameSectionKey(d, "A", "A1");
      renameSectionKey(d, "B", "C"); // taken: ignored
      renameSectionKey(d, "B", "B 2"); // invalid: ignored
    });
    expect(s.form).toEqual(["A1", "A1", "B", "C"]);
    expect(s.sections.A1?.label).toBe("A1");

    s = produce(s, (d) => {
      removeSection(d, "A1");
    });
    expect(s.form).toEqual(["B", "C"]);
    expect(s.voicing_overrides).toEqual({});
  });

  it("adds and removes endings", () => {
    const s = produce(song(), (d) => {
      addEnding(d, "A");
      removeEnding(d, "A", 0);
    });
    expect(s.sections.A?.endings).toEqual([{ bars: [{ chords: [] }] }]);
    expect(s.voicing_overrides).toEqual({ aaaaaaa1: pin([53, 57, 63]) });
  });

  it("parses a typed form", () => {
    expect(parseForm(" A  A B ", song())).toEqual({ status: "ok", form: ["A", "A", "B"] });
    expect(parseForm("A X Y X", song())).toEqual({ status: "error", unknown: ["X", "Y"] });
  });

  it("pins and unpins per instrument, keeping the other", () => {
    const guitar = { frets: [null, 3, 5, 3, 4, null], tuning: [40, 45, 50, 55, 59, 64], capo: 0 };
    let s = produce(song(), (d) => {
      pinVoicing(d, "aaaaaaa1", { guitar });
    });
    expect(s.voicing_overrides.aaaaaaa1).toEqual({ piano: { notes: [53, 57, 63] }, guitar });
    s = produce(s, (d) => {
      unpinVoicing(d, "aaaaaaa1", "piano");
    });
    expect(s.voicing_overrides.aaaaaaa1).toEqual({ guitar });
    s = produce(s, (d) => {
      unpinVoicing(d, "aaaaaaa1", "guitar");
      unpinVoicing(d, "nothing0", "guitar");
    });
    expect(s.voicing_overrides.aaaaaaa1).toBeUndefined();
  });

  it("finds each chord's bar", () => {
    const bars = chordBars(song());
    expect(bars.get("aaaaaaa1")).toEqual({ section: "A", ending: null, index: 0 });
    expect(bars.size).toBe(chordIds(song()).size);
  });
});

describe("applySuggestion", () => {
  const edit = (chord_id: string, before: string, chords: [string, number][]) => ({
    chord_id,
    before,
    chords: chords.map(([symbol, beats]) => ({ symbol, beats })),
  });

  it("swaps a chord in place, keeping its id and pin", () => {
    let ok = false;
    const after = produce(song(), (d) => {
      ok = applySuggestion(d, { edits: [edit("aaaaaaa1", "F7", [["B7", 2]])] });
    });
    expect(ok).toBe(true);
    expect(after.sections.A?.bars[0]?.chords).toEqual([
      { id: "aaaaaaa0", symbol: "Cm7", beats: 2 },
      { id: "aaaaaaa1", symbol: "B7", beats: 2 },
    ]);
    // The pin follows its chord; the voicing panel warns that it no longer fits.
    expect(after.voicing_overrides.aaaaaaa1).toEqual(pin([53, 57, 63]));
  });

  it("splits a chord: the unchanged symbol keeps the id, the new chord gets a fresh one", () => {
    const after = produce(song(), (d) => {
      applySuggestion(d, {
        edits: [
          edit("aaaaaaa2", "Bbmaj7", [
            ["Bbmaj7", 2],
            ["Bdim7", 2],
          ]),
        ],
      });
    });
    const chords = after.sections.A?.bars[1]?.chords ?? [];
    expect(chords.map((c) => [c.symbol, c.beats])).toEqual([
      ["Bbmaj7", 2],
      ["Bdim7", 2],
    ]);
    expect(chords[0]?.id).toBe("aaaaaaa2");
    expect(chords[1]?.id).toMatch(/^[a-z0-9]{8}$/);
    expect(chordIds(song()).has(chords[1]?.id ?? "")).toBe(false);
  });

  it("inserts before a kept chord (related ii)", () => {
    const after = produce(song(), (d) => {
      applySuggestion(d, {
        edits: [
          edit("aaaaaaa3", "G7", [
            ["Dm7", 2],
            ["G7", 2],
          ]),
        ],
      });
    });
    const chords = after.sections.A?.endings[0]?.bars[0]?.chords ?? [];
    expect(chords.map((c) => c.symbol)).toEqual(["Dm7", "G7"]);
    expect(chords[1]?.id).toBe("aaaaaaa3");
  });

  it("handles two edits in one bar", () => {
    const after = produce(song(), (d) => {
      applySuggestion(d, {
        edits: [
          edit("aaaaaaa0", "Cm7", [["F#m7", 2]]),
          edit("aaaaaaa1", "F7", [
            ["B7", 1],
            ["Bb7", 1],
          ]),
        ],
      });
    });
    expect(after.sections.A?.bars[0]?.chords.map((c) => c.symbol)).toEqual(["F#m7", "B7", "Bb7"]);
  });

  it("changes nothing when the song moved on", () => {
    let ok = true;
    const before = song();
    const after = produce(before, (d) => {
      ok = applySuggestion(d, {
        edits: [edit("aaaaaaa0", "Cm7", [["F#m7", 2]]), edit("gone0000", "G7", [["Db7", 4]])],
      });
    });
    expect(ok).toBe(false);
    expect(after).toBe(before);
    const respelled = produce(before, (d) => {
      ok = applySuggestion(d, { edits: [edit("aaaaaaa0", "Cm9", [["F#m7", 2]])] });
    });
    expect(ok).toBe(false);
    expect(respelled).toBe(before);
  });
});

describe("chordBefore", () => {
  it("finds the last chord written before a bar, skipping empty bars", () => {
    const s = song();
    expect(chordBefore(s, { section: "A", ending: null, index: 1 })?.symbol).toBe("F7");
    expect(chordBefore(s, A0)).toBeUndefined();
    // An ending follows its section's bars.
    expect(chordBefore(s, { section: "A", ending: 0, index: 0 })?.symbol).toBe("Bbmaj7");
    const gap = produce(s, (d) => {
      d.sections.A?.bars.push({ chords: [] }, { chords: [] });
    });
    expect(chordBefore(gap, { section: "A", ending: null, index: 3 })?.symbol).toBe("Bbmaj7");
    expect(chordBefore(s, { section: "B", ending: null, index: 0 })).toBeUndefined();
  });
});

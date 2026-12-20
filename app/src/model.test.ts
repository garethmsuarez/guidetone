import { describe, expect, it } from "vitest";
import type { Song } from "./model";

// The .jchart fixtures are what Rust writes, so they must fit the generated types.
const fixtures = import.meta.glob<string>("../../fixtures/*.jchart", {
  query: "?raw",
  import: "default",
  eager: true,
});

function chords(song: Song) {
  return Object.values(song.sections).flatMap((s) =>
    [...s.bars, ...s.endings.flatMap((e) => e.bars)].flatMap((b) => b.chords),
  );
}

describe("generated song types", () => {
  it("describe a song written in TypeScript", () => {
    const song = {
      schema_version: 1,
      id: "0d6e1f0c-3b7a-4f3e-9c55-2b1a8d7e6f40",
      meta: {
        title: "T",
        composer: "",
        key: "C major",
        style: "",
        tempo: 120,
        time_signature: "4/4",
        tags: [],
      },
      form: ["A"],
      sections: {
        A: {
          label: "A",
          bars: [{ chords: [{ id: "k3f9x2qa", symbol: "Cmaj7", beats: 4 }] }],
          endings: [],
        },
      },
      voicing_overrides: {
        k3f9x2qa: { piano: { notes: [52, 55, 59, 62], template: "rootless_a" } },
      },
    } satisfies Song;
    expect(chords(song).map((c) => c.symbol)).toEqual(["Cmaj7"]);
  });

  it("fit every fixture", () => {
    const entries = Object.entries(fixtures);
    expect(entries.length).toBeGreaterThanOrEqual(6);
    for (const [path, text] of entries) {
      const song = JSON.parse(text) as Song;
      expect(song.schema_version, path).toBe(1);
      expect(typeof song.meta.title, path).toBe("string");
      for (const key of song.form) expect(song.sections[key], `${path}: ${key}`).toBeDefined();
      for (const chord of chords(song)) {
        expect(chord.id, path).toMatch(/^[a-z0-9]{8}$/);
        expect(chord.beats, path).toBeGreaterThan(0);
      }
    }
  });
});

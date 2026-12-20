import { beforeEach, describe, expect, it } from "vitest";
import type { Song } from "../model";
import { isDirty, position, useDocument } from "./store";

function song(): Song {
  return {
    schema_version: 1,
    id: "song-1",
    meta: {
      title: "Two Roads",
      composer: "",
      key: "C major",
      style: "",
      tempo: 140,
      time_signature: "4/4",
      tags: [],
    },
    form: ["A"],
    sections: {
      A: {
        label: "A",
        bars: [{ chords: [{ id: "aaaaaaaa", symbol: "Cmaj7", beats: 4 }] }],
        endings: [],
      },
    },
    voicing_overrides: {},
  };
}

const store = () => useDocument.getState();

describe("document store", () => {
  beforeEach(() => {
    store().close();
    store().open("/charts/two-roads.jchart", song());
  });

  it("opens clean", () => {
    expect(store().doc?.song.meta.title).toBe("Two Roads");
    expect(isDirty(store())).toBe(false);
  });

  it("records edits and undoes and redoes them", () => {
    store().edit("Rename", (s) => {
      s.meta.title = "Three Roads";
    });
    store().edit("Tempo", (s) => {
      s.meta.tempo = 160;
    });
    expect(store().doc?.song.meta).toMatchObject({ title: "Three Roads", tempo: 160 });
    expect(store().past.map((e) => e.label)).toEqual(["Rename", "Tempo"]);

    store().undo();
    expect(store().doc?.song.meta).toMatchObject({ title: "Three Roads", tempo: 140 });
    store().undo();
    expect(store().doc?.song.meta.title).toBe("Two Roads");
    store().undo(); // nothing left: no-op
    expect(store().doc?.song).toEqual(song());

    store().redo();
    store().redo();
    expect(store().doc?.song.meta).toMatchObject({ title: "Three Roads", tempo: 160 });
  });

  it("drops the redo stack on a new edit", () => {
    store().edit("A", (s) => {
      s.meta.title = "A";
    });
    store().undo();
    store().edit("B", (s) => {
      s.meta.title = "B";
    });
    expect(store().future).toEqual([]);
    store().redo();
    expect(store().doc?.song.meta.title).toBe("B");
  });

  it("does not record edits that change nothing", () => {
    store().edit("Same", (s) => {
      s.meta.title = "Two Roads";
    });
    expect(store().past).toEqual([]);
    expect(isDirty(store())).toBe(false);
  });

  it("is dirty until saved, and clean again when undone back to the save", () => {
    store().edit("Rename", (s) => {
      s.meta.title = "Saved Title";
    });
    expect(isDirty(store())).toBe(true);
    store().markSaved(position(store()));
    expect(isDirty(store())).toBe(false);

    store().edit("Rename again", (s) => {
      s.meta.title = "Unsaved";
    });
    expect(isDirty(store())).toBe(true);
    store().undo();
    expect(isDirty(store())).toBe(false);
    store().undo(); // before the save: dirty again
    expect(isDirty(store())).toBe(true);
  });

  it("merges consecutive edits with the same coalesce key", () => {
    for (const title of ["T", "Tw", "Two"]) {
      store().edit(
        "Title",
        (s) => {
          s.meta.title = title;
        },
        "title#1",
      );
    }
    store().edit("Tempo", (s) => {
      s.meta.tempo = 90;
    });
    store().edit(
      "Title",
      (s) => {
        s.meta.title = "Twos";
      },
      "title#1",
    );
    expect(store().past.map((e) => e.label)).toEqual(["Title", "Tempo", "Title"]);
    store().undo();
    store().undo();
    expect(store().doc?.song.meta.title).toBe("Two");
    store().undo();
    expect(store().doc?.song.meta.title).toBe("Two Roads");
  });

  it("does not merge into the saved step", () => {
    store().edit(
      "Title",
      (s) => {
        s.meta.title = "A";
      },
      "k",
    );
    store().markSaved(position(store()));
    store().edit(
      "Title",
      (s) => {
        s.meta.title = "AB";
      },
      "k",
    );
    expect(store().past).toHaveLength(2);
    expect(isDirty(store())).toBe(true);
    store().undo();
    expect(isDirty(store())).toBe(false);
  });

  it("keeps fields the TS types don't know about", () => {
    const withExtra = { ...song(), future_field: { a: 1 } } as Song;
    store().open("/charts/x.jchart", withExtra);
    store().edit("Rename", (s) => {
      s.meta.title = "New";
    });
    expect(store().doc?.song).toMatchObject({ future_field: { a: 1 } });
  });

  it("edits nothing when no document is open", () => {
    store().close();
    store().edit("Rename", (s) => {
      s.meta.title = "x";
    });
    store().undo();
    expect(store().doc).toBeNull();
    expect(store().past).toEqual([]);
  });
});

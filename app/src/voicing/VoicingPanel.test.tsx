import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { BarRef } from "../barRef";
import { useDocument } from "../document/store";
import type { GuitarView, PianoView, Song, VoicingSettings } from "../model";
import { onCommand, resetTauri, tauri } from "../test/tauri";
import { useVoicingSettings } from "./settings";
import { VoicingPanel } from "./VoicingPanel";

vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("../test/tauri")).tauri.invoke,
}));

const song: Song = {
  schema_version: 1,
  id: "s",
  meta: { title: "T", composer: "", key: "", style: "", time_signature: "4/4", tags: [] },
  form: ["A"],
  sections: {
    A: {
      label: "A",
      bars: [
        { chords: [{ id: "d0000000", symbol: "Dm7", beats: 4 }] },
        {
          chords: [
            { id: "g0000001", symbol: "G7", beats: 2 },
            { id: "g0000002", symbol: "G7b9", beats: 2 },
          ],
        },
      ],
      endings: [],
    },
  },
  voicing_overrides: {},
};

const piano = (label: string, notes: number[]): PianoView => ({
  label,
  template: "rootless_b",
  notes,
  degrees: notes.map(() => "x"),
  names: notes.map(() => "n"),
});
const PIANO = [piano("Rootless B", [53, 57, 59, 64]), piano("Shell", [43, 53, 59])];
const GUITAR: GuitarView = {
  label: "3x343x",
  frets: [3, null, 3, 4, 3, null],
  fingers: [2, null, 3, 4, 1, null],
  barre: null,
  tuning: [40, 45, 50, 55, 59, 64],
  capo: 0,
  notes: [43, 53, 59, 62],
  degrees: ["1", "b7", "3", "5"],
  names: ["G", "F", "B", "D"],
  position: 3,
};

/** Answers like Rust: the song's pins decide `pinned`. */
function fakeVoicings() {
  onCommand("chord_voicings", (args) => {
    const s = args?.song as Song;
    const id = args?.chordId as string;
    const settings = args?.settings as VoicingSettings;
    const symbol = s.sections.A?.bars.flatMap((b) => b.chords).find((c) => c.id === id)?.symbol;
    const pin = s.voicing_overrides[id];
    if (settings.instrument === "guitar") {
      return {
        kind: "guitar",
        symbol,
        previous: "Dm7",
        voicings: [GUITAR],
        pinned: pin?.guitar ? { index: 0, problems: [] } : null,
      };
    }
    const index = PIANO.findIndex((v) => v.notes.join() === pin?.piano?.notes.join());
    return {
      kind: "piano",
      symbol,
      previous: "Dm7",
      voicings: PIANO,
      pinned:
        index >= 0
          ? { index, problems: symbol === "G7b9" ? ["has A, which G7b9 doesn’t allow"] : [] }
          : null,
    };
  });
}

const BAR: BarRef = { section: "A", ending: null, index: 1 };

function Panel() {
  const doc = useDocument((s) => s.doc);
  return doc ? <VoicingPanel song={doc.song} bar={BAR} /> : null;
}

const overrides = () => useDocument.getState().doc?.song.voicing_overrides;

describe("VoicingPanel", () => {
  beforeEach(() => {
    resetTauri();
    localStorage.clear();
    useVoicingSettings.setState({ instrument: "piano", capo: 0 });
    fakeVoicings();
    act(() => {
      useDocument.getState().open("/lib/s.jchart", song);
    });
  });

  it("shows ranked piano voicings and steps through them", async () => {
    const user = userEvent.setup();
    render(<Panel />);
    expect(await screen.findByRole("img", { name: "Piano: G7, Rootless B" })).toBeInTheDocument();
    expect(screen.getByText(/leading from Dm7/)).toBeInTheDocument();
    expect(screen.getByText("1 of 2")).toBeInTheDocument();
    const active = document.querySelectorAll(".keyboard rect.active");
    expect([...active].map((k) => k.getAttribute("data-midi"))).toEqual(["53", "57", "59", "64"]);

    await user.click(screen.getByRole("button", { name: "Next voicing" }));
    expect(screen.getByRole("img", { name: "Piano: G7, Shell" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Next voicing" }));
    expect(screen.getByText("1 of 2")).toBeInTheDocument(); // wraps around
    expect(tauri.invoke).toHaveBeenCalledWith("chord_voicings", expect.anything(), undefined);
  });

  it("pins and unpins, one undo step each, and switches chords in the bar", async () => {
    const user = userEvent.setup();
    render(<Panel />);
    await screen.findByRole("img", { name: "Piano: G7, Rootless B" });
    await user.click(screen.getByRole("button", { name: "Next voicing" }));
    await user.click(screen.getByRole("button", { name: "Pin this voicing" }));
    expect(overrides()).toEqual({
      g0000001: { piano: { notes: [43, 53, 59], template: "rootless_b" } },
    });
    expect(await screen.findByText("Pinned")).toBeInTheDocument();
    expect(screen.getByRole("img", { name: "Piano: G7, Shell" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Unpin" }));
    expect(overrides()).toEqual({});
    expect(useDocument.getState().past.map((e) => e.label)).toEqual([
      "Pin voicing",
      "Unpin voicing",
    ]);

    await user.click(screen.getByRole("button", { name: "G7b9" }));
    expect(await screen.findByRole("img", { name: "Piano: G7b9, Rootless B" })).toBeInTheDocument();
  });

  it("warns when the pin no longer fits", async () => {
    const user = userEvent.setup();
    act(() => {
      useDocument.getState().edit("pin", (d) => {
        d.voicing_overrides.g0000002 = { piano: { notes: [53, 57, 59, 64] } };
      });
    });
    render(<Panel />);
    await user.click(await screen.findByRole("button", { name: "G7b9" }));
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("doesn’t fit G7b9: has A, which G7b9 doesn’t allow");
    await user.click(within(alert).getByRole("button", { name: "Unpin" }));
    expect(overrides()).toEqual({});
  });

  it("shows guitar fingerings and pins them beside the piano pin", async () => {
    const user = userEvent.setup();
    act(() => {
      useDocument.getState().edit("pin", (d) => {
        d.voicing_overrides.g0000001 = { piano: { notes: [53, 57, 59, 64] } };
      });
    });
    render(<Panel />);
    await screen.findByRole("img", { name: /^Piano/ });
    await user.click(screen.getByRole("button", { name: "Guitar" }));
    expect(await screen.findByRole("img", { name: "Guitar: G7, 3x343x" })).toBeInTheDocument();
    const call = tauri.invoke.mock.calls.filter(([cmd]) => cmd === "chord_voicings").at(-1);
    expect(call?.[1]?.settings).toMatchObject({ instrument: "guitar", capo: 0, max_span: 4 });

    await user.click(screen.getByRole("button", { name: "Pin this voicing" }));
    expect(overrides()?.g0000001).toEqual({
      piano: { notes: [53, 57, 59, 64] },
      guitar: { frets: [3, null, 3, 4, 3, null], tuning: [40, 45, 50, 55, 59, 64], capo: 0 },
    });
  });

  it("reports chords that can't be voiced", async () => {
    onCommand("chord_voicings", () => ({ kind: "error", message: "Can’t read “H7”" }));
    render(<Panel />);
    expect(await screen.findByText("Can’t read “H7”")).toBeInTheDocument();
  });
});

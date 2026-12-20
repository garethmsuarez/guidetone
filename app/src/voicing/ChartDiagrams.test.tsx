import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ChartView } from "../chart/ChartView";
import { clearParseCache } from "../chart/useParsedChords";
import { useDocument } from "../document/store";
import type { ChordDiagram, GuitarView, PianoView, Song, VoicingSettings } from "../model";
import { onCommand, resetTauri, tauri } from "../test/tauri";
import { ChartDiagrams } from "./ChartDiagrams";
import { useVoicingSettings } from "./settings";

vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("../test/tauri")).tauri.invoke,
}));

const song: Song = {
  schema_version: 1,
  id: "s",
  meta: { title: "T", composer: "", key: "", style: "", time_signature: "4/4", tags: [] },
  form: ["A", "B"],
  sections: {
    A: {
      label: "A",
      bars: [
        { chords: [{ id: "d0000000", symbol: "Dm7", beats: 4 }] },
        { chords: [{ id: "g0000000", symbol: "G7#9", beats: 4 }] },
      ],
      endings: [],
    },
    B: {
      label: "Bridge",
      bars: [{ chords: [{ id: "h0000000", symbol: "H7", beats: 4 }] }],
      endings: [],
    },
  },
  voicing_overrides: { g0000000: { piano: { notes: [53, 57, 59, 64] } } },
};

const piano = (label: string, notes: number[]): PianoView => ({
  label,
  template: null,
  notes,
  degrees: notes.map(() => "x"),
  names: notes.map(() => "n"),
});
const guitar: GuitarView = {
  label: "x5355x",
  frets: [null, 5, 3, 5, 5, null],
  fingers: [null, 3, 1, 4, 4, null],
  barre: null,
  tuning: [40, 45, 50, 55, 59, 64],
  capo: 0,
  notes: [50, 53, 60, 64],
  degrees: ["1", "b3", "b7", "9"],
  names: ["D", "F", "C", "E"],
  position: 3,
};

function answer(settings: VoicingSettings): ChordDiagram[] {
  const view = (notes: number[]): ChordDiagram["diagram"] =>
    settings.instrument === "piano"
      ? { kind: "piano", view: piano("Rootless A", notes), pinned: false, problems: [] }
      : { kind: "guitar", view: guitar, pinned: false, problems: [] };
  return [
    { chord_id: "d0000000", symbol: "Dm7", diagram: view([53, 57, 60, 64]) },
    {
      chord_id: "g0000000",
      symbol: "G7#9",
      diagram: {
        kind: "piano",
        view: piano("Pinned", [53, 57, 59, 64]),
        pinned: true,
        problems: ["has A, which G7#9 doesn’t allow"],
      },
    },
    { chord_id: "h0000000", symbol: "H7", diagram: { kind: "error", message: "Can’t read “H7”" } },
  ];
}

describe("ChartDiagrams", () => {
  beforeEach(() => {
    resetTauri();
    clearParseCache();
    localStorage.clear();
    useVoicingSettings.setState({ instrument: "piano", capo: 0, showDiagrams: false });
    onCommand("song_diagrams", (args) => answer(args?.settings as VoicingSettings));
    onCommand("parse_chords", (args) =>
      (args?.symbols as string[]).map(() => ({ status: "error", message: "x", position: 0 })),
    );
  });

  it("shows every chord by section, with pins, misfits and errors", async () => {
    const onSelect = vi.fn();
    render(<ChartDiagrams song={song} selected={null} onSelect={onSelect} />);
    expect(await screen.findByRole("img", { name: "Piano: Dm7, Rootless A" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "A" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Bridge" })).toBeInTheDocument();
    const misfit = screen.getByRole("button", { name: "G7#9, pin doesn’t fit" });
    expect(misfit).toHaveAttribute("title", "has A, which G7#9 doesn’t allow");
    expect(screen.getByText("Can’t read “H7”")).toBeInTheDocument();
    // Card keyboards have no labels under the keys; the caption names the notes.
    expect(document.querySelectorAll(".diagram-card .key-name")).toHaveLength(0);
    expect(screen.getAllByText("x x x x", { exact: false }).length).toBeGreaterThan(0);

    await userEvent.click(misfit);
    expect(onSelect).toHaveBeenCalledWith({ section: "A", ending: null, index: 1 });
  });

  it("follows the instrument and capo", async () => {
    const user = userEvent.setup();
    render(<ChartDiagrams song={song} selected={null} onSelect={vi.fn()} />);
    await screen.findByRole("img", { name: /^Piano: Dm7/ });
    await user.click(screen.getByRole("button", { name: "Guitar" }));
    expect(await screen.findByRole("img", { name: "Guitar: Dm7, x5355x" })).toBeInTheDocument();
    const last = tauri.invoke.mock.calls.filter(([cmd]) => cmd === "song_diagrams").at(-1);
    expect(last?.[1]?.settings).toMatchObject({ instrument: "guitar", capo: 0 });
  });

  it("is toggled from the chart, and a card selects its bar", async () => {
    const user = userEvent.setup();
    act(() => {
      useDocument.getState().open("/lib/s.jchart", song);
    });
    render(<ChartView song={song} />);
    expect(screen.queryByRole("region", { name: "Diagrams" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("checkbox", { name: "Diagrams" }));
    const region = screen.getByRole("region", { name: "Diagrams" });
    const card = await within(region).findByRole("button", { name: "Dm7" });
    await user.click(card);
    expect(screen.getByRole("toolbar", { name: "Selected bar" })).toHaveTextContent("Bar 1 of A");
    expect(card).toHaveAttribute("aria-pressed", "true");
    expect(useVoicingSettings.getState().showDiagrams).toBe(true);
  });
});

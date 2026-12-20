import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Song } from "../model";
import { onCommand, resetTauri, tauri } from "../test/tauri";
import { ChartView } from "./ChartView";
import { clearParseCache } from "./useParsedChords";

vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("../test/tauri")).tauri.invoke,
}));

const song: Song = {
  schema_version: 1,
  id: "s",
  meta: { title: "Little Tune", composer: "", key: "", style: "", time_signature: "4/4", tags: [] },
  form: ["A", "A"],
  sections: {
    A: {
      label: "A",
      bars: [
        { chords: [{ id: "a0000000", symbol: "Bbmaj7", beats: 4 }] },
        { chords: [{ id: "a0000001", symbol: "Bbmaj7", beats: 4 }] },
        { chords: [{ id: "a0000002", symbol: "H7", beats: 4 }] },
      ],
      endings: [],
    },
  },
  voicing_overrides: {},
};

const bbmaj7 = {
  status: "ok",
  canonical: "Bbmaj7",
  parts: {
    root: "Bb",
    quality: "",
    major_seventh: "maj",
    extension: "7",
    sus: null,
    alt: false,
    alterations: [],
    added: [],
    omitted: [],
    bass: null,
    notes: ["Bb", "D", "F", "A"],
  },
};

describe("ChartView", () => {
  beforeEach(() => {
    resetTauri();
    clearParseCache();
    localStorage.clear();
    onCommand("parse_chords", (args) =>
      (args?.symbols as string[]).map((s) =>
        s === "Bbmaj7"
          ? bbmaj7
          : { status: "error", message: "expected a root note A–G", position: 0 },
      ),
    );
  });

  it("parses each distinct symbol once and draws the chart", async () => {
    const { container } = render(<ChartView song={song} />);
    expect(screen.getByRole("img", { name: "Chord chart: Little Tune" })).toBeInTheDocument();

    await vi.waitFor(() => {
      expect(container.querySelector('[data-symbol="Bbmaj7"]')).toHaveTextContent("B♭Δ7");
    });
    expect(tauri.invoke).toHaveBeenCalledTimes(1);
    expect(tauri.invoke).toHaveBeenCalledWith(
      "parse_chords",
      { symbols: ["Bbmaj7", "H7"] },
      undefined,
    );

    // The second Bbmaj7 bar is a repeat sign; the bad symbol is drawn as written, marked.
    expect(container.querySelectorAll(".repeat-bar")).toHaveLength(1);
    const bad = container.querySelector('[data-symbol="H7"]');
    expect(bad).toHaveClass("invalid");
    expect(bad).toHaveTextContent("H7");
  });

  it("switches between Δ7 and maj7", async () => {
    const { container } = render(<ChartView song={song} />);
    await vi.waitFor(() => {
      expect(container.querySelector('[data-symbol="Bbmaj7"]')).toHaveTextContent("B♭Δ7");
    });
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Major seventh" }), "maj");
    expect(container.querySelector('[data-symbol="Bbmaj7"]')).toHaveTextContent("B♭maj7");
  });
});

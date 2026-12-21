import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Song } from "../model";
import { onCommand, resetTauri, tauri } from "../test/tauri";
import { useDocument } from "../document/store";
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
    expect(screen.getByRole("group", { name: "Chord chart: Little Tune" })).toBeInTheDocument();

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

describe("analysis overlay", () => {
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
    onCommand("analyze_song", () => ({
      sections: [{ section: "A", key: "Bb major", confidence: 0.8 }],
      chords: [
        {
          chord_id: "a0000000",
          symbol: "Bbmaj7",
          analysis: {
            kind: "chord",
            label: "Imaj7",
            roman: "Imaj7",
            function: "tonic",
            target: null,
            key: "Bb major",
          },
        },
        { chord_id: "a0000002", symbol: "H7", analysis: { kind: "error", message: "bad" } },
      ],
      units: [],
    }));
  });

  it("is off until asked for, then shows numerals and the section's key", async () => {
    const user = userEvent.setup();
    const { container } = render(<ChartView song={song} />);
    await vi.waitFor(() => {
      expect(container.querySelector('[data-symbol="Bbmaj7"]')).toBeInTheDocument();
    });
    expect(tauri.invoke).not.toHaveBeenCalledWith("analyze_song", expect.anything(), undefined);
    expect(container.querySelector(".numeral")).toBeNull();

    await user.click(screen.getByRole("checkbox", { name: "Analysis" }));
    await vi.waitFor(() => {
      expect(container.querySelector('[data-numeral="Imaj7"]')).toBeInTheDocument();
    });
    const numeral = container.querySelector('[data-numeral="Imaj7"]');
    expect(numeral).toHaveClass("numeral", "tonic");
    expect(numeral?.querySelector("title")).toHaveTextContent("Bbmaj7: Imaj7, tonic, in Bb major");
    // Only chords Rust could read get one.
    expect(container.querySelectorAll(".numeral")).toHaveLength(1);
    expect(container.querySelector(".section-name")).toHaveTextContent("Bb major");

    await user.click(screen.getByRole("checkbox", { name: "Analysis" }));
    expect(container.querySelector(".numeral")).toBeNull();
    expect(container.querySelector(".section-name")).toBeNull();
  });
});

/** A stand-in for Rust's bar cell rules, enough for these tests. */
function fakeBarCommands() {
  onCommand("format_bar", (args) => {
    const chords = args?.chords as { symbol: string }[];
    return chords.map((c) => c.symbol).join(" "); // the binding wraps it in `{ status, data }`
  });
  onCommand("parse_bar", (args) => {
    const tokens = (args?.text as string).split(/\s+/).filter(Boolean);
    if (tokens.includes("%")) return { status: "ok", cell: { kind: "repeat" } };
    if (tokens.length > 0 && 4 % tokens.length !== 0) {
      return { status: "error", message: "can't split 4 beats evenly between 3 chords" };
    }
    const beats = tokens.length ? 4 / tokens.length : 0;
    return {
      status: "ok",
      cell: { kind: "chords", chords: tokens.map((symbol) => ({ symbol, beats })) },
    };
  });
}

/** The chart of the open document, as the editor shows it. */
function OpenChart() {
  const doc = useDocument((s) => s.doc);
  return doc ? <ChartView song={doc.song} /> : null;
}

const bars = () => useDocument.getState().doc?.song.sections.A?.bars ?? [];
const spelled = () =>
  bars().map((b) => b.chords.map((c) => `${c.symbol}/${String(c.beats)}`).join(" "));

describe("editing bars in the chart", () => {
  beforeEach(() => {
    resetTauri();
    clearParseCache();
    onCommand("parse_chords", (args) =>
      (args?.symbols as string[]).map((s) =>
        s === "H7" ? { status: "error", message: "expected a root note A–G", position: 0 } : bbmaj7,
      ),
    );
    fakeBarCommands();
    act(() => {
      useDocument.getState().open("/lib/little.jchart", song);
    });
  });

  it("types chords into a bar, keeping the first chord's id", async () => {
    const user = userEvent.setup();
    render(<OpenChart />);
    await user.click(screen.getByRole("button", { name: "Bar 3 of A" }));
    const input = await screen.findByRole("textbox", { name: "Chords, Bar 3 of A" });
    await vi.waitFor(() => {
      expect(input).toHaveValue("H7");
    });
    expect(await screen.findByText("Can’t read “H7”: kept as written")).toBeInTheDocument();

    await user.clear(input);
    await user.type(input, "Cm7 F7{Enter}");
    await vi.waitFor(() => {
      expect(spelled()[2]).toBe("Cm7/2 F7/2");
    });
    expect(bars()[2]?.chords[0]?.id).toBe("a0000002");
    // Last bar: editing ends and the bar keeps focus.
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Bar 3 of A" })).toHaveFocus();
    expect(useDocument.getState().past.map((e) => e.label)).toEqual(["Edit bar"]);
  });

  it("refuses a bar that can't be read, and Escape leaves it unchanged", async () => {
    const user = userEvent.setup();
    render(<OpenChart />);
    await user.click(screen.getByRole("button", { name: "Bar 1 of A" }));
    const input = await screen.findByRole("textbox", { name: "Chords, Bar 1 of A" });
    await vi.waitFor(() => {
      expect(input).toBeEnabled();
    });
    await user.clear(input);
    await user.type(input, "A B C{Enter}");
    expect(await screen.findByRole("alert")).toHaveTextContent("evenly");
    expect(input).toHaveAttribute("aria-invalid", "true");

    await user.keyboard("{Escape}");
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
    expect(spelled()[0]).toBe("Bbmaj7/4");
    expect(useDocument.getState().past).toEqual([]);
  });

  it("moves on with Tab, and % copies the bar before", async () => {
    const user = userEvent.setup();
    render(<OpenChart />);
    await user.click(screen.getByRole("button", { name: "Bar 2 of A" }));
    let input = await screen.findByRole("textbox", { name: "Chords, Bar 2 of A" });
    await vi.waitFor(() => {
      expect(input).toBeEnabled();
    });
    await user.clear(input);
    await user.type(input, "Dm7 G7");
    await user.keyboard("{Tab}");

    input = await screen.findByRole("textbox", { name: "Chords, Bar 3 of A" });
    await vi.waitFor(() => {
      expect(input).toBeEnabled();
    });
    await user.clear(input);
    await user.type(input, "%");
    expect(await screen.findByText("Repeats the previous bar")).toBeInTheDocument();
    await user.keyboard("{Enter}");
    await vi.waitFor(() => {
      expect(spelled()).toEqual(["Bbmaj7/4", "Dm7/2 G7/2", "Dm7/2 G7/2"]);
    });
  });

  it("inserts, moves and deletes bars from the toolbar, each one undo step", async () => {
    const user = userEvent.setup();
    render(<OpenChart />);
    await user.click(screen.getByRole("button", { name: "Bar 1 of A" }));
    await user.keyboard("{Escape}");
    const tools = screen.getByRole("toolbar", { name: "Selected bar" });
    expect(tools).toHaveTextContent("Bar 1 of A");
    expect(screen.getByRole("button", { name: "Move bar left" })).toBeDisabled();

    await user.click(screen.getByRole("button", { name: "Insert after" }));
    expect(spelled()).toEqual(["Bbmaj7/4", "", "Bbmaj7/4", "H7/4"]);
    expect(tools).toHaveTextContent("Bar 2 of A"); // the new bar is selected

    await user.click(screen.getByRole("button", { name: "Move bar right" }));
    expect(spelled()).toEqual(["Bbmaj7/4", "Bbmaj7/4", "", "H7/4"]);

    await user.click(screen.getByRole("button", { name: "Delete bar" }));
    expect(spelled()).toEqual(["Bbmaj7/4", "Bbmaj7/4", "H7/4"]);
    expect(useDocument.getState().past.map((e) => e.label)).toEqual([
      "Insert bar",
      "Move bar",
      "Delete bar",
    ]);
  });
});

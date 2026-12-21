import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { BarRef } from "../barRef";
import { useDocument } from "../document/store";
import type { Song, SuggestionView } from "../model";
import { failCommand, onCommand, resetTauri, tauri } from "../test/tauri";
import { SuggestionsPanel } from "./SuggestionsPanel";

vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("../test/tauri")).tauri.invoke,
}));

const SONG: Song = {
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
        { chords: [] },
      ],
      endings: [],
    },
  },
  voicing_overrides: {},
};

const G7: BarRef = { section: "A", ending: null, index: 1 };
const EMPTY: BarRef = { section: "A", ending: null, index: 3 };

const suggestion = (
  rule: string,
  rule_name: string,
  title: string,
  edits: SuggestionView["edits"],
  advanced = false,
): SuggestionView => ({ rule, rule_name, description: `${rule_name}.`, advanced, title, edits });

const SUGGESTIONS: SuggestionView[] = [
  suggestion("tritone_sub", "Tritone substitution", "Db7 for G7", [
    { chord_id: "g0000000", before: "G7", chords: [{ symbol: "Db7", beats: 4 }] },
  ]),
  suggestion("backdoor", "Backdoor ii–V", "Fm7 Bb7 for Dm7 G7", [
    { chord_id: "d0000000", before: "Dm7", chords: [{ symbol: "Fm7", beats: 4 }] },
    { chord_id: "g0000000", before: "G7", chords: [{ symbol: "Bb7", beats: 4 }] },
  ]),
  suggestion("extensions", "Extensions", "G13 for G7", [
    { chord_id: "g0000000", before: "G7", chords: [{ symbol: "G13", beats: 4 }] },
  ]),
  suggestion(
    "coltrane",
    "Coltrane changes",
    "Coltrane changes into Cmaj7",
    [
      {
        chord_id: "g0000000",
        before: "G7",
        chords: [
          { symbol: "Abmaj7", beats: 2 },
          { symbol: "B7", beats: 2 },
        ],
      },
    ],
    true,
  ),
];

/** The panel on the store's song, as the editor shows it. */
function Panel({ bar }: { bar: BarRef }) {
  const song = useDocument((s) => s.doc?.song);
  return song ? <SuggestionsPanel song={song} bar={bar} /> : null;
}

/** Answers like Rust would, as long as the bar still holds G7. */
function fakeSuggestions() {
  onCommand("suggest_substitutions", (args) => {
    const song = args?.song as Song;
    const has = (id: string, symbol: string) =>
      Object.values(song.sections)
        .flatMap((s) => s.bars.flatMap((b) => b.chords))
        .some((c) => c.id === id && c.symbol === symbol);
    return has("g0000000", "G7") && has("d0000000", "Dm7") ? SUGGESTIONS : [];
  });
}

describe("SuggestionsPanel", () => {
  beforeEach(() => {
    resetTauri();
    useDocument.getState().open("/lib/t.jchart", SONG);
    fakeSuggestions();
  });

  it("asks for the selected bar's chords and groups suggestions by rule", async () => {
    render(<Panel bar={G7} />);
    expect(await screen.findByRole("button", { name: "Db7 for G7" })).toBeInTheDocument();
    expect(tauri.invoke).toHaveBeenCalledWith(
      "suggest_substitutions",
      expect.objectContaining({ selection: ["g0000000"] }),
      undefined,
    );
    const backdoor = screen.getByRole("group", { name: "Backdoor ii–V" });
    expect(within(backdoor).getByRole("button", { name: "Fm7 Bb7 for Dm7 G7" })).toBeVisible();
    // Coltrane changes sit under Advanced, closed.
    const advanced = screen.getByText("Advanced").closest("details");
    expect(advanced).not.toHaveAttribute("open");
    expect(
      within(advanced as HTMLElement).getByRole("button", { name: "Coltrane changes into Cmaj7" }),
    ).not.toBeVisible();
  });

  it("previews the bars a suggestion changes", async () => {
    const user = userEvent.setup();
    render(<Panel bar={G7} />);
    await user.click(await screen.findByRole("button", { name: "Fm7 Bb7 for Dm7 G7" }));
    const preview = screen.getByRole("table", { name: "Preview: Fm7 Bb7 for Dm7 G7" });
    const rows = within(preview)
      .getAllByRole("row")
      .map((r) => r.textContent);
    expect(rows).toEqual(["Bar 1 of ADm7→Fm7", "Bar 2 of AG7→Bb7"]);
    expect(screen.getByRole("button", { name: "Fm7 Bb7 for Dm7 G7" })).toHaveAttribute(
      "aria-expanded",
      "true",
    );
  });

  it("accepting is one undoable edit", async () => {
    const user = userEvent.setup();
    render(<Panel bar={G7} />);
    await user.click(await screen.findByRole("button", { name: "Fm7 Bb7 for Dm7 G7" }));
    await user.click(screen.getByRole("button", { name: "Accept" }));

    const state = useDocument.getState();
    const symbols = () =>
      useDocument
        .getState()
        .doc?.song.sections.A?.bars.flatMap((b) => b.chords.map((c) => c.symbol));
    expect(symbols()).toEqual(["Fm7", "Bb7", "Cmaj7"]);
    expect(state.past.map((e) => e.label)).toEqual(["Fm7 Bb7 for Dm7 G7"]);
    // The list is asked for again for the new chords (none here).
    expect(await screen.findByText("No suggestions for this bar.")).toBeInTheDocument();

    useDocument.getState().undo();
    expect(symbols()).toEqual(["Dm7", "G7", "Cmaj7"]);
    expect(await screen.findByRole("button", { name: "Db7 for G7" })).toBeInTheDocument();
  });

  it("dismissing hides a suggestion without editing", async () => {
    const user = userEvent.setup();
    render(<Panel bar={G7} />);
    await user.click(await screen.findByRole("button", { name: "G13 for G7" }));
    await user.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(screen.queryByRole("button", { name: "G13 for G7" })).not.toBeInTheDocument();
    // Its group goes with its last suggestion.
    expect(screen.queryByRole("group", { name: "Extensions" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Db7 for G7" })).toBeInTheDocument();
    expect(useDocument.getState().past).toEqual([]);
  });

  it("offers next chords for an empty bar; picking one fills it as one undo step", async () => {
    onCommand("suggest_next_chords", (args) =>
      args?.after === "c0000000"
        ? [
            { symbol: "Dm7", reason: "to the ii" },
            { symbol: "A7", reason: "V7/ii, heading for the ii" },
          ]
        : [],
    );
    const user = userEvent.setup();
    render(<Panel bar={EMPTY} />);
    expect(screen.getByText("This bar has no chords.")).toBeInTheDocument();
    const next = await screen.findByRole("group", { name: "Next chord" });
    expect(next).toHaveTextContent("after Cmaj7");
    expect(tauri.invoke).not.toHaveBeenCalledWith(
      "suggest_substitutions",
      expect.anything(),
      undefined,
    );

    await user.click(within(next).getByRole("button", { name: /^A7/ }));
    const bars = () => useDocument.getState().doc?.song.sections.A?.bars ?? [];
    expect(bars()[3]?.chords.map((c) => [c.symbol, c.beats])).toEqual([["A7", 4]]);
    expect(useDocument.getState().past.map((e) => e.label)).toEqual(["Add A7"]);
    useDocument.getState().undo();
    expect(bars()[3]?.chords).toEqual([]);
  });

  it("has no next chords at the start of a section", () => {
    const empty = { ...SONG, sections: { A: { label: "A", bars: [{ chords: [] }], endings: [] } } };
    useDocument.getState().open("/lib/e.jchart", empty);
    render(<Panel bar={{ section: "A", ending: null, index: 0 }} />);
    expect(screen.getByText(/Write a chord before this bar/)).toBeInTheDocument();
    expect(tauri.invoke).not.toHaveBeenCalled();
  });

  it("shows a failure", async () => {
    failCommand("suggest_substitutions", "boom");
    render(<Panel bar={G7} />);
    expect(await screen.findByText("boom")).toBeInTheDocument();
  });
});

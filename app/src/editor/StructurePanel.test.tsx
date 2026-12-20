import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { useDocument } from "../document/store";
import type { Song } from "../model";
import { StructurePanel } from "./StructurePanel";

const song: Song = {
  schema_version: 1,
  id: "s",
  meta: { title: "T", composer: "", key: "", style: "", time_signature: "4/4", tags: [] },
  form: ["A", "A", "B", "A"],
  sections: {
    A: { label: "A", bars: [{ chords: [] }, { chords: [] }], endings: [] },
    B: { label: "Bridge", bars: [{ chords: [] }], endings: [] },
  },
  voicing_overrides: {},
};

function Panel() {
  const doc = useDocument((s) => s.doc);
  return doc ? <StructurePanel song={doc.song} /> : null;
}

const current = () => {
  const doc = useDocument.getState().doc;
  if (!doc) throw new Error("no document");
  return doc.song;
};

describe("StructurePanel", () => {
  beforeEach(() => {
    act(() => {
      useDocument.getState().open("/lib/t.jchart", song);
    });
  });

  it("edits the form, refusing unknown sections", async () => {
    const user = userEvent.setup();
    render(<Panel />);
    const form = screen.getByRole("textbox", { name: "Form" });
    expect(form).toHaveValue("A A B A");

    await user.clear(form);
    await user.type(form, "A B C{Enter}");
    expect(screen.getByRole("alert")).toHaveTextContent("No section C");
    expect(current().form).toEqual(["A", "A", "B", "A"]);

    await user.clear(form);
    await user.type(form, "A B A{Enter}");
    expect(current().form).toEqual(["A", "B", "A"]);
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    act(() => {
      useDocument.getState().undo();
    });
    expect(screen.getByRole("textbox", { name: "Form" })).toHaveValue("A A B A");
  });

  it("adds, renames and removes sections", async () => {
    const user = userEvent.setup();
    render(<Panel />);
    await user.click(screen.getByRole("button", { name: "Add section" }));
    expect(current().form).toEqual(["A", "A", "B", "A", "C"]);
    expect(current().sections.C?.bars).toHaveLength(4);

    const b = screen.getByRole("listitem", { name: "Section B" });
    expect(b).toHaveTextContent("1 bar");
    const key = within(b).getByRole("textbox", { name: "Key" });
    await user.clear(key);
    await user.type(key, "C{Enter}");
    expect(within(b).getByRole("alert")).toHaveTextContent("already a section C");
    await user.clear(key);
    await user.type(key, "Br{Enter}");
    expect(current().form).toEqual(["A", "A", "Br", "A", "C"]);

    await user.click(screen.getByRole("button", { name: "Remove section C" }));
    expect(current().form).toEqual(["A", "A", "Br", "A"]);
    expect(Object.keys(current().sections)).toEqual(["A", "Br"]);
  });

  it("adds bars and endings", async () => {
    const user = userEvent.setup();
    render(<Panel />);
    const a = screen.getByRole("listitem", { name: "Section A" });
    expect(a).toHaveTextContent("played 3×");
    await user.click(within(a).getByRole("button", { name: "Add bar" }));
    await user.click(within(a).getByRole("button", { name: "Add ending" }));
    await user.click(within(a).getByRole("button", { name: "Add ending" }));
    expect(current().sections.A?.bars).toHaveLength(3);
    expect(current().sections.A?.endings).toHaveLength(2);
    await user.click(screen.getByRole("button", { name: "Remove ending 1 of A" }));
    expect(current().sections.A?.endings).toHaveLength(1);
    expect(useDocument.getState().past.map((e) => e.label)).toEqual([
      "Add bar",
      "Add ending",
      "Add ending",
      "Remove ending",
    ]);
  });
});

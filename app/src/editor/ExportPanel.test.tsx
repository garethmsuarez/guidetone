import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Export, Song } from "../model";
import { onCommand, resetTauri, tauri } from "../test/tauri";
import { ExportPanel } from "./ExportPanel";

vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("../test/tauri")).tauri.invoke,
}));

const SONG: Song = {
  schema_version: 1,
  id: "s",
  meta: { title: "Odd", composer: "", key: "C", style: "", time_signature: "4/4", tags: [] },
  form: ["A"],
  sections: { A: { label: "A", bars: [], endings: [] } },
  voicing_overrides: {},
};

const EXPORTED: Export = {
  text: "irealb://Odd%3D",
  notes: [
    { bar: null, message: "iReal Pro has no 11/8 time signature." },
    { bar: { section: "A", ending: null, index: 0 }, message: "No way to write “b5”." },
  ],
};

describe("ExportPanel", () => {
  beforeEach(() => {
    resetTauri();
    onCommand("export_song", (args) =>
      args?.format === "chordpro" ? { text: "{title: Odd}\n", notes: [] } : EXPORTED,
    );
  });

  it("shows the song's link and what iReal can't hold, and copies the link", async () => {
    const user = userEvent.setup();
    const writeText = vi.spyOn(navigator.clipboard, "writeText");
    const onClose = vi.fn();
    render(<ExportPanel song={SONG} onClose={onClose} />);

    expect(await screen.findByRole("textbox", { name: "iReal Pro link" })).toHaveValue(
      "irealb://Odd%3D",
    );
    expect(tauri.invoke).toHaveBeenCalledWith(
      "export_song",
      { song: SONG, format: "ireal" },
      undefined,
    );
    const notes = screen.getByRole("list", { name: "Not exported exactly" });
    expect(notes).toHaveTextContent("iReal Pro has no 11/8 time signature.");
    expect(notes).toHaveTextContent("Bar 1 of A: No way to write “b5”.");

    await user.click(screen.getByRole("button", { name: "Copy link" }));
    expect(writeText).toHaveBeenCalledWith("irealb://Odd%3D");
    expect(await screen.findByText("Copied.")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Close" }));
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("switches to ChordPro and saves a file", async () => {
    onCommand("save_export", () => "/home/me/Odd.cho");
    const user = userEvent.setup();
    render(<ExportPanel song={SONG} onClose={vi.fn()} />);
    await screen.findByRole("textbox", { name: "iReal Pro link" });
    await user.selectOptions(screen.getByRole("combobox", { name: "Format" }), "chordpro");
    expect(await screen.findByRole("textbox", { name: "ChordPro text" })).toHaveValue(
      "{title: Odd}\n",
    );
    expect(screen.queryByRole("list", { name: "Not exported exactly" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Save…" }));
    expect(tauri.invoke).toHaveBeenCalledWith(
      "save_export",
      { song: SONG, format: "chordpro" },
      undefined,
    );
    expect(await screen.findByText("Saved /home/me/Odd.cho.")).toBeInTheDocument();
  });

  it("says so when the clipboard refuses", async () => {
    const user = userEvent.setup();
    vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(new Error("denied"));
    render(<ExportPanel song={SONG} onClose={vi.fn()} />);
    await user.click(await screen.findByRole("button", { name: "Copy link" }));
    expect(await screen.findByText(/Couldn’t copy/)).toBeInTheDocument();
  });
});

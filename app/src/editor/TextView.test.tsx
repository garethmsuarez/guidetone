import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { saveCurrent } from "../document/actions";
import { useDocument } from "../document/store";
import type { Song } from "../model";
import { onCommand, resetTauri, tauri } from "../test/tauri";
import { TextView } from "./TextView";

vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("../test/tauri")).tauri.invoke,
}));

const song: Song = {
  schema_version: 1,
  id: "s",
  meta: { title: "Old", composer: "", key: "", style: "", time_signature: "4/4", tags: [] },
  form: [],
  sections: {},
  voicing_overrides: {},
};

/** A toy text format: only the title, and a line with "!!" fails to read. */
function fakeTextCommands() {
  onCommand("song_to_text", (args) => `title: ${(args?.song as Song).meta.title}\n`);
  onCommand("song_from_text", (args) => {
    const base = args?.song as Song;
    const lines = (args?.text as string).split("\n");
    const bad = lines.findIndex((l) => l.includes("!!"));
    if (bad !== -1) return { status: "error", line: bad + 1, message: "can't read this" };
    const title =
      lines
        .find((l) => l.startsWith("title:"))
        ?.slice(6)
        .trim() ?? "";
    return { status: "ok", song: { ...base, meta: { ...base.meta, title } } };
  });
}

function OpenText() {
  const doc = useDocument((s) => s.doc);
  return doc ? <TextView song={doc.song} /> : null;
}

const title = () => useDocument.getState().doc?.song.meta.title;

describe("TextView", () => {
  beforeEach(() => {
    resetTauri();
    fakeTextCommands();
    act(() => {
      useDocument.getState().open("/lib/s.jchart", song);
    });
  });

  it("applies typed text after a pause, as one undo step per focus", async () => {
    const user = userEvent.setup();
    render(<OpenText />);
    const box = screen.getByRole("textbox", { name: "Chart text" });
    await vi.waitFor(() => {
      expect(box).toHaveValue("title: Old\n");
    });

    await user.clear(box);
    await user.type(box, "title: Ne");
    await vi.waitFor(() => {
      expect(title()).toBe("Ne");
    });
    await user.type(box, "w");
    await vi.waitFor(() => {
      expect(title()).toBe("New");
    });
    expect(useDocument.getState().past.map((e) => e.label)).toEqual(["Edit as text"]);
    expect(box).toHaveValue("title: New"); // what was typed, not reprinted

    // Undo changes the song from outside: the text is printed again.
    act(() => {
      useDocument.getState().undo();
    });
    await vi.waitFor(() => {
      expect(box).toHaveValue("title: Old\n");
    });
  });

  it("shows where text doesn't read, and keeps the last good song", async () => {
    const user = userEvent.setup();
    render(<OpenText />);
    const box = screen.getByRole("textbox", { name: "Chart text" });
    await vi.waitFor(() => {
      expect(box).toBeEnabled();
    });
    await user.type(box, "| !! |");
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Line 2: can't read this");
    expect(box).toHaveAttribute("aria-invalid", "true");
    expect(title()).toBe("Old");
    expect(useDocument.getState().past).toEqual([]);

    await user.click(screen.getByRole("button", { name: "Line 2" }));
    expect(box).toHaveFocus();
    expect([
      (box as HTMLTextAreaElement).selectionStart,
      (box as HTMLTextAreaElement).selectionEnd,
    ]).toEqual([11, 17]);
  });

  it("applies text still waiting for its pause before saving", async () => {
    const user = userEvent.setup();
    onCommand("save_song", () => []);
    render(<OpenText />);
    const box = screen.getByRole("textbox", { name: "Chart text" });
    await vi.waitFor(() => {
      expect(box).toBeEnabled();
    });
    await user.clear(box);
    await user.type(box, "title: Saved");
    // No pause: save straight away.
    const outcome = await saveCurrent();
    expect(outcome.status).toBe("ok");
    const call = tauri.invoke.mock.calls.find(([cmd]) => cmd === "save_song");
    expect((call?.[1]?.song as Song | undefined)?.meta.title).toBe("Saved");
  });
});

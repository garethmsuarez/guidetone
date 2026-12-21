import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Import, Song } from "../model";
import { failCommand, onCommand, resetTauri, tauri } from "../test/tauri";
import { ImportDialog } from "./ImportDialog";

vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("../test/tauri")).tauri.invoke,
}));

function song(title: string, key: string): Song {
  return {
    schema_version: 1,
    id: `id-${title}`,
    meta: { title, composer: "Joseph Kosma", key, style: "Swing", time_signature: "4/4", tags: [] },
    form: ["A"],
    sections: { A: { label: "A", bars: [], endings: [] } },
    voicing_overrides: {},
  };
}

const FOUND: Import = {
  collection: "Jazz Standards",
  songs: [
    { song: song("Autumn Leaves", "G minor"), notes: [] },
    {
      song: song("Blue Tuesday", "F major"),
      notes: [
        { bar: null, message: "Segno and coda signs aren’t imported." },
        {
          bar: { section: "A", ending: 1, index: 2 },
          message: "Can’t read “C7susadd3”: bad",
        },
      ],
    },
    { song: song("Two Roads", "C major"), notes: [] },
  ],
  failed: [{ title: "Broken Tune", message: "no chart found" }],
};

function setup(existing: string[] = []) {
  const onClose = vi.fn();
  const onImported = vi.fn();
  render(
    <ImportDialog existingTitles={new Set(existing)} onClose={onClose} onImported={onImported} />,
  );
  return { onClose, onImported, user: userEvent.setup() };
}

async function pasteLink(user: ReturnType<typeof userEvent.setup>) {
  await user.type(screen.getByRole("textbox", { name: "Link or ChordPro text" }), "irealb://x");
  await user.click(screen.getByRole("button", { name: "Read" }));
}

describe("ImportDialog", () => {
  beforeEach(() => {
    resetTauri();
    onCommand("preview_import", () => FOUND);
    onCommand("import_songs", (args) =>
      (args?.songs as Song[]).map((s) => ({
        title: s.meta.title,
        path: `/lib/jazz-standards/${s.id}.jchart`,
        error: null,
      })),
    );
  });

  it("previews a pasted link with each song's report, then imports the chosen songs", async () => {
    const { user, onImported } = setup(["two roads"]);
    await pasteLink(user);
    expect(tauri.invoke).toHaveBeenCalledWith("preview_import", { text: "irealb://x" }, undefined);

    expect(await screen.findByRole("heading", { name: "Jazz Standards" })).toBeInTheDocument();
    expect(screen.getByText("3 songs, 1 couldn’t be read")).toBeInTheDocument();
    const list = screen.getByRole("list", { name: "Songs to import" });
    const box = (name: RegExp) => within(list).getByRole("checkbox", { name });
    expect(box(/Autumn Leaves/)).toBeChecked();
    // Already in the library: unticked, and said so.
    expect(box(/Two Roads/)).not.toBeChecked();
    expect(within(list).getByText(/already in your library/)).toBeInTheDocument();
    expect(within(list).getByText("Joseph Kosma · G minor · Swing")).toBeInTheDocument();
    // The report: song-level notes as they are, bar notes with their bar.
    await user.click(within(list).getByText("2 notes"));
    expect(within(list).getByText("Segno and coda signs aren’t imported.")).toBeVisible();
    expect(
      within(list).getByText("Bar 3 of A, ending 2: Can’t read “C7susadd3”: bad"),
    ).toBeVisible();
    expect(
      within(screen.getByRole("region", { name: "Couldn’t read" })).getByText(
        "Broken Tune: no chart found",
      ),
    ).toBeInTheDocument();

    expect(screen.getByRole("textbox", { name: "Save into folder" })).toHaveValue("Jazz Standards");
    await user.click(screen.getByRole("button", { name: "Import 2 songs" }));
    expect(tauri.invoke).toHaveBeenCalledWith(
      "import_songs",
      {
        songs: [FOUND.songs[0]?.song, FOUND.songs[1]?.song],
        folder: "Jazz Standards",
      },
      undefined,
    );
    expect(await screen.findByText("Imported 2 songs into “Jazz Standards”.")).toBeInTheDocument();
    expect(onImported).toHaveBeenCalledOnce();
    expect(screen.getByRole("button", { name: "Done" })).toBeInTheDocument();
  });

  it("imports into the library folder itself when the folder is cleared", async () => {
    const { user } = setup();
    await pasteLink(user);
    await user.clear(await screen.findByRole("textbox", { name: "Save into folder" }));
    await user.click(screen.getByRole("button", { name: "Select none" }));
    expect(screen.getByRole("button", { name: "Import 0 songs" })).toBeDisabled();
    await user.click(
      within(screen.getByRole("list", { name: "Songs to import" })).getByRole("checkbox", {
        name: /Two Roads/,
      }),
    );
    await user.click(screen.getByRole("button", { name: "Import 1 song" }));
    expect(tauri.invoke).toHaveBeenCalledWith(
      "import_songs",
      { songs: [FOUND.songs[2]?.song], folder: null },
      undefined,
    );
    expect(await screen.findByText("Imported 1 song.")).toBeInTheDocument();
  });

  it("reads a chosen file", async () => {
    onCommand("read_import_file", () => ({ name: "standards.html", text: "<html>…" }));
    onCommand("preview_import", () => ({ ...FOUND, collection: null }));
    const { user } = setup();
    await user.click(screen.getByRole("button", { name: "Choose file…" }));
    expect(tauri.invoke).toHaveBeenCalledWith("preview_import", { text: "<html>…" }, undefined);
    // No playlist name: titled by the file, saved into the library folder.
    expect(await screen.findByRole("heading", { name: "standards.html" })).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Save into folder" })).toHaveValue("");
  });

  it("says why a link couldn't be read", async () => {
    failCommand("preview_import", { kind: "failed", message: "not a format Guidetone can import" });
    const { user, onClose } = setup();
    await pasteLink(user);
    expect(await screen.findByRole("alert")).toHaveTextContent("not a format Guidetone can import");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onClose).toHaveBeenCalledOnce();
  });
});

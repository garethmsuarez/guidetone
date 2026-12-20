import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useDocument } from "./document/store";
import type { PingResponse } from "./generated/bindings";
import type { Facets, Song, SongSummary } from "./model";
import { onCommand, resetTauri, tauri } from "./test/tauri";
import App from "./App";

vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("./test/tauri")).tauri.invoke,
}));
vi.mock("@tauri-apps/api/event", async () => ({
  listen: (await import("./test/tauri")).tauri.listen,
}));
vi.mock("@tauri-apps/api/window", async () => (await import("./test/tauri")).windowModule);
vi.mock("./document/prompts", () => ({
  askSaveChanges: vi.fn(() => Promise.resolve("discard")),
  confirmDelete: vi.fn(() => Promise.resolve(true)),
}));

const versions: PingResponse = {
  app: "0.1.0",
  theory_core: "0.2.0",
  chart_model: "0.3.0",
  chart_io: "0.4.0",
  library: "0.5.0",
};

const summary: SongSummary = {
  path: "/charts/tuesday-blues.jchart",
  song_id: "s1",
  title: "Tuesday Blues",
  composer: "",
  key: "F major",
  style: "Medium Swing",
  tempo: 132,
  time_signature: "4/4",
  tags: ["blues"],
  error: null,
};
const facets: Facets = { keys: ["F major"], styles: ["Medium Swing"], tags: ["blues"] };
const song: Song = {
  schema_version: 1,
  id: "s1",
  meta: {
    title: "Tuesday Blues",
    composer: "",
    key: "F major",
    style: "Medium Swing",
    tempo: 132,
    time_signature: "4/4",
    tags: ["blues"],
  },
  form: ["A"],
  sections: {
    A: {
      label: "Chorus",
      bars: [{ chords: [{ id: "aaaaaaaa", symbol: "F7", beats: 4 }] }],
      endings: [],
    },
  },
  voicing_overrides: {},
};

describe("App", () => {
  beforeEach(() => {
    resetTauri();
    useDocument.getState().close();
    onCommand("ping", () => versions);
    onCommand("list_songs", () => [summary]);
    onCommand("library_facets", () => facets);
    onCommand("list_setlists", () => []);
    onCommand("load_song", () => song);
    onCommand("save_song", () => []);
    onCommand("parse_chords", (args) =>
      (args?.symbols as string[]).map(() => ({
        status: "error",
        message: "unparsed",
        position: 0,
      })),
    );
  });

  it("asks for a folder, then shows the library", async () => {
    onCommand("current_library", () => null);
    onCommand("choose_library_folder", () => ({ root: "/charts" }));
    render(<App />);

    expect(await screen.findByText(/choose the folder/i)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Choose folder…" }));

    const library = await screen.findByRole("complementary", { name: "Library" });
    expect(await within(library).findByText("Tuesday Blues")).toBeInTheDocument();
    expect(screen.getByText(/open a song from the library/i)).toBeInTheDocument();
  });

  it("opens, edits, undoes and saves a song", async () => {
    onCommand("current_library", () => ({ root: "/charts" }));
    render(<App />);

    await userEvent.click(await screen.findByRole("button", { name: /Tuesday Blues/ }));
    const title = await screen.findByRole("textbox", { name: "Title" });
    expect(screen.queryByRole("status", { name: "Unsaved changes" })).not.toBeInTheDocument();

    await userEvent.type(title, " No. 2");
    expect(screen.getByRole("heading", { name: /Tuesday Blues No. 2/ })).toBeInTheDocument();
    expect(screen.getByRole("status", { name: "Unsaved changes" })).toBeInTheDocument();

    // Typing was one undo step.
    await userEvent.click(screen.getByRole("button", { name: "Undo" }));
    expect(screen.getByRole("textbox", { name: "Title" })).toHaveValue("Tuesday Blues");
    expect(screen.queryByRole("status", { name: "Unsaved changes" })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Redo" }));

    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    await vi.waitFor(() => {
      expect(screen.queryByRole("status", { name: "Unsaved changes" })).not.toBeInTheDocument();
    });
    const saved = tauri.invoke.mock.calls.find(([cmd]) => cmd === "save_song");
    expect(saved?.[1]).toMatchObject({
      path: "/charts/tuesday-blues.jchart",
      song: { meta: { title: "Tuesday Blues No. 2" } },
    });
  });

  it("undoes with Ctrl+Z outside text fields and saves with Ctrl+S", async () => {
    onCommand("current_library", () => ({ root: "/charts" }));
    render(<App />);
    await userEvent.click(await screen.findByRole("button", { name: /Tuesday Blues/ }));
    await userEvent.type(await screen.findByRole("textbox", { name: "Composer" }), "Me");
    await userEvent.click(document.body);

    await userEvent.keyboard("{Control>}z{/Control}");
    expect(screen.getByRole("textbox", { name: "Composer" })).toHaveValue("");
    await userEvent.keyboard("{Control>}{Shift>}z{/Shift}{/Control}");
    expect(screen.getByRole("textbox", { name: "Composer" })).toHaveValue("Me");

    await userEvent.keyboard("{Control>}s{/Control}");
    await vi.waitFor(() => {
      expect(tauri.invoke).toHaveBeenCalledWith("save_song", expect.anything(), undefined);
    });
  });

  it("shows the version of every crate under About", async () => {
    onCommand("current_library", () => null);
    render(<App />);

    const table = await screen.findByRole("table", { name: "Crate versions", hidden: true });
    expect(table).toHaveTextContent("guidetone-theory-core0.2.0");
    expect(table).toHaveTextContent("guidetone-library0.5.0");
  });

  it("shows an error when the core is unreachable", async () => {
    tauri.handlers.clear();
    render(<App />);

    const alerts = await screen.findAllByRole("alert", { hidden: true });
    expect(alerts.some((a) => a.textContent.includes("no mock for command"))).toBe(true);
  });
});

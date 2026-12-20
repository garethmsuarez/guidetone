import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CommandError, Facets, SetlistFile, SongSummary } from "../model";
import { failCommand, fireEvent, onCommand, resetTauri, tauri } from "../test/tauri";
import { LibrarySidebar } from "./LibrarySidebar";

vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("../test/tauri")).tauri.invoke,
}));
vi.mock("@tauri-apps/api/event", async () => ({
  listen: (await import("../test/tauri")).tauri.listen,
}));

function summary(title: string, key: string, tags: string[] = []): SongSummary {
  return {
    path: `/charts/${title.toLowerCase().replace(/ /g, "-")}.jchart`,
    song_id: `id-${title}`,
    title,
    composer: "",
    key,
    style: "",
    tempo: null,
    time_signature: "4/4",
    tags,
    error: null,
  };
}

const facets: Facets = { keys: ["D minor", "F major"], styles: [], tags: ["blues", "waltz"] };

const props = {
  root: "/charts",
  currentPath: null,
  refreshKey: 0,
  onOpen: vi.fn(),
  onCreate: vi.fn(),
  onChangeFolder: vi.fn(),
};

function songNames() {
  const list = screen.getByRole("list", { name: "Songs" });
  return within(list)
    .getAllByRole("button")
    .map((b) => b.textContent);
}

describe("LibrarySidebar", () => {
  beforeEach(() => {
    resetTauri();
    vi.clearAllMocks();
    onCommand("library_facets", () => facets);
    onCommand("list_setlists", () => []);
  });

  it("lists songs, including files that couldn't be read, and opens on click", async () => {
    onCommand("list_songs", () => [
      summary("Lantern Waltz", "D minor"),
      { ...summary("", ""), path: "/charts/broken.jchart", error: "not valid JSON" },
    ]);
    render(<LibrarySidebar {...props} />);

    await screen.findByRole("list", { name: "Songs" });
    expect(songNames()).toEqual(["Lantern WaltzD minor", "broken.jchartcan’t read"]);
    await userEvent.click(screen.getByRole("button", { name: /Lantern Waltz/ }));
    expect(props.onOpen).toHaveBeenCalledWith("/charts/lantern-waltz.jchart");
  });

  it("passes the search text and filters to list_songs", async () => {
    onCommand("list_songs", () => [summary("Tuesday Blues", "F major", ["blues"])]);
    render(<LibrarySidebar {...props} />);
    await screen.findByRole("list", { name: "Songs" });

    await userEvent.type(screen.getByRole("searchbox", { name: "Search songs" }), "tue");
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Key" }), "F major");
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Tag" }), "blues");

    const calls = tauri.invoke.mock.calls.filter(([cmd]) => cmd === "list_songs");
    expect(calls.at(-1)).toEqual([
      "list_songs",
      { query: "tue", filters: { key: "F major", tags: ["blues"] } },
      undefined,
    ]);
  });

  it("re-queries when the folder changes on disk", async () => {
    let title = "Quick Changes";
    onCommand("list_songs", () => [summary(title, "Bb major")]);
    render(<LibrarySidebar {...props} />);
    await screen.findByText("Quick Changes");

    title = "Quicker Changes";
    fireEvent("library-changed", { root: "/charts" });

    expect(await screen.findByText("Quicker Changes")).toBeInTheDocument();
  });

  it("shows setlists with their songs, in order, and flags missing ones", async () => {
    const songs = [summary("Alpha", ""), summary("Beta", "")];
    onCommand("list_songs", () => songs);
    const setlist: SetlistFile = {
      path: "/charts/friday.jset",
      error: null,
      setlist: {
        schema_version: 1,
        id: "s",
        name: "Friday",
        songs: [{ song_id: "id-Beta" }, { song_id: "gone" }, { song_id: "id-Alpha" }],
      },
    };
    onCommand("list_setlists", () => [setlist]);
    render(<LibrarySidebar {...props} />);

    const section = await screen.findByRole("region", { name: "Setlists" });
    await userEvent.click(within(section).getByText("Friday"));
    const items = within(section)
      .getAllByRole("listitem")
      .map((li) => li.textContent);
    expect(items).toEqual(["Beta", "(song not in library)", "Alpha"]);
    await userEvent.click(within(section).getByRole("button", { name: "Beta" }));
    expect(props.onOpen).toHaveBeenCalledWith("/charts/beta.jchart");
  });

  it("creates a song from a title", async () => {
    onCommand("list_songs", () => []);
    render(<LibrarySidebar {...props} />);
    await userEvent.click(screen.getByRole("button", { name: "New song" }));
    await userEvent.type(
      screen.getByRole("textbox", { name: "New song title" }),
      "Blue Note{Enter}",
    );
    expect(props.onCreate).toHaveBeenCalledWith("Blue Note");
    expect(screen.getByRole("button", { name: "New song" })).toBeInTheDocument();
  });

  it("shows command errors", async () => {
    const error: CommandError = { kind: "failed", message: "index is locked" };
    failCommand("list_songs", error);
    render(<LibrarySidebar {...props} />);

    expect(await screen.findByRole("alert")).toHaveTextContent("index is locked");
  });
});

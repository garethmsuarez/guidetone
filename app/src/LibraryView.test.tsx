import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { LibraryView } from "./LibraryView";
import type { CommandError, Facets, SongSummary } from "./model";
import { failCommand, fireEvent, onCommand, resetTauri, tauri } from "./test/tauri";

vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("./test/tauri")).tauri.invoke,
}));
vi.mock("@tauri-apps/api/event", async () => ({
  listen: (await import("./test/tauri")).tauri.listen,
}));

function summary(title: string, key: string, tags: string[]): SongSummary {
  return {
    path: `/charts/${title.toLowerCase().replace(/ /g, "-")}.jchart`,
    song_id: title,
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

function rows() {
  const table = screen.getByRole("table", { name: "Song list" });
  return within(table)
    .getAllByRole("row")
    .slice(1)
    .map((r) => r.textContent);
}

describe("LibraryView", () => {
  beforeEach(() => {
    resetTauri();
    onCommand("library_facets", () => facets);
  });

  it("lists songs, including files that couldn't be read", async () => {
    onCommand("list_songs", () => [
      summary("Lantern Waltz", "D minor", ["waltz"]),
      { ...summary("", "", []), path: "/charts/broken.jchart", error: "not valid JSON" },
    ]);
    render(<LibraryView root="/charts" />);

    await screen.findByRole("table", { name: "Song list" });
    expect(rows()).toEqual([
      "Lantern WaltzD minorwaltz",
      "broken.jchartCan’t read this file: not valid JSON",
    ]);
  });

  it("passes the search text and filters to list_songs", async () => {
    onCommand("list_songs", () => [summary("Tuesday Blues", "F major", ["blues"])]);
    render(<LibraryView root="/charts" />);
    await screen.findByRole("table", { name: "Song list" });

    await userEvent.type(screen.getByRole("searchbox", { name: "Search songs" }), "tue");
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Key" }), "F major");
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Tag" }), "blues");

    const listCalls = tauri.invoke.mock.calls.filter(([cmd]) => cmd === "list_songs");
    expect(listCalls.at(-1)).toEqual([
      "list_songs",
      { query: "tue", filters: { key: "F major", tags: ["blues"] } },
      undefined,
    ]);
  });

  it("re-queries when the folder changes on disk", async () => {
    let title = "Quick Changes";
    onCommand("list_songs", () => [summary(title, "Bb major", [])]);
    render(<LibraryView root="/charts" />);
    await screen.findByText("Quick Changes");

    title = "Quicker Changes";
    fireEvent("library-changed", { root: "/charts" });

    expect(await screen.findByText("Quicker Changes")).toBeInTheDocument();
  });

  it("shows command errors", async () => {
    const error: CommandError = { kind: "failed", message: "index is locked" };
    failCommand("list_songs", error);
    render(<LibraryView root="/charts" />);

    expect(await screen.findByRole("alert")).toHaveTextContent("index is locked");
  });
});

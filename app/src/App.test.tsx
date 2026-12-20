import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { PingResponse } from "./generated/bindings";
import type { Facets, SongSummary } from "./model";
import { onCommand, resetTauri, tauri } from "./test/tauri";
import App from "./App";

vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("./test/tauri")).tauri.invoke,
}));
vi.mock("@tauri-apps/api/event", async () => ({
  listen: (await import("./test/tauri")).tauri.listen,
}));

const versions: PingResponse = {
  app: "0.1.0",
  theory_core: "0.2.0",
  chart_model: "0.3.0",
  chart_io: "0.4.0",
  library: "0.5.0",
};

const song: SongSummary = {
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

describe("App", () => {
  beforeEach(() => {
    resetTauri();
    onCommand("ping", () => versions);
    onCommand("list_songs", () => [song]);
    onCommand("library_facets", () => facets);
  });

  it("asks for a folder, then lists its songs", async () => {
    onCommand("current_library", () => null);
    onCommand("choose_library_folder", () => ({ root: "/charts" }));
    render(<App />);

    expect(await screen.findByText(/choose the folder/i)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Choose folder…" }));

    const table = await screen.findByRole("table", { name: "Song list" });
    expect(within(table).getByText("Tuesday Blues")).toBeInTheDocument();
    expect(screen.getByText("/charts")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Change folder…" })).toBeInTheDocument();
  });

  it("keeps the current library when the folder dialog is cancelled", async () => {
    onCommand("current_library", () => ({ root: "/charts" }));
    onCommand("choose_library_folder", () => null);
    render(<App />);

    await screen.findByRole("table", { name: "Song list" });
    await userEvent.click(screen.getByRole("button", { name: "Change folder…" }));
    expect(screen.getByText("/charts")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("shows the version of every crate under About", async () => {
    onCommand("current_library", () => null);
    render(<App />);

    const table = await screen.findByRole("table", { name: "Crate versions", hidden: true });
    expect(table).toHaveTextContent("guidetone-theory-core0.2.0");
    expect(table).toHaveTextContent("guidetone-library0.5.0");
    expect(tauri.invoke).toHaveBeenCalledWith("ping", undefined, undefined);
  });

  it("shows an error when the core is unreachable", async () => {
    tauri.handlers.clear();
    render(<App />);

    const alerts = await screen.findAllByRole("alert", { hidden: true });
    expect(alerts.some((a) => a.textContent.includes("no mock for command"))).toBe(true);
  });
});

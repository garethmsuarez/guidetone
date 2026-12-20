import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Song } from "../model";
import { onCommand, failCommand, resetTauri, tauri } from "../test/tauri";
import { confirmLeave, createSong, deleteCurrent, openSong, saveCurrent } from "./actions";
import { askSaveChanges, confirmDelete } from "./prompts";
import { isDirty, useDocument } from "./store";

vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("../test/tauri")).tauri.invoke,
}));
vi.mock("./prompts", () => ({ askSaveChanges: vi.fn(), confirmDelete: vi.fn() }));

function song(title: string): Song {
  return {
    schema_version: 1,
    id: title,
    meta: {
      title,
      composer: "",
      key: "",
      style: "",
      time_signature: "4/4",
      tags: [],
    },
    form: [],
    sections: {},
    voicing_overrides: {},
  };
}

const store = () => useDocument.getState();
const rename = (title: string) => {
  store().edit("Rename", (s) => {
    s.meta.title = title;
  });
};

describe("document actions", () => {
  beforeEach(() => {
    resetTauri();
    store().close();
    vi.mocked(askSaveChanges).mockReset();
    vi.mocked(confirmDelete).mockReset();
    onCommand("load_song", (args) => song(String(args?.path)));
    onCommand("save_song", () => []);
  });

  it("opens a song", async () => {
    expect(await openSong("/a.jchart")).toEqual({ status: "ok", warnings: [] });
    expect(store().doc).toMatchObject({ path: "/a.jchart", song: { id: "/a.jchart" } });
  });

  it("saves and marks the document clean", async () => {
    await openSong("/a.jchart");
    rename("New");
    expect(await saveCurrent()).toEqual({ status: "ok", warnings: [] });
    expect(isDirty(store())).toBe(false);
    const call = tauri.invoke.mock.calls.find(([cmd]) => cmd === "save_song");
    expect(call?.[1]).toMatchObject({ path: "/a.jchart", song: { meta: { title: "New" } } });
  });

  it("reports a refused save with its issues and stays dirty", async () => {
    await openSong("/a.jchart");
    rename("New");
    const issues = [{ severity: "error" as const, path: "form[0]", message: "no section Z" }];
    failCommand("save_song", { kind: "invalid", message: "not saved", issues });
    expect(await saveCurrent()).toEqual({ status: "error", message: "not saved", issues });
    expect(isDirty(store())).toBe(true);
  });

  it("asks before leaving unsaved changes, and honours each answer", async () => {
    await openSong("/a.jchart");
    rename("Changed");

    vi.mocked(askSaveChanges).mockResolvedValue("cancel");
    expect(await openSong("/b.jchart")).toEqual({ status: "cancelled" });
    expect(store().doc?.path).toBe("/a.jchart");

    vi.mocked(askSaveChanges).mockResolvedValue("save");
    expect(await openSong("/b.jchart")).toMatchObject({ status: "ok" });
    expect(tauri.invoke).toHaveBeenCalledWith("save_song", expect.anything(), undefined);
    expect(store().doc?.path).toBe("/b.jchart");

    rename("Changed again");
    tauri.invoke.mockClear();
    vi.mocked(askSaveChanges).mockResolvedValue("discard");
    expect(await confirmLeave()).toBe(true);
    expect(tauri.invoke).not.toHaveBeenCalledWith("save_song", expect.anything(), undefined);
  });

  it("does not ask when nothing changed", async () => {
    await openSong("/a.jchart");
    expect(await confirmLeave()).toBe(true);
    expect(askSaveChanges).not.toHaveBeenCalled();
  });

  it("creates a song and opens it", async () => {
    onCommand("new_song", (args) => ({ path: "/new.jchart", song: song(String(args?.title)) }));
    await createSong("Fresh");
    expect(store().doc).toMatchObject({ path: "/new.jchart", song: { meta: { title: "Fresh" } } });
  });

  it("deletes only after confirmation", async () => {
    onCommand("delete_song", () => null);
    await openSong("/a.jchart");

    vi.mocked(confirmDelete).mockResolvedValue(false);
    expect(await deleteCurrent()).toEqual({ status: "cancelled" });
    expect(store().doc).not.toBeNull();

    vi.mocked(confirmDelete).mockResolvedValue(true);
    expect(await deleteCurrent()).toMatchObject({ status: "ok" });
    expect(tauri.invoke).toHaveBeenCalledWith("delete_song", { path: "/a.jchart" }, undefined);
    expect(store().doc).toBeNull();
  });
});

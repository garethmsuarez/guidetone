import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { PingResponse } from "./generated/bindings";
import App from "./App";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

describe("App", () => {
  beforeEach(() => {
    invoke.mockReset();
  });

  it("shows the version of every crate returned by ping", async () => {
    const versions: PingResponse = {
      app: "0.1.0",
      theory_core: "0.2.0",
      chart_model: "0.3.0",
      chart_io: "0.4.0",
      library: "0.5.0",
    };
    invoke.mockResolvedValue(versions);

    render(<App />);

    const table = await screen.findByRole("table", { name: "Crate versions" });
    expect(table).toHaveTextContent("guidetone-theory-core0.2.0");
    expect(table).toHaveTextContent("guidetone-library0.5.0");
    expect(invoke).toHaveBeenCalledWith("ping", undefined, undefined);
  });

  it("shows an error when the core is unreachable", async () => {
    invoke.mockRejectedValue(new Error("no backend"));

    render(<App />);

    expect(await screen.findByRole("alert")).toHaveTextContent("no backend");
  });
});

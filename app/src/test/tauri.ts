// Test doubles for the Tauri IPC layer: `invoke` answers by command name, and event
// listeners are captured so tests can fire events.
import { vi } from "vitest";

type Handler = (args: Record<string, unknown> | undefined) => unknown;

type Listener = (event: { payload: unknown }) => void;

const handlers = new Map<string, Handler>();
const failures = new Map<string, unknown>();
const listeners = new Map<string, Set<Listener>>();

// Use from a test file with:
//   vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("./test/tauri")).tauri.invoke }));
//   vi.mock("@tauri-apps/api/event", async () => ({ listen: (await import("./test/tauri")).tauri.listen }));
//   vi.mock("@tauri-apps/api/window", async () => (await import("./test/tauri")).windowModule);
export const tauri = {
  handlers,
  listeners,
  invoke: vi.fn((cmd: string, args?: Record<string, unknown>): Promise<unknown> => {
    if (failures.has(cmd)) {
      // Tauri rejects with the command's serialized error value, not an Error.
      return Promise.reject(failures.get(cmd) as Error);
    }
    const handler = handlers.get(cmd);
    if (!handler) return Promise.reject(new Error(`no mock for command ${cmd}`));
    try {
      return Promise.resolve(handler(args));
    } catch (err: unknown) {
      return Promise.reject(err as Error);
    }
  }),
  listen: vi.fn((name: string, cb: Listener): Promise<() => void> => {
    const set = listeners.get(name) ?? new Set<Listener>();
    set.add(cb);
    listeners.set(name, set);
    return Promise.resolve(() => {
      set.delete(cb);
    });
  }),
};

/** Answers `cmd` with `handler`. */
export function onCommand(cmd: string, handler: Handler) {
  failures.delete(cmd);
  handlers.set(cmd, handler);
}

/** Makes `cmd` fail with `error`, as a Rust command returning `Err(error)` does. */
export function failCommand(cmd: string, error: unknown) {
  handlers.delete(cmd);
  failures.set(cmd, error);
}

/** Delivers an event to every listener registered for `name`. */
export function fireEvent(name: string, payload: unknown) {
  for (const cb of tauri.listeners.get(name) ?? []) cb({ payload });
}

export function resetTauri() {
  failures.clear();
  tauri.handlers.clear();
  tauri.listeners.clear();
  tauri.invoke.mockClear();
  tauri.listen.mockClear();
}

/** Stand-in for `@tauri-apps/api/window`: closing is never requested in tests. */
export const windowModule = {
  getCurrentWindow: () => ({
    onCloseRequested: () => Promise.resolve(() => undefined),
  }),
};

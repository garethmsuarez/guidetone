// The open song as chart text. What you type is read by Rust and applied after a short
// pause (or on blur, save or leaving the song) whenever it reads correctly; each focus
// of the text box is one undo step. Rust keeps chord ids, voicing overrides and unknown
// fields wherever the new text still lines up with the song.
import type { Draft } from "immer";
import { useEffect, useRef, useState } from "react";
import { jsonEqual } from "../document/equal";
import { registerFlush } from "../document/pending";
import { useDocument } from "../document/store";
import { commands } from "../generated/bindings";
import { errorMessage, type Song } from "../model";

/** How long typing must pause before the text is applied. */
export const APPLY_DELAY_MS = 300;

/** Makes `draft` equal `song`, touching only the top-level fields that differ. */
function replaceSong(draft: Draft<Song>, song: Song) {
  const target = draft as unknown as Record<string, unknown>;
  const source = song as unknown as Record<string, unknown>;
  for (const key of Object.keys(target)) {
    // eslint-disable-next-line @typescript-eslint/no-dynamic-delete
    if (!(key in source)) delete target[key];
  }
  for (const [key, value] of Object.entries(source)) {
    if (!jsonEqual(target[key], value)) target[key] = value;
  }
}

/** Character offsets of line `line` (from 1) in `text`. */
function lineRange(text: string, line: number): [number, number] {
  let start = 0;
  for (let n = 1; n < line; n++) {
    const next = text.indexOf("\n", start);
    if (next === -1) return [text.length, text.length];
    start = next + 1;
  }
  const end = text.indexOf("\n", start);
  return [start, end === -1 ? text.length : end];
}

interface Problem {
  line: number;
  message: string;
}

export function TextView({ song }: { song: Song }) {
  const edit = useDocument((s) => s.edit);
  const [text, setText] = useState<string | null>(null);
  const [problem, setProblem] = useState<Problem | null>(null);
  const [unprintable, setUnprintable] = useState<string | null>(null);
  const box = useRef<HTMLTextAreaElement>(null);
  /** The song as our last apply left it: no need to print that one again. */
  const applied = useRef<Song | null>(null);
  /** Text typed but not applied yet. */
  const typed = useRef<string | null>(null);
  const group = useRef("text#0");
  const focusCount = useRef(0);

  // Print the song whenever it changes other than by our own typing: opening it, undo,
  // or edits elsewhere (metadata).
  useEffect(() => {
    if (song === applied.current) return;
    let stale = false;
    void commands.songToText(song).then((result) => {
      if (stale) return;
      if (result.status === "ok") {
        typed.current = null;
        setText(result.data);
        setProblem(null);
        setUnprintable(null);
      } else {
        setUnprintable(errorMessage(result.error));
      }
    });
    return () => {
      stale = true;
    };
  }, [song]);

  /** Reads the typed text and applies it to the song, if it reads. */
  async function apply(): Promise<void> {
    const pending = typed.current;
    const base = useDocument.getState().doc?.song;
    if (pending === null || !base) return;
    const result = await commands.songFromText(base, pending);
    if (typed.current !== pending) return; // typing went on: a later apply follows
    typed.current = null;
    if (result.status === "error") {
      setProblem({ line: result.line, message: result.message });
      return;
    }
    setProblem(null);
    if (!jsonEqual(result.song, base)) {
      edit(
        "Edit as text",
        (draft) => {
          replaceSong(draft, result.song);
        },
        group.current,
      );
    }
    applied.current = useDocument.getState().doc?.song ?? null;
  }

  const applyRef = useRef(apply);
  useEffect(() => {
    applyRef.current = apply;
  });

  // Apply after a pause in typing.
  useEffect(() => {
    if (text === null || typed.current === null) return;
    const timer = setTimeout(() => void applyRef.current(), APPLY_DELAY_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [text]);

  // Saving or leaving the song applies what is typed first.
  useEffect(() => registerFlush(() => applyRef.current()), []);

  if (unprintable !== null) {
    return (
      <section className="text-view" aria-label="Chart text">
        <p role="alert">This song can’t be shown as chart text: {unprintable}</p>
      </section>
    );
  }

  return (
    <section className="text-view" aria-label="Chart text">
      <textarea
        ref={box}
        aria-label="Chart text"
        aria-invalid={problem !== null}
        aria-describedby={problem ? "text-problem" : "text-help"}
        spellCheck={false}
        autoCapitalize="off"
        autoComplete="off"
        disabled={text === null}
        value={text ?? ""}
        rows={Math.max(12, (text ?? "").split("\n").length + 2)}
        onFocus={() => {
          focusCount.current += 1;
          group.current = `text#${String(focusCount.current)}`;
        }}
        onChange={(e) => {
          typed.current = e.target.value;
          setText(e.target.value);
        }}
        onBlur={() => void apply()}
      />
      {problem ? (
        <p id="text-problem" className="text-problem" role="alert">
          <button
            type="button"
            className="link"
            onClick={() => {
              const [start, end] = lineRange(text ?? "", problem.line);
              box.current?.focus();
              box.current?.setSelectionRange(start, end);
            }}
          >
            Line {problem.line}
          </button>
          : {problem.message}. The chart keeps the last version that read correctly.
        </p>
      ) : (
        <p id="text-help" className="hint">
          <code>| Cm7 F7 | Bbmaj7(3) Eb7(1) | % |</code> · sections as <code>[A]</code> or{" "}
          <code>[B: Bridge]</code> · endings as <code>1. |</code> · <code>#</code> comments are not
          kept.
        </p>
      )}
    </section>
  );
}

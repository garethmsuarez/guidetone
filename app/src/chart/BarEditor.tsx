// Typing one bar's chords in place, over the bar in the chart. The text follows the chart
// text format (`Cm7 F7`, `Cm7(3) F7(1)`, `%`), read by Rust so the rules can't drift.
import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import { describeBar, type BarRef } from "../barRef";
import { barAt, previousBar, setBarChords } from "../document/edits";
import { registerFlush } from "../document/pending";
import { useDocument } from "../document/store";
import { commands } from "../generated/bindings";
import type { BarChord, ParsedBar, Song } from "../model";
import { useParsedChords } from "./useParsedChords";

/** -1 / +1: go on to the previous / next bar; 0: stop editing. */
export type Move = -1 | 0 | 1;

interface Props {
  song: Song;
  at: BarRef;
  box: { x: number; y: number; width: number; height: number };
  /** Called when editing this bar ends; `keyboard` if a key ended it. */
  onClose: (at: BarRef, move: Move, keyboard: boolean) => void;
}

const HINT = "Cm7 F7 · Cm7(3) F7(1) · %";

function current(): Song | undefined {
  return useDocument.getState().doc?.song;
}

/** Mount with `key` set to the bar, so each bar gets a fresh editor. */
export function BarEditor({ song, at, box, onClose }: Props) {
  const time = song.meta.time_signature;
  const edit = useDocument((s) => s.edit);
  const [text, setText] = useState<string | null>(null);
  const [check, setCheck] = useState<{ text: string; result: ParsedBar } | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const closed = useRef(false);
  const messageId = useId();

  // The bar's chords as text, spelled by Rust (beats only when not an even split).
  useEffect(() => {
    let stale = false;
    const chords = (barAt(song, at)?.chords ?? []).map((c) => ({
      symbol: c.symbol,
      beats: c.beats,
    }));
    void commands.formatBar(chords, time).then((result) => {
      if (stale) return;
      setText(result.status === "ok" ? result.data : chords.map((c) => c.symbol).join(" "));
    });
    return () => {
      stale = true;
    };
    // Read once when the editor opens; it is keyed by bar.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const ready = text !== null;
  useEffect(() => {
    if (!ready) return;
    input.current?.focus();
    input.current?.select();
  }, [ready]);

  // Live check of what is typed.
  useEffect(() => {
    if (text === null) return;
    let stale = false;
    void commands.parseBar(text, time).then((result) => {
      if (!stale) setCheck({ text, result });
    });
    return () => {
      stale = true;
    };
  }, [text, time]);

  const result = text !== null && check?.text === text ? check.result : null;
  const cell = result?.status === "ok" ? result.cell : null;
  const symbols = cell?.kind === "chords" ? cell.chords.map((c) => c.symbol) : [];
  const parsed = useParsedChords(symbols);
  const unreadable = symbols.filter((s) => parsed.get(s)?.status === "error");

  let message: string | null = failure;
  let level: "error" | "warning" | "info" = "error";
  if (message === null && result?.status === "error") {
    message = result.message;
  } else if (message === null && unreadable.length > 0) {
    level = "warning";
    message = `Can’t read ${unreadable.map((s) => `“${s}”`).join(", ")}: kept as written`;
  } else if (message === null && cell?.kind === "repeat") {
    level = "info";
    message = "Repeats the previous bar";
  }

  /** Writes the typed bar into the song; false (with a message) if it can't. */
  async function commit(): Promise<boolean> {
    if (text === null) return true;
    const read = result ?? (await commands.parseBar(text, time));
    if (read.status === "error") {
      setFailure(read.message);
      return false;
    }
    let chords: BarChord[];
    if (read.cell.kind === "repeat") {
      const song = current();
      const previous = song && previousBar(song, at);
      if (!previous) {
        setFailure("There’s no bar before this one to repeat.");
        return false;
      }
      chords = previous.chords.map((c) => ({ symbol: c.symbol, beats: c.beats }));
    } else {
      chords = read.cell.chords;
    }
    edit("Edit bar", (draft) => {
      setBarChords(draft, at, chords);
    });
    return true;
  }

  // Saving or leaving the song first saves what is typed here (if it reads).
  const commitRef = useRef(commit);
  useEffect(() => {
    commitRef.current = commit;
  });
  useEffect(
    () =>
      registerFlush(async () => {
        await commitRef.current();
      }),
    [],
  );

  function finish(move: Move, keyboard: boolean) {
    void commit().then((ok) => {
      if (!ok) return;
      closed.current = true;
      onClose(at, move, keyboard);
    });
  }

  function onKeyDown(e: KeyboardEvent<HTMLInputElement>) {
    if (e.key === "Enter") {
      e.preventDefault();
      finish(1, true);
    } else if (e.key === "Tab") {
      e.preventDefault();
      finish(e.shiftKey ? -1 : 1, true);
    } else if (e.key === "Escape") {
      e.preventDefault();
      closed.current = true;
      onClose(at, 0, true);
    }
  }

  return (
    <foreignObject x={box.x} y={box.y} width={box.width} height={box.height + 44}>
      <div className="bar-editor">
        <input
          ref={input}
          aria-label={`Chords, ${describeBar(at)}`}
          aria-invalid={level === "error" && message !== null}
          aria-describedby={message ? messageId : undefined}
          className={message ? level : undefined}
          placeholder={HINT}
          spellCheck={false}
          autoComplete="off"
          autoCapitalize="off"
          disabled={!ready}
          value={text ?? ""}
          onChange={(e) => {
            setText(e.target.value);
            setFailure(null);
          }}
          onKeyDown={onKeyDown}
          onBlur={() => {
            if (!closed.current) finish(0, false);
          }}
        />
        {message && (
          <p
            id={messageId}
            className={`bar-message ${level}`}
            role={level === "error" ? "alert" : undefined}
          >
            {message}
          </p>
        )}
      </div>
    </foreignObject>
  );
}

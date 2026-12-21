// Suggest next chord: for an empty bar, chords that could follow the last chord before
// it, from what that chord does (Rust decides). Picking one fills the bar: one undo step.
import { useEffect, useState } from "react";
import type { BarRef } from "../barRef";
import { beatsPerBar } from "../chart/layout";
import { chordBefore, setBarChords } from "../document/edits";
import { useDocument } from "../document/store";
import { commands } from "../generated/bindings";
import type { NextChordView, Song } from "../model";

interface Props {
  song: Song;
  bar: BarRef;
}

type Answer = { kind: "ok"; chords: NextChordView[] } | { kind: "error"; message: string };

export function NextChords({ song, bar }: Props) {
  const edit = useDocument((s) => s.edit);
  const before = chordBefore(song, bar);
  const beforeId = before?.id;
  const [answer, setAnswer] = useState<Answer | null>(null);

  useEffect(() => {
    if (beforeId === undefined) return;
    let stale = false;
    commands
      .suggestNextChords(song, beforeId)
      .then((chords) => {
        if (!stale) setAnswer({ kind: "ok", chords });
      })
      .catch((err: unknown) => {
        if (!stale) setAnswer({ kind: "error", message: String(err) });
      });
    return () => {
      stale = true;
    };
  }, [song, beforeId]);

  if (!before) {
    return <p className="hint">Write a chord before this bar to get ideas for what comes next.</p>;
  }
  if (!answer) return <p className="hint">Looking for what comes next…</p>;
  if (answer.kind === "error") return <p className="voicing-error">{answer.message}</p>;

  const fill = (symbol: string) => {
    edit(`Add ${symbol}`, (d) => {
      setBarChords(d, bar, [{ symbol, beats: beatsPerBar(song.meta.time_signature) }]);
    });
  };
  return (
    <div className="suggestion-group" role="group" aria-label="Next chord">
      <h4>Next chord · after {before.symbol}</h4>
      <ul>
        {answer.chords.map((c) => (
          <li key={c.symbol}>
            <button
              type="button"
              className="suggestion-title next-chord"
              onClick={() => {
                fill(c.symbol);
              }}
            >
              <strong>{c.symbol}</strong> <span className="reason">{c.reason}</span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}

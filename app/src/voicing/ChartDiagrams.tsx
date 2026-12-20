// Diagrams for every chord, under the chart: each chord's pin, else the best voicing
// leading from the one before (Rust decides, in playing order). Click one to select its bar.
import { useEffect, useMemo, useState } from "react";
import { sameBar, type BarRef } from "../barRef";
import { chordBars } from "../document/edits";
import { commands } from "../generated/bindings";
import type { ChordDiagram, Song } from "../model";
import { ChordBox } from "./ChordBox";
import { InstrumentSwitch } from "./InstrumentSwitch";
import { Keyboard } from "./Keyboard";
import { useVoicingSettings, voicingSettings } from "./settings";

/** Waits this long after an edit before asking again (typing edits often). */
const DEBOUNCE_MS = 200;

interface Props {
  song: Song;
  selected: BarRef | null;
  onSelect: (bar: BarRef) => void;
}

export function ChartDiagrams({ song, selected, onSelect }: Props) {
  const instrument = useVoicingSettings((s) => s.instrument);
  const pianoRange = useVoicingSettings((s) => s.pianoRange);
  const capo = useVoicingSettings((s) => s.capo);
  const [diagrams, setDiagrams] = useState<ChordDiagram[] | null>(null);
  const [failed, setFailed] = useState<string | null>(null);

  useEffect(() => {
    let stale = false;
    const settings = voicingSettings({ instrument, pianoRange, capo });
    const timer = setTimeout(() => {
      commands
        .songDiagrams(song, settings)
        .then((result) => {
          if (stale) return;
          setDiagrams(result);
          setFailed(null);
        })
        .catch((err: unknown) => {
          if (!stale) setFailed(String(err));
        });
    }, DEBOUNCE_MS);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [song, instrument, pianoRange, capo]);

  const bars = useMemo(() => chordBars(song), [song]);
  const groups = useMemo(() => {
    // By section, in the order the sections are first played.
    const out = new Map<string, { diagram: ChordDiagram; bar: BarRef }[]>();
    for (const diagram of diagrams ?? []) {
      const bar = bars.get(diagram.chord_id);
      if (!bar) continue; // gone since the answer was made
      const group = out.get(bar.section) ?? [];
      group.push({ diagram, bar });
      out.set(bar.section, group);
    }
    return [...out];
  }, [diagrams, bars]);

  return (
    <section className="chart-diagrams" aria-label="Diagrams">
      <InstrumentSwitch />
      {failed && <p className="voicing-error">{failed}</p>}
      {diagrams === null && !failed && <p className="hint">Finding voicings…</p>}
      {groups.map(([section, items]) => (
        <div key={section} className="diagram-group">
          <h4>{song.sections[section]?.label ?? section}</h4>
          <div className="diagram-cards">
            {items.map(({ diagram, bar }) => (
              <DiagramCard
                key={diagram.chord_id}
                diagram={diagram}
                selected={sameBar(bar, selected)}
                onClick={() => {
                  onSelect(bar);
                }}
              />
            ))}
          </div>
        </div>
      ))}
    </section>
  );
}

function DiagramCard({
  diagram: { symbol, diagram },
  selected,
  onClick,
}: {
  diagram: ChordDiagram;
  selected: boolean;
  onClick: () => void;
}) {
  const pinned = (diagram.kind === "piano" || diagram.kind === "guitar") && diagram.pinned;
  const problems = diagram.kind === "piano" || diagram.kind === "guitar" ? diagram.problems : [];
  const status = problems.length > 0 ? "pin doesn’t fit" : pinned ? "pinned" : null;
  return (
    <button
      type="button"
      className={`diagram-card${selected ? " selected" : ""}${problems.length > 0 ? " misfit" : ""}`}
      aria-pressed={selected}
      aria-label={status ? `${symbol}, ${status}` : symbol}
      title={problems.length > 0 ? problems.join("; ") : undefined}
      onClick={onClick}
    >
      <span className="diagram-symbol">
        {symbol}
        {status && <span className="diagram-status"> · {status}</span>}
      </span>
      {diagram.kind === "piano" && (
        <Keyboard
          label={`Piano: ${symbol}, ${diagram.view.label}`}
          notes={diagram.view.notes}
          names={diagram.view.names}
          degrees={diagram.view.degrees}
          compact
        />
      )}
      {diagram.kind === "piano" && (
        <span className="diagram-caption">
          {diagram.view.names.join(" ")}
          <br />
          {diagram.view.degrees.join(" ")}
        </span>
      )}
      {diagram.kind === "guitar" && (
        <ChordBox
          label={`Guitar: ${symbol}, ${diagram.view.label}`}
          frets={diagram.view.frets}
          fingers={diagram.view.fingers}
          barre={diagram.view.barre}
          position={diagram.view.position}
          tuning={diagram.view.tuning}
          capo={diagram.view.capo}
          notes={diagram.view.notes}
          degrees={diagram.view.degrees}
        />
      )}
      {diagram.kind === "guitar" && <span className="diagram-caption">{diagram.view.label}</span>}
      {diagram.kind === "none" && <span className="hint">No voicing in range</span>}
      {diagram.kind === "error" && <span className="voicing-error">{diagram.message}</span>}
    </button>
  );
}

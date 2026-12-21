import type { Draft } from "immer";
import { useEffect, useMemo, useRef, useState } from "react";
import { barKey, describeBar, sameBar, type BarRef } from "../barRef";
import { barAt, barList, deleteBar, insertBar, moveBar } from "../document/edits";
import { useDocument } from "../document/store";
import type { Song } from "../model";
import { BarEditor, type Move } from "./BarEditor";
import { ChartSvg } from "./ChartSvg";
import { DEFAULT_OPTIONS, layoutChart } from "./layout";
import { ChartDiagrams } from "../voicing/ChartDiagrams";
import { useVoicingSettings } from "../voicing/settings";
import { useChartSettings } from "./settings";
import { useAnalysis } from "./useAnalysis";
import { useParsedChords } from "./useParsedChords";

function symbolsOf(song: Song): string[] {
  return Object.values(song.sections).flatMap((s) =>
    [...s.bars, ...s.endings.flatMap((e) => e.bars)].flatMap((b) => b.chords.map((c) => c.symbol)),
  );
}

interface Selection {
  bar: BarRef | null;
  editing: boolean;
}

const NONE: Selection = { bar: null, editing: false };

interface Props {
  song: Song;
  /** Told the selected bar whenever it changes (null: none). */
  onSelectBar?: (bar: BarRef | null) => void;
}

/** The open song as a lead-sheet chord chart; click a bar to type its chords. */
export function ChartView({ song, onSelectBar }: Props) {
  const majorSeventh = useChartSettings((s) => s.majorSeventh);
  const setMajorSeventh = useChartSettings((s) => s.setMajorSeventh);
  const showAnalysis = useChartSettings((s) => s.showAnalysis);
  const setShowAnalysis = useChartSettings((s) => s.setShowAnalysis);
  const overlay = useAnalysis(song, showAnalysis);
  const showDiagrams = useVoicingSettings((s) => s.showDiagrams);
  const setShowDiagrams = useVoicingSettings((s) => s.setShowDiagrams);
  const edit = useDocument((s) => s.edit);
  const symbols = useMemo(() => symbolsOf(song), [song]);
  const parsed = useParsedChords(symbols);
  const layout = useMemo(
    () => layoutChart(song, parsed, { ...DEFAULT_OPTIONS, majorSeventh }),
    [song, parsed, majorSeventh],
  );
  const bars = useMemo(
    () =>
      layout.items.filter(
        (item): item is Extract<typeof item, { kind: "bar" }> => item.kind === "bar",
      ),
    [layout],
  );

  const [selection, setSelection] = useState<Selection>(NONE);
  // A bar that is gone (deleted, or undone away) is not selected.
  const selected = selection.bar && barAt(song, selection.bar) ? selection.bar : null;
  const editing = selected !== null && selection.editing;
  const editingBox = editing ? bars.find((b) => sameBar(b.bar, selected)) : undefined;

  const selectedKey = selected ? barKey(selected) : null;
  useEffect(() => {
    onSelectBar?.(selected);
    // `selectedKey` stands for `selected` (a new object each render).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selectedKey, onSelectBar]);

  // After the keyboard ends editing, focus goes back to the bar.
  const refocus = useRef(false);
  const svgHost = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (editing || !selected || !refocus.current) return;
    refocus.current = false;
    svgHost.current
      ?.querySelector<SVGRectElement>(`[data-bar="${CSS.escape(barKey(selected))}"]`)
      ?.focus();
  }, [editing, selected]);

  function closeEditor(at: BarRef, move: Move, keyboard: boolean) {
    const index = bars.findIndex((b) => sameBar(b.bar, at));
    const next = move === 0 ? undefined : bars[index + move];
    if (!next) refocus.current = keyboard;
    setSelection((s) => {
      if (!sameBar(s.bar, at)) return s; // another bar was opened meanwhile
      return next ? { bar: next.bar, editing: true } : { bar: at, editing: false };
    });
  }

  /** Runs a structural bar edit as one undo step, then selects the bar it returns. */
  function structural(label: string, run: (draft: Draft<Song>) => BarRef | null | undefined) {
    let after: BarRef | null | undefined;
    edit(label, (draft) => {
      after = run(draft);
    });
    setSelection({ bar: after ?? null, editing: false });
  }

  const list = selected ? barList(song, selected) : undefined;

  return (
    <section className="chart-view" aria-label="Chart">
      <div className="chart-options">
        {selected && list ? (
          <div className="bar-tools" role="toolbar" aria-label="Selected bar">
            <span className="bar-name">{describeBar(selected)}</span>
            <button
              type="button"
              onClick={() => {
                setSelection({ bar: selected, editing: true });
              }}
            >
              Edit
            </button>
            <button
              type="button"
              onClick={() => {
                structural("Insert bar", (d) => insertBar(d, selected, "before"));
              }}
            >
              Insert before
            </button>
            <button
              type="button"
              onClick={() => {
                structural("Insert bar", (d) => insertBar(d, selected, "after"));
              }}
            >
              Insert after
            </button>
            <button
              type="button"
              aria-label="Move bar left"
              disabled={selected.index === 0}
              onClick={() => {
                structural("Move bar", (d) => moveBar(d, selected, -1));
              }}
            >
              ←
            </button>
            <button
              type="button"
              aria-label="Move bar right"
              disabled={selected.index === list.length - 1}
              onClick={() => {
                structural("Move bar", (d) => moveBar(d, selected, 1));
              }}
            >
              →
            </button>
            <button
              type="button"
              className="danger"
              onClick={() => {
                structural("Delete bar", (d) => {
                  deleteBar(d, selected);
                  const left = list.length - 1;
                  return left > 0
                    ? { ...selected, index: Math.min(selected.index, left - 1) }
                    : null;
                });
              }}
            >
              Delete bar
            </button>
            <button
              type="button"
              onClick={() => {
                setSelection(NONE);
              }}
            >
              Done
            </button>
          </div>
        ) : (
          <p className="hint">Click a bar to type its chords.</p>
        )}
        <div className="options">
          <label>
            Major seventh
            <select
              value={majorSeventh}
              onChange={(e) => {
                setMajorSeventh(e.target.value === "maj" ? "maj" : "triangle");
              }}
            >
              <option value="triangle">Δ7</option>
              <option value="maj">maj7</option>
            </select>
          </label>
          <label>
            <input
              type="checkbox"
              checked={showDiagrams}
              onChange={(e) => {
                setShowDiagrams(e.target.checked);
              }}
            />
            Diagrams
          </label>
          <label>
            <input
              type="checkbox"
              checked={showAnalysis}
              onChange={(e) => {
                setShowAnalysis(e.target.checked);
              }}
            />
            Analysis
          </label>
        </div>
      </div>
      <div ref={svgHost}>
        <ChartSvg
          layout={layout}
          title={song.meta.title || "Untitled"}
          selected={selected}
          overlay={overlay}
          onActivateBar={(bar) => {
            setSelection({ bar, editing: true });
          }}
        >
          {editingBox && (
            <BarEditor
              key={barKey(editingBox.bar)}
              song={song}
              at={editingBox.bar}
              box={editingBox}
              onClose={closeEditor}
            />
          )}
        </ChartSvg>
      </div>
      {showDiagrams && (
        <ChartDiagrams
          song={song}
          selected={selected}
          onSelect={(bar) => {
            setSelection({ bar, editing: false });
          }}
        />
      )}
    </section>
  );
}

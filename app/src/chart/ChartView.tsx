import { useMemo } from "react";
import type { Song } from "../model";
import { ChartSvg } from "./ChartSvg";
import { DEFAULT_OPTIONS, layoutChart } from "./layout";
import { useChartSettings } from "./settings";
import { useParsedChords } from "./useParsedChords";

function symbolsOf(song: Song): string[] {
  return Object.values(song.sections).flatMap((s) =>
    [...s.bars, ...s.endings.flatMap((e) => e.bars)].flatMap((b) => b.chords.map((c) => c.symbol)),
  );
}

/** The open song as a lead-sheet chord chart. */
export function ChartView({ song }: { song: Song }) {
  const majorSeventh = useChartSettings((s) => s.majorSeventh);
  const setMajorSeventh = useChartSettings((s) => s.setMajorSeventh);
  const symbols = useMemo(() => symbolsOf(song), [song]);
  const parsed = useParsedChords(symbols);
  const layout = useMemo(
    () => layoutChart(song, parsed, { ...DEFAULT_OPTIONS, majorSeventh }),
    [song, parsed, majorSeventh],
  );

  return (
    <section className="chart-view" aria-label="Chart">
      <div className="chart-options">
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
      </div>
      <ChartSvg layout={layout} title={song.meta.title || "Untitled"} />
    </section>
  );
}

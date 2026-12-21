import type { ReactNode } from "react";
import { barKey, describeBar, sameBar, type BarRef } from "../barRef";
import type { BarlineStyle, ChartLayout, LayoutItem } from "./layout";
import { RAISED_SCALE, RAISED_SHIFT, type Run } from "./typography";
import { chordPlace, functionWords, type Numeral } from "./useAnalysis";

/** Below the chord's baseline, inside the staff. */
const NUMERAL_DROP = 14;
const NUMERAL_SIZE = 11;

/** Chord text as tspans: raised runs smaller and shifted up, then back down. */
function ChordText({ runs, size }: { runs: Run[]; size: number }) {
  let shifted = false;
  return runs.map((run, i) => {
    const dy = run.raised === shifted ? 0 : run.raised ? -RAISED_SHIFT * size : RAISED_SHIFT * size;
    shifted = run.raised;
    return (
      <tspan key={i} dy={dy || undefined} fontSize={run.raised ? size * RAISED_SCALE : size}>
        {run.text}
      </tspan>
    );
  });
}

function Barline({
  x,
  y,
  height,
  style,
}: {
  x: number;
  y: number;
  height: number;
  style: BarlineStyle;
}) {
  const thin = (dx: number) => (
    <line x1={x + dx} x2={x + dx} y1={y} y2={y + height} className="thin" />
  );
  const thick = (dx: number) => (
    <line x1={x + dx} x2={x + dx} y1={y} y2={y + height} className="thick" />
  );
  const dots = (dx: number) => (
    <>
      <circle cx={x + dx} cy={y + height * 0.38} r={2.2} />
      <circle cx={x + dx} cy={y + height * 0.62} r={2.2} />
    </>
  );
  switch (style) {
    case "single":
      return thin(0);
    case "section":
      return (
        <>
          {thin(-2)}
          {thin(2)}
        </>
      );
    case "final":
      return (
        <>
          {thin(-5)}
          {thick(0)}
        </>
      );
    case "repeat-start":
      return (
        <>
          {thick(0)}
          {thin(5)}
          {dots(10)}
        </>
      );
    case "repeat-end":
      return (
        <>
          {dots(-10)}
          {thin(-5)}
          {thick(0)}
        </>
      );
    case "repeat-both":
      return (
        <>
          {dots(-10)}
          {thin(-5)}
          {thick(0)}
          {thin(5)}
          {dots(10)}
        </>
      );
  }
}

interface Overlay {
  /** Numerals by chord place ([`chordPlace`]). */
  numerals?: Map<string, Numeral>;
  /** Each section's key, by section key. */
  keys?: Map<string, string>;
}

function Item({ item, overlay }: { item: LayoutItem; overlay: Overlay }) {
  switch (item.kind) {
    case "text":
      return (
        <text
          x={item.x}
          y={item.y}
          fontSize={item.size}
          textAnchor={item.anchor}
          className={item.role}
        >
          {item.text}
        </text>
      );
    case "section-label": {
      const width = Math.max(26, item.section.length * 11 + 10);
      return (
        <g className="section-label">
          <rect x={item.x - 2} y={item.y - 18} width={width} height={24} rx={3} />
          <text x={item.x - 2 + width / 2} y={item.y} textAnchor="middle">
            {item.section}
          </text>
          {(item.label ?? overlay.keys?.get(item.section)) && (
            <text x={item.x + 34} y={item.y - 37} className="section-name">
              {[item.label, overlay.keys?.get(item.section)].filter(Boolean).join(" · ")}
            </text>
          )}
        </g>
      );
    }
    case "barline":
      return <Barline x={item.x} y={item.y} height={item.height} style={item.style} />;
    case "chord": {
      const numeral = overlay.numerals?.get(chordPlace(item.bar, item.chord));
      return (
        <>
          <text
            x={item.x}
            y={item.y}
            className={item.error ? "chord invalid" : "chord"}
            data-symbol={item.symbol}
          >
            <ChordText runs={item.runs} size={item.size} />
            <title>{item.error ? `Can’t read “${item.symbol}”: ${item.error}` : item.symbol}</title>
          </text>
          {numeral && (
            <text
              x={item.x}
              y={item.y + NUMERAL_DROP}
              fontSize={NUMERAL_SIZE}
              className={`numeral ${numeral.function}`}
              data-numeral={numeral.label}
            >
              {numeral.label}
              <title>{`${item.symbol}: ${numeral.label}, ${functionWords(numeral.function)}, in ${numeral.key}`}</title>
            </text>
          )}
        </>
      );
    }
    case "repeat-bar":
      return (
        <text
          x={item.x}
          y={item.y}
          textAnchor="middle"
          className="repeat-bar"
          aria-label="repeat previous bar"
        >
          %
        </text>
      );
    case "volta": {
      const { x1, x2, y } = item;
      const hook = String(y + 14);
      const start = item.continued
        ? `M ${String(x1)} ${String(y)}`
        : `M ${String(x1)} ${hook} V ${String(y)}`;
      const path = `${start} H ${String(x2)}${item.open ? "" : ` V ${hook}`}`;
      return (
        <g className="volta">
          <path d={path} />
          {item.label && (
            <text x={item.x1 + 4} y={item.y + 12}>
              {item.label}
            </text>
          )}
        </g>
      );
    }
    case "bar":
      return null; // drawn by `BarTarget`, on top
  }
}

type BarItem = Extract<LayoutItem, { kind: "bar" }>;

/** A bar's click and keyboard target, drawn over its chords. */
function BarTarget({ item, onActivate }: { item: BarItem; onActivate: (ref: BarRef) => void }) {
  return (
    <rect
      className="bar-hit"
      x={item.x}
      y={item.y}
      width={item.width}
      height={item.height}
      role="button"
      tabIndex={0}
      aria-label={describeBar(item.bar)}
      data-bar={barKey(item.bar)}
      onClick={() => {
        onActivate(item.bar);
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onActivate(item.bar);
        }
      }}
    />
  );
}

interface Props {
  layout: ChartLayout;
  title: string;
  /** The bar to highlight. */
  selected?: BarRef | null;
  /** Makes bars clickable and focusable. */
  onActivateBar?: (ref: BarRef) => void;
  /** Drawn last, on top (the bar editor). */
  children?: ReactNode;
  /** Roman numerals under the chords, and section keys. */
  overlay?: Overlay;
}

/** Draws a chart layout. Scales to the width of its container. */
export function ChartSvg({
  layout,
  title,
  selected,
  onActivateBar,
  children,
  overlay = {},
}: Props) {
  const bars = layout.items.filter((item): item is BarItem => item.kind === "bar");
  const highlight = bars.find((b) => sameBar(b.bar, selected));
  return (
    <svg
      className="chart"
      viewBox={`0 0 ${String(layout.width)} ${String(layout.height)}`}
      role={onActivateBar ? "group" : "img"}
      aria-label={`Chord chart: ${title}`}
    >
      {highlight && (
        <rect
          className="bar-selected"
          x={highlight.x}
          y={highlight.y}
          width={highlight.width}
          height={highlight.height}
        />
      )}
      {layout.items.map((item, i) => (
        <Item key={i} item={item} overlay={overlay} />
      ))}
      {onActivateBar &&
        bars.map((item) => (
          <BarTarget key={barKey(item.bar)} item={item} onActivate={onActivateBar} />
        ))}
      {children}
    </svg>
  );
}

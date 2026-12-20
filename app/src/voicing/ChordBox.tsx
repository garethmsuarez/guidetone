import { chordBoxLayout, type ChordBoxInput } from "./chordBoxLayout";

/** A guitar chord box: strings, frets, finger dots, barre, x/o and degrees. */
export function ChordBox({ label, ...input }: ChordBoxInput & { label: string }) {
  const box = chordBoxLayout(input);
  return (
    <svg
      className="chord-box"
      viewBox={`0 0 ${String(box.width)} ${String(box.height)}`}
      role="img"
      aria-label={label}
    >
      {box.frets.map((f) => (
        <line key={f.y} x1={f.x1} x2={f.x2} y1={f.y} y2={f.y} className={f.nut ? "nut" : "fret"} />
      ))}
      {box.strings.map((s) => (
        <line key={s.x} x1={s.x} x2={s.x} y1={s.y1} y2={s.y2} className="string" />
      ))}
      {box.positionLabel && (
        <text x={box.positionLabel.x} y={box.positionLabel.y} className="position" textAnchor="end">
          {box.positionLabel.text}
        </text>
      )}
      {box.markers.map((m) =>
        m.kind === "open" ? (
          <circle key={m.x} cx={m.x} cy={m.y} r={5} className="open" />
        ) : (
          <text key={m.x} x={m.x} y={m.y + 5} className="muted" textAnchor="middle">
            ×
          </text>
        ),
      )}
      {box.barre && (
        <rect
          x={box.barre.x1 - 8}
          y={box.barre.y - 8}
          width={box.barre.x2 - box.barre.x1 + 16}
          height={16}
          rx={8}
          className="barre"
        />
      )}
      {box.dots.map((d) => (
        <g key={d.x} className="dot">
          <circle cx={d.x} cy={d.y} r={8} />
          {d.finger !== null && (
            <text x={d.x} y={d.y + 4} textAnchor="middle">
              {d.finger}
            </text>
          )}
        </g>
      ))}
      {box.degrees.map((d) => (
        <text key={d.x} x={d.x} y={d.y} className="degree" textAnchor="middle">
          {d.text}
        </text>
      ))}
    </svg>
  );
}

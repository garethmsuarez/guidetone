import { LABEL_ROW, WHITE_HEIGHT, keyboardLayout } from "./keyboardLayout";

interface Props {
  notes: readonly number[];
  names: readonly string[];
  degrees: readonly string[];
  label: string;
  /** Keys only, no labels underneath (too small to read in a card). */
  compact?: boolean;
}

/** A piano keyboard with the voicing's keys marked, named and labelled by degree. */
export function Keyboard({ notes, names, degrees, label, compact = false }: Props) {
  const layout = keyboardLayout(notes, names, degrees);
  const height = compact ? WHITE_HEIGHT : layout.height;
  return (
    <svg
      className="keyboard"
      viewBox={`-1 -1 ${String(layout.width + 2)} ${String(height + 2)}`}
      role="img"
      aria-label={label}
    >
      {layout.keys.map((key) => (
        <g key={key.midi} className={key.black ? "key black" : "key white"}>
          <rect
            x={key.x}
            y={0}
            width={key.width}
            height={key.height}
            rx={2}
            className={key.active ? "active" : undefined}
            data-midi={key.midi}
          />
          {key.active && !compact && (
            <>
              <text
                x={key.x + key.width / 2}
                y={layout.labelY + key.row * LABEL_ROW}
                className="key-name"
              >
                {key.name}
              </text>
              <text
                x={key.x + key.width / 2}
                y={layout.labelY + key.row * LABEL_ROW + 12}
                className="key-degree"
              >
                {key.degree}
              </text>
            </>
          )}
        </g>
      ))}
    </svg>
  );
}

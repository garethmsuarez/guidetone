// A piano keyboard as positioned keys: a pure function, like the chart layout, so it is
// easy to test and the SVG renderer just draws what it is given.

export interface Key {
  midi: number;
  x: number;
  width: number;
  height: number;
  black: boolean;
  /** Sounding in the voicing. */
  active: boolean;
  /** Note name and degree under an active key. */
  name?: string;
  degree?: string;
  /** Label row under the keys: 1 when the key next door is labelled too. */
  row: number;
}

export interface KeyboardLayout {
  width: number;
  height: number;
  keys: Key[];
  /** Where the first row of labels under the keys goes; a row is `LABEL_ROW` tall. */
  labelY: number;
}

export const LABEL_ROW = 28;

export const WHITE_WIDTH = 16;
export const WHITE_HEIGHT = 70;
const BLACK_WIDTH = 10;
const BLACK_HEIGHT = 44;
const MIN_OCTAVES = 2;

const BLACK = new Set([1, 3, 6, 8, 10]);

export function isBlack(midi: number): boolean {
  return BLACK.has(((midi % 12) + 12) % 12);
}

/**
 * Keys from the C at or below the lowest note to the B at or above the highest, widened
 * to at least two octaves. `names` and `degrees` are parallel to `notes`.
 */
export function keyboardLayout(
  notes: readonly number[],
  names: readonly string[] = [],
  degrees: readonly string[] = [],
): KeyboardLayout {
  const lowest = notes.length > 0 ? Math.min(...notes) : 60;
  const highest = notes.length > 0 ? Math.max(...notes) : 71;
  let first = lowest - (((lowest % 12) + 12) % 12);
  let last = highest + (11 - (((highest % 12) + 12) % 12));
  while (last - first + 1 < MIN_OCTAVES * 12) {
    // Widen on the side with more room, keeping whole octaves.
    if (first - 12 >= 21 && (last + 12 > 108 || lowest - first <= last - highest)) first -= 12;
    else last += 12;
  }

  const label = new Map<number, { name?: string; degree?: string }>();
  notes.forEach((note, i) => label.set(note, { name: names[i], degree: degrees[i] }));

  const keys: Key[] = [];
  let whiteIndex = 0;
  for (let midi = first; midi <= last; midi++) {
    const black = isBlack(midi);
    const x = black ? whiteIndex * WHITE_WIDTH - BLACK_WIDTH / 2 : whiteIndex * WHITE_WIDTH;
    keys.push({
      midi,
      x,
      width: black ? BLACK_WIDTH : WHITE_WIDTH,
      height: black ? BLACK_HEIGHT : WHITE_HEIGHT,
      black,
      active: label.has(midi),
      row: 0,
      ...label.get(midi),
    });
    if (!black) whiteIndex++;
  }
  // Labels of neighbouring keys would overlap: drop every other close one a row.
  let previous: Key | null = null;
  for (const key of [...keys].sort((a, b) => a.x - b.x)) {
    if (!key.active) continue;
    if (previous && key.x + key.width / 2 - (previous.x + previous.width / 2) < 14) {
      key.row = previous.row === 0 ? 1 : 0;
    }
    previous = key;
  }
  const rows = keys.some((k) => k.row === 1) ? 2 : 1;
  // White keys first so black keys draw on top.
  keys.sort((a, b) => Number(a.black) - Number(b.black));
  return {
    width: whiteIndex * WHITE_WIDTH,
    height: WHITE_HEIGHT + 6 + rows * LABEL_ROW,
    keys,
    labelY: WHITE_HEIGHT + 14,
  };
}

/** "C4" for 60. */
export function midiName(midi: number): string {
  const names = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];
  return `${names[((midi % 12) + 12) % 12] ?? ""}${String(Math.floor(midi / 12) - 1)}`;
}

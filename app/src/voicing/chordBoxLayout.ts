// A guitar chord box as positioned parts: a pure function, drawn by ChordBox.tsx.

export interface ChordBoxInput {
  /** Per string, lowest first: null muted, else the fret above the capo (0 open). */
  frets: readonly (number | null)[];
  fingers: readonly (number | null)[];
  barre: { fret: number; from: number; to: number } | null;
  /** Lowest fretted fret. The box starts at the nut when every note fits in the first
   *  five frets, else here, labelled ("7fr"). */
  position: number;
  /** Open-string MIDI notes and capo, to find each string's note. */
  tuning: readonly number[];
  capo: number;
  /** Sounding notes (by pitch) and what each is in the chord, parallel. */
  notes: readonly number[];
  degrees: readonly string[];
}

export interface ChordBoxLayout {
  width: number;
  height: number;
  strings: { x: number; y1: number; y2: number }[];
  frets: { y: number; x1: number; x2: number; nut: boolean }[];
  /** "5fr" beside the first fret row when the box doesn't start at the nut. */
  positionLabel: { x: number; y: number; text: string } | null;
  markers: { x: number; y: number; kind: "open" | "muted" }[];
  dots: { x: number; y: number; finger: number | null }[];
  barre: { x1: number; x2: number; y: number } | null;
  degrees: { x: number; y: number; text: string }[];
}

const SPACING = 22; // between strings
const FRET = 26; // between frets
const LEFT = 30;
const TOP = 30;
const MIN_FRETS = 5;

export function chordBoxLayout(input: ChordBoxInput): ChordBoxLayout {
  const n = input.frets.length;
  const fretted = input.frets.filter((f): f is number => f !== null && f > 0);
  const highest = fretted.length > 0 ? Math.max(...fretted) : 1;
  const start = highest <= MIN_FRETS ? 1 : Math.max(1, input.position);
  const rows = Math.max(MIN_FRETS, highest - start + 1);
  const stringX = (s: number) => LEFT + s * SPACING;
  const bottom = TOP + rows * FRET;
  const right = stringX(n - 1);
  // The middle of the fret space a fret number sits in.
  const fretY = (fret: number) => TOP + (fret - start + 0.5) * FRET;

  const strings = Array.from({ length: n }, (_, s) => ({ x: stringX(s), y1: TOP, y2: bottom }));
  const frets = Array.from({ length: rows + 1 }, (_, r) => ({
    y: TOP + r * FRET,
    x1: LEFT,
    x2: right,
    nut: r === 0 && start === 1,
  }));

  const markers: ChordBoxLayout["markers"] = [];
  const dots: ChordBoxLayout["dots"] = [];
  const barre = input.barre;
  const underBarre = (fret: number, s: number) =>
    fret === barre?.fret && s >= barre.from && s <= barre.to;
  input.frets.forEach((fret, s) => {
    if (fret === null) markers.push({ x: stringX(s), y: TOP - 12, kind: "muted" });
    else if (fret === 0) markers.push({ x: stringX(s), y: TOP - 12, kind: "open" });
    else if (!underBarre(fret, s)) {
      dots.push({ x: stringX(s), y: fretY(fret), finger: input.fingers[s] ?? null });
    }
  });
  const barreBar = barre
    ? { x1: stringX(barre.from), x2: stringX(barre.to), y: fretY(barre.fret) }
    : null;

  // Notes are listed by pitch, which isn't always string order: look each string up.
  const degrees: ChordBoxLayout["degrees"] = [];
  input.frets.forEach((fret, s) => {
    if (fret === null) return;
    const note = (input.tuning[s] ?? 0) + input.capo + fret;
    const text = input.degrees[input.notes.indexOf(note)] ?? "";
    degrees.push({ x: stringX(s), y: bottom + 18, text });
  });

  return {
    width: right + LEFT,
    height: bottom + 30,
    strings,
    frets,
    positionLabel:
      start > 1 ? { x: LEFT - 8, y: fretY(start) + 4, text: `${String(start)}fr` } : null,
    markers,
    dots,
    barre: barreBar,
    degrees,
  };
}

// Where a bar lives in a song. An app-side address, not document data: bars have no ids.

export interface BarRef {
  /** The section's key. */
  section: string;
  /** Index into the section's `endings`, or `null` for its own bars. */
  ending: number | null;
  index: number;
}

export function sameBar(a: BarRef | null | undefined, b: BarRef | null | undefined): boolean {
  return !!a && !!b && a.section === b.section && a.ending === b.ending && a.index === b.index;
}

/** "Bar 3 of A", "Bar 1 of A, ending 2". */
export function describeBar(ref: BarRef): string {
  const ending = ref.ending === null ? "" : `, ending ${String(ref.ending + 1)}`;
  return `Bar ${String(ref.index + 1)} of ${ref.section}${ending}`;
}

/** A string naming the bar (`A//2`, `A/0/0`), for keys and data attributes. */
export function barKey(ref: BarRef): string {
  return `${ref.section}/${String(ref.ending ?? "")}/${String(ref.index)}`;
}

// macOS and iPadOS file systems ignore case, so `./chordBox` can resolve to ChordBox.tsx
// there. Linux can't show that, so check here: no two modules in one folder may differ
// only in case (extensions and `.test` aside).
import { expect, it } from "vitest";

/** "./voicing/ChordBox.tsx" → "./voicing/ChordBox" */
const stem = (path: string) => path.replace(/(\.test)?\.[cm]?[jt]sx?$/, "");

function caseClashes(paths: readonly string[]): string[] {
  const seen = new Map<string, string>();
  const out: string[] = [];
  for (const path of paths) {
    const other = seen.get(stem(path).toLowerCase());
    if (other !== undefined && stem(other) !== stem(path)) out.push(`${other} and ${path}`);
    seen.set(stem(path).toLowerCase(), path);
  }
  return out;
}

it("finds modules that differ only in case", () => {
  expect(caseClashes(["./v/ChordBox.tsx", "./v/chordBox.ts", "./v/ChordBox.test.tsx"])).toEqual([
    "./v/ChordBox.tsx and ./v/chordBox.ts",
    "./v/chordBox.ts and ./v/ChordBox.test.tsx",
  ]);
  expect(
    caseClashes(["./v/ChordBox.tsx", "./v/ChordBox.test.tsx", "./v/chordBoxLayout.ts"]),
  ).toEqual([]);
});

it("no two modules in src differ only in case", () => {
  const paths = Object.keys(import.meta.glob(["./**/*.{ts,tsx}", "!./generated/**"]));
  expect(paths.length).toBeGreaterThan(20);
  expect(caseClashes(paths)).toEqual([]);
});

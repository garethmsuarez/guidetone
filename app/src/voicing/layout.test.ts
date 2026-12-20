import { describe, expect, it } from "vitest";
import { chordBoxLayout } from "./chordBoxLayout";
import { isBlack, keyboardLayout, midiName } from "./keyboardLayout";

const STANDARD = [40, 45, 50, 55, 59, 64];

describe("keyboardLayout", () => {
  it("spans whole octaves around the notes, at least two", () => {
    const k = keyboardLayout([52, 57, 58, 62], ["E", "A", "B♭", "D"], ["3", "13", "b7", "9"]);
    const midis = k.keys.map((key) => key.midi).sort((a, b) => a - b);
    expect(midis[0]).toBe(48);
    expect(midis.at(-1)).toBe(71);
    expect(k.keys.filter((key) => !key.black)).toHaveLength(14);
    expect(k.width).toBe(14 * 16);
    const active = k.keys.filter((key) => key.active);
    expect(active.map((key) => [key.midi, key.degree])).toEqual([
      [52, "3"],
      [57, "13"],
      [62, "9"],
      [58, "b7"], // black keys come last, drawn on top
    ]);
    // A (57) and B♭ (58) sit side by side: B♭'s label drops a row.
    expect(k.keys.find((key) => key.midi === 58)?.row).toBe(1);
    expect(k.keys.find((key) => key.midi === 57)?.row).toBe(0);
  });

  it("widens a wide voicing to cover it", () => {
    const k = keyboardLayout([40, 76]);
    const midis = k.keys.map((key) => key.midi);
    expect(Math.min(...midis)).toBe(36);
    expect(Math.max(...midis)).toBe(83);
  });

  it("names notes", () => {
    expect(isBlack(61)).toBe(true);
    expect(isBlack(60)).toBe(false);
    expect(midiName(60)).toBe("C4");
    expect(midiName(70)).toBe("B♭4");
  });
});

describe("chordBoxLayout", () => {
  it("draws an open shape at the nut with x and o markers", () => {
    // Cmaj7 x32000: C E G B E
    const box = chordBoxLayout({
      frets: [null, 3, 2, 0, 0, 0],
      fingers: [null, 3, 2, null, null, null],
      barre: null,
      position: 2,
      tuning: STANDARD,
      capo: 0,
      notes: [48, 52, 55, 59, 64],
      degrees: ["1", "3", "5", "7", "3"],
    });
    expect(box.strings).toHaveLength(6);
    expect(box.frets.some((f) => f.nut)).toBe(true);
    expect(box.positionLabel).toBeNull(); // every note is within the first five frets
    expect(box.markers.map((m) => m.kind)).toEqual(["muted", "open", "open", "open"]);
    expect(box.dots.map((d) => d.finger)).toEqual([3, 2]);
    expect(box.degrees.map((d) => d.text)).toEqual(["1", "3", "5", "7", "3"]);
  });

  it("labels the position and draws a barre", () => {
    // The E-shape barre at the 5th fret: A major.
    const box = chordBoxLayout({
      frets: [5, 7, 7, 6, 5, 5],
      fingers: [1, 3, 4, 2, 1, 1],
      barre: { fret: 5, from: 0, to: 5 },
      position: 5,
      tuning: STANDARD,
      capo: 0,
      notes: [45, 52, 57, 61, 64, 69],
      degrees: ["1", "5", "1", "3", "5", "1"],
    });
    expect(box.positionLabel?.text).toBe("5fr");
    expect(box.frets.some((f) => f.nut)).toBe(false);
    expect(box.barre).not.toBeNull();
    expect(box.dots.map((d) => d.finger)).toEqual([3, 4, 2]); // barred notes aren't dots
  });

  it("finds each string's degree even when strings cross in pitch", () => {
    // G string at the 5th fret (C4 = 60) sounds above the open B string (59).
    const box = chordBoxLayout({
      frets: [null, null, null, 5, 0, null],
      fingers: [null, null, null, 1, null, null],
      barre: null,
      position: 5,
      tuning: STANDARD,
      capo: 0,
      notes: [59, 60],
      degrees: ["7", "1"],
    });
    expect(box.degrees.map((d) => d.text)).toEqual(["1", "7"]);
  });
});

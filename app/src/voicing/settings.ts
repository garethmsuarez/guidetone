// Which instrument the voicing panel shows, and its settings. Kept per machine (local
// storage), not in the song: they describe the player, not the tune.
import { create } from "zustand";
import { persist } from "zustand/middleware";
import type { VoicingSettings } from "../model";

export type Instrument = "piano" | "guitar";

export const STANDARD_TUNING = [40, 45, 50, 55, 59, 64];

interface State {
  instrument: Instrument;
  /** Lowest and highest piano notes (MIDI). */
  pianoRange: [number, number];
  capo: number;
  /** Diagrams for every chord under the chart. */
  showDiagrams: boolean;
  setShowDiagrams: (show: boolean) => void;
  setInstrument: (instrument: Instrument) => void;
  setCapo: (capo: number) => void;
}

export const useVoicingSettings = create<State>()(
  persist(
    (set) => ({
      instrument: "piano",
      pianoRange: [40, 84],
      capo: 0,
      showDiagrams: false,
      setShowDiagrams: (showDiagrams) => {
        set({ showDiagrams });
      },
      setInstrument: (instrument) => {
        set({ instrument });
      },
      setCapo: (capo) => {
        set({ capo });
      },
    }),
    { name: "guidetone.voicing-settings" },
  ),
);

/** The settings the `chord_voicings` command takes. */
export function voicingSettings(
  state: Pick<State, "instrument" | "pianoRange" | "capo">,
): VoicingSettings {
  return state.instrument === "piano"
    ? { instrument: "piano", low: state.pianoRange[0], high: state.pianoRange[1] }
    : { instrument: "guitar", tuning: STANDARD_TUNING, capo: state.capo, max_span: 4 };
}

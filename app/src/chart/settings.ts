import { create } from "zustand";
import { persist } from "zustand/middleware";
import type { MajorSeventhStyle } from "./typography";

interface ChartSettings {
  majorSeventh: MajorSeventhStyle;
  setMajorSeventh: (style: MajorSeventhStyle) => void;
  /** Roman numerals under the chords. */
  showAnalysis: boolean;
  setShowAnalysis: (show: boolean) => void;
}

/** How charts are drawn; remembered in local storage. */
export const useChartSettings = create<ChartSettings>()(
  persist(
    (set) => ({
      majorSeventh: "triangle",
      setMajorSeventh: (majorSeventh) => {
        set({ majorSeventh });
      },
      showAnalysis: false,
      setShowAnalysis: (showAnalysis) => {
        set({ showAnalysis });
      },
    }),
    { name: "guidetone.chart-settings" },
  ),
);

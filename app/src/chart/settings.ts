import { create } from "zustand";
import { persist } from "zustand/middleware";
import type { MajorSeventhStyle } from "./typography";

interface ChartSettings {
  majorSeventh: MajorSeventhStyle;
  setMajorSeventh: (style: MajorSeventhStyle) => void;
}

/** How charts are drawn; remembered in local storage. */
export const useChartSettings = create<ChartSettings>()(
  persist(
    (set) => ({
      majorSeventh: "triangle",
      setMajorSeventh: (majorSeventh) => {
        set({ majorSeventh });
      },
    }),
    { name: "guidetone.chart-settings" },
  ),
);

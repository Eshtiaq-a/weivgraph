import type { ViewMode } from "@/domain";

/** Pixel size ELK reserves and the canvas node renders. Cards are larger. */
export function nodeSizeForMode(mode: ViewMode): { width: number; height: number } {
  if (mode === "concept_cards") {
    return { width: 280, height: 176 };
  }
  return { width: 280, height: 108 };
}

export type Element = "fire" | "water" | "earth" | "wind" | "light" | "dark";

export interface ElementInfo {
  id: Element;
  label: string;
  /** CSS variable holding the element colour. */
  color: string;
}

export const ELEMENTS: ElementInfo[] = [
  { id: "fire", label: "Fire", color: "var(--el-fire)" },
  { id: "water", label: "Water", color: "var(--el-water)" },
  { id: "earth", label: "Earth", color: "var(--el-earth)" },
  { id: "wind", label: "Wind", color: "var(--el-wind)" },
  { id: "light", label: "Light", color: "var(--el-light)" },
  { id: "dark", label: "Dark", color: "var(--el-dark)" },
];

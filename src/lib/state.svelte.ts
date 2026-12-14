import type { Element } from "./elements";

export type Page = "home" | "collection" | "build" | "saved";

const ELEMENT_KEY = "siero.element";

function storedElement(): Element | null {
  try {
    return (localStorage.getItem(ELEMENT_KEY) as Element | null) || null;
  } catch {
    return null;
  }
}

export const ui = $state({
  page: "home" as Page,
  element: storedElement(),
  paletteOpen: false,
});

export function go(page: Page) {
  ui.page = page;
  ui.paletteOpen = false;
}

/** Tints the whole interface with the element's colour; null returns to neutral. */
export function focusElement(element: Element | null) {
  ui.element = element;
  try {
    if (element) localStorage.setItem(ELEMENT_KEY, element);
    else localStorage.removeItem(ELEMENT_KEY);
  } catch {
    /* storage unavailable: the choice lasts for this session only */
  }
}

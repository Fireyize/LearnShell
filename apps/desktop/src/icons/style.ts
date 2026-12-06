import { useSyncExternalStore } from "react";

/**
 * Which icon set the app draws. An experiment: the owner compares the sets in Settings,
 * then the losers and this switch go away.
 */
export type IconStyle = "lucide" | "phosphor" | "emoji";

export const ICON_STYLES: { id: IconStyle; label: string }[] = [
  { id: "lucide", label: "Lucide" },
  { id: "phosphor", label: "Phosphor" },
  { id: "emoji", label: "Emoji" },
];

const KEY = "icon-style";
const listeners = new Set<() => void>();

function read(): IconStyle {
  try {
    const saved = localStorage.getItem(KEY);
    if (ICON_STYLES.some((style) => style.id === saved)) return saved as IconStyle;
  } catch {
    // Storage can be unavailable; fall back to the default.
  }
  return "lucide";
}

let current = read();

export function setIconStyle(style: IconStyle) {
  current = style;
  try {
    localStorage.setItem(KEY, style);
  } catch {
    // Not remembered this time; the choice still applies until the app closes.
  }
  for (const listener of listeners) listener();
}

export function useIconStyle(): IconStyle {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => current,
  );
}

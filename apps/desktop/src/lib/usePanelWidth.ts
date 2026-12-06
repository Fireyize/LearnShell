import { useState, type PointerEvent } from "react";

interface PanelWidth {
  width: number;
  /** Put on the drag handle's onPointerDown. */
  startDrag: (event: PointerEvent) => void;
}

/**
 * A panel width the learner sets by dragging its edge. It is remembered on this device,
 * so the layout stays the way they left it.
 * `edge` is the side of the panel the handle sits on.
 */
export function usePanelWidth(key: string, initial: number, min: number, max: number, edge: "left" | "right"): PanelWidth {
  const storageKey = `panel-width:${key}`;
  const [width, setWidth] = useState(() => {
    try {
      const saved = Number(localStorage.getItem(storageKey));
      return saved >= min && saved <= max ? saved : initial;
    } catch {
      return initial;
    }
  });

  const startDrag = (event: PointerEvent) => {
    event.preventDefault();
    const startX = event.clientX;
    const startWidth = width;
    const direction = edge === "right" ? 1 : -1;
    let latest = startWidth;

    const move = (moveEvent: globalThis.PointerEvent) => {
      latest = Math.min(max, Math.max(min, startWidth + (moveEvent.clientX - startX) * direction));
      setWidth(latest);
    };
    const stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
      document.body.classList.remove("resizing");
      try {
        localStorage.setItem(storageKey, String(latest));
      } catch {
        // Storage can be unavailable; the width still holds for this session.
      }
    };

    document.body.classList.add("resizing");
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
  };

  return { width, startDrag };
}

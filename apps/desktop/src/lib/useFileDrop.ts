import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect, useRef, useState } from "react";

/** The drop zone under a point of the window, from the nearest `data-drop` around it. */
function zoneAt(position: { x: number; y: number }): string | undefined {
  // Tauri gives physical pixels; the page works in CSS pixels.
  const scale = window.devicePixelRatio || 1;
  const element = document.elementFromPoint(position.x / scale, position.y / scale);
  return element?.closest<HTMLElement>("[data-drop]")?.dataset.drop;
}

/**
 * Listens for files dragged onto the element marked `data-drop={zone}` and reports whether a drag
 * is over it. The innermost zone wins, so a chat inside a project takes its own drops. Uses Tauri's
 * native drop event, which gives real file paths.
 */
export function useFileDrop(zone: string, onDrop: (paths: string[]) => void): boolean {
  const [dragging, setDragging] = useState(false);
  const onDropRef = useRef(onDrop);
  onDropRef.current = onDrop;

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;

    getCurrentWebview()
      .onDragDropEvent(({ payload }) => {
        if (payload.type === "leave") setDragging(false);
        else if (payload.type === "drop") {
          setDragging(false);
          if (zoneAt(payload.position) === zone) onDropRef.current(payload.paths);
        } else setDragging(zoneAt(payload.position) === zone);
      })
      .then((stop) => {
        if (cancelled) stop();
        else unlisten = stop;
      }, () => {
        // Outside the Tauri window (plain browser) there is no native drop event.
      });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [zone]);

  return dragging;
}

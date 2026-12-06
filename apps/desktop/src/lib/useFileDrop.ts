import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect, useRef, useState } from "react";

/**
 * Listens for files dragged onto the window and reports whether a drag is over it.
 * Uses Tauri's native drop event, which gives real file paths.
 */
export function useFileDrop(onDrop: (paths: string[]) => void): boolean {
  const [dragging, setDragging] = useState(false);
  const onDropRef = useRef(onDrop);
  onDropRef.current = onDrop;

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;

    getCurrentWebview()
      .onDragDropEvent(({ payload }) => {
        if (payload.type === "enter" || payload.type === "over") setDragging(true);
        else if (payload.type === "leave") setDragging(false);
        else {
          setDragging(false);
          onDropRef.current(payload.paths);
        }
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
  }, []);

  return dragging;
}

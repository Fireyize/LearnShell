import { useEffect, useState } from "react";
import { InnerMapView } from "./InnerMapView";

/**
 * Whether the lesson's map is out. It starts hidden; N slides it in and out, unless the learner is
 * typing. Off while `enabled` is false.
 */
export function useMapToggle(enabled: boolean) {
  const [open, setOpen] = useState(false);
  useEffect(() => {
    if (!enabled) return;
    const onKey = (event: KeyboardEvent) => {
      const target = event.target instanceof HTMLElement ? event.target : null;
      if (event.key.toLowerCase() !== "n" || event.ctrlKey || event.altKey || event.metaKey) return;
      if (target?.closest("input, textarea, select, [contenteditable]")) return;
      event.preventDefault();
      setOpen((value) => !value);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [enabled]);
  return [open, setOpen] as const;
}

interface LessonMapProps {
  project: string;
  /** The idea's id. */
  idea: string;
  open: boolean;
}

/**
 * The idea's inner map at the lesson's right side, under its top bar, sliding in while `open`. It's
 * drawn the first time it slides in and then kept, so it slides out with its map still there.
 */
export function LessonMap({ project, idea, open }: LessonMapProps) {
  const [drawn, setDrawn] = useState(open);
  if (open && !drawn) setDrawn(true);
  return (
    <aside
      inert={!open}
      className={`absolute top-10 right-0 bottom-0 z-10 w-[26rem] max-w-[85%] border-l border-line bg-bg transition-transform duration-200 ease-out ${
        open ? "translate-x-0" : "translate-x-full"
      }`}
    >
      {drawn && <InnerMapView project={project} idea={idea} />}
    </aside>
  );
}

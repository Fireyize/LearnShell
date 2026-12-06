import type { PointerEvent } from "react";

interface ResizeHandleProps {
  /** The side of the panel the handle sits on. */
  edge: "left" | "right";
  onPointerDown: (event: PointerEvent) => void;
}

/** A thin strip on a panel's border; drag it to change the panel's width. */
export function ResizeHandle({ edge, onPointerDown }: ResizeHandleProps) {
  return (
    <div
      role="separator"
      aria-orientation="vertical"
      onPointerDown={onPointerDown}
      className={`absolute inset-y-0 z-10 w-2 cursor-col-resize after:absolute after:inset-y-0 after:left-[3px] after:w-0.5 after:transition-colors hover:after:bg-line-strong ${
        edge === "right" ? "-right-1" : "-left-1"
      }`}
    />
  );
}

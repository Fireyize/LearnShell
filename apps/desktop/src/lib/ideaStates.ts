// How the three states of an idea, or of a step in an idea's inner map, show on screen.
import type { IdeaState } from "../data/sample";

export const STATE_COLOR: Record<IdeaState, string> = {
  solid: "var(--solid)",
  fading: "var(--fading)",
  new: "var(--new)",
};

export const STATE_LABEL: Record<IdeaState, string> = { solid: "Solid", fading: "Fading", new: "New" };

/** The ring that marks the idea or step being learned now. */
export const CURRENT_RING = "0 0 0 3px black, 0 0 0 4px var(--text)";

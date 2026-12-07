/** Which screen the main area shows. */
export type View =
  | { kind: "plan" }
  | { kind: "chat" }
  | { kind: "settings" }
  | {
      kind: "project";
      id: string;
      /** The id of an idea open in place of the idea graph. */
      idea?: string;
      /** A source open in place of the idea graph or the idea, over the idea when it came from there. */
      source?: string;
      /** Words to mark in that source, like the idea it was opened from. */
      find?: string;
    };

/** A lesson the learner has open; it covers the whole window. */
export interface OpenLesson {
  project: string;
  title: string;
}

export function sameView(a: View, b: View): boolean {
  if (a.kind !== "project" || b.kind !== "project") return a.kind === b.kind;
  return a.id === b.id && a.idea === b.idea && a.source === b.source && a.find === b.find;
}

/** The same screen, whatever the project page shows in place of its graph. */
export function sameScreen(a: View, b: View): boolean {
  if (a.kind !== "project" || b.kind !== "project") return a.kind === b.kind;
  return a.id === b.id;
}

/** Where the learner is: a screen, with a lesson open over it or not. */
export interface Place {
  view: View;
  lesson: OpenLesson | null;
}

/** Browser-style history. Back and forward move places between `past` and `future`. */
export interface History {
  current: Place;
  past: Place[];
  future: Place[];
}

/** How many places back the history keeps, so it stays small however long the app runs. */
const MAX_HISTORY = 50;

function samePlace(a: Place, b: Place): boolean {
  return sameView(a.view, b.view) && a.lesson?.project === b.lesson?.project && a.lesson?.title === b.lesson?.title;
}

/** Goes somewhere new; like a browser, this drops the forward history. */
export function visit(history: History, next: Place): History {
  if (samePlace(history.current, next)) return history;
  return { current: next, past: [...history.past, history.current].slice(-MAX_HISTORY), future: [] };
}

export function stepBack(history: History): History {
  const previous = history.past.at(-1);
  if (!previous) return history;
  return { current: previous, past: history.past.slice(0, -1), future: [history.current, ...history.future] };
}

export function stepForward(history: History): History {
  const [next, ...rest] = history.future;
  if (!next) return history;
  return { current: next, past: [...history.past, history.current].slice(-MAX_HISTORY), future: rest };
}

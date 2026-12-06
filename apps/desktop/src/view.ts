/** Which screen the main area shows. */
export type View =
  | { kind: "plan" }
  | { kind: "chat" }
  | { kind: "settings" }
  | { kind: "project"; id: string };

/** A lesson the learner has open; it covers the whole window. */
export interface OpenLesson {
  project: string;
  title: string;
}

export function sameView(a: View, b: View): boolean {
  return a.kind === b.kind && (a.kind !== "project" || (b.kind === "project" && a.id === b.id));
}

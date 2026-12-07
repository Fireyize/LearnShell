// Each idea's inner map, kept here so it shows at once when the idea opens again.
import { useEffect, useSyncExternalStore } from "react";
import type { IdeaState } from "../data/sample";
import { api } from "./commands";

/** One small step of an idea, as the lessons build and judge it. */
export interface Step {
  id: string;
  title: string;
  state: IdeaState;
  buildsOn: string[];
}

export interface InnerMap {
  /** The step being taught now. */
  current: string | null;
  steps: Step[];
}

interface Loaded {
  /** `null` until loaded. */
  map: InnerMap | null;
  problem: string | null;
}

const EMPTY: Loaded = { map: null, problem: null };
const loaded = new Map<string, Loaded>();
const listeners = new Set<() => void>();
const keyOf = (project: string, idea: string) => `${project}\n${idea}`;

async function load(project: string, idea: string) {
  const key = keyOf(project, idea);
  const path = `/projects/${encodeURIComponent(project)}/ideas/${encodeURIComponent(idea)}/map`;
  let next: Loaded;
  try {
    next = { map: await api<InnerMap>("GET", path), problem: null };
  } catch (error) {
    next = { map: loaded.get(key)?.map ?? null, problem: `Couldn't load the inner map: ${String(error)}` };
  }
  loaded.set(key, next);
  for (const listener of listeners) listener();
}

/** Reads the inner maps shown from `project` again, for example after an agent changed one. */
export function reloadMaps(project: string) {
  for (const key of loaded.keys()) {
    const [owner, idea] = key.split("\n");
    if (owner === project && idea) void load(project, idea);
  }
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** An idea's inner map, by the idea's id, loaded again on every visit. */
export function useInnerMap(project: string, idea: string): Loaded {
  const map = useSyncExternalStore(subscribe, () => loaded.get(keyOf(project, idea)) ?? EMPTY);
  useEffect(() => {
    void load(project, idea);
  }, [project, idea]);
  return map;
}

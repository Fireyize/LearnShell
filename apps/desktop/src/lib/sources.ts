// Each project's knowledge base, kept here so it shows at once when the project opens again.
import { useEffect, useSyncExternalStore } from "react";
import { addSourceFiles, addSourceLink, addSourceText, deleteSource, sourceList, type Source } from "./commands";

interface Shelf {
  sources: Source[];
  /** How many additions are still on their way. */
  adding: number;
  /** What went wrong last, until the next change. */
  problem: string | null;
}

const EMPTY: Shelf = { sources: [], adding: 0, problem: null };
const shelves = new Map<string, Shelf>();
const listeners = new Set<() => void>();

function change(project: string, update: Partial<Shelf>) {
  shelves.set(project, { ...(shelves.get(project) ?? EMPTY), ...update });
  for (const listener of listeners) listener();
}

/** Reads a project's sources again, for example after its chat's agent changed them. */
export async function reloadSources(project: string) {
  try {
    change(project, { sources: await sourceList(project) });
  } catch (error) {
    change(project, { problem: `Couldn't load the sources: ${String(error)}` });
  }
}

async function adding(project: string, add: () => Promise<string | null>) {
  change(project, { adding: (shelves.get(project)?.adding ?? 0) + 1, problem: null });
  let problem: string | null;
  try {
    problem = await add();
  } catch (error) {
    problem = String(error);
  }
  change(project, { adding: (shelves.get(project)?.adding ?? 1) - 1, problem });
  await reloadSources(project);
}

export function addFiles(project: string, paths: string[]) {
  return adding(project, async () => {
    const { problems } = await addSourceFiles(project, paths);
    return problems.length > 0 ? `Couldn't add ${problems.join("; ")}` : null;
  });
}

/** Adds pasted text: a web address becomes that page, anything else a note. */
export function addPasted(project: string, text: string) {
  const trimmed = text.trim();
  const isLink = /^https?:\/\/\S+$/i.test(trimmed);
  return adding(project, async () => {
    await (isLink ? addSourceLink(project, trimmed) : addSourceText(project, trimmed));
    return null;
  });
}

export async function removeSource(project: string, id: string) {
  const before = shelves.get(project)?.sources ?? [];
  change(project, { sources: before.filter((source) => source.id !== id), problem: null });
  try {
    await deleteSource(project, id);
  } catch (error) {
    change(project, { problem: `Couldn't remove it: ${String(error)}` });
  }
  await reloadSources(project);
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** A project's knowledge base, loaded again on every visit. */
export function useSources(project: string): Shelf {
  const shelf = useSyncExternalStore(subscribe, () => shelves.get(project) ?? EMPTY);
  useEffect(() => {
    void reloadSources(project);
  }, [project]);
  return shelf;
}

// How much of the week's limit each agent has used, remembered on this device. Claude Code says so
// with each answer; Codex can also be asked.
import { useEffect, useSyncExternalStore } from "react";
import { agentWeek, type AgentId, type Week } from "./commands";

const KEY = "agent-week";
/** Asking Codex starts a program, so not more often than this. */
const ASK_EVERY_MS = 60_000;

const listeners = new Set<() => void>();
let weeks: Partial<Record<AgentId, Week>> = read();
const asked = new Map<AgentId, number>();

function read(): Partial<Record<AgentId, Week>> {
  try {
    return (JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<Record<AgentId, Week>>) ?? {};
  } catch {
    return {};
  }
}

/** Keeps what an agent said about its week. */
export function noteWeek(agent: AgentId, week: Week | null) {
  if (!week) return;
  weeks = { ...weeks, [agent]: week };
  try {
    localStorage.setItem(KEY, JSON.stringify(weeks));
  } catch {
    // Not remembered this time; it still shows until the app closes.
  }
  for (const listener of listeners) listener();
}

/** How much of the week `agent` has used, as far as known; asks the agent when it can say. */
export function useWeek(agent: AgentId | undefined): Week | null {
  const known = useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => weeks,
  );

  useEffect(() => {
    if (!agent || Date.now() - (asked.get(agent) ?? 0) < ASK_EVERY_MS) return;
    asked.set(agent, Date.now());
    agentWeek(agent).then(
      (week) => noteWeek(agent, week),
      () => {},
    );
  }, [agent]);

  if (!agent) return null;
  const week = known[agent];
  // A week that has started over since says nothing about this one.
  if (!week || (week.resetsAt !== null && week.resetsAt * 1000 < Date.now())) return null;
  return week;
}

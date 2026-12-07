// How much of the week's limit each agent has used, remembered on this device. Claude Code says so
// with each answer; Codex can also be asked.
import { useEffect, useSyncExternalStore } from "react";
import { agentWeek, type AgentId, type Cache, type Week } from "./commands";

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

/** A chat's last turn and how much of it came from the agent's cache. */
export interface ChatCache extends Cache {
  /** When the turn ended, in milliseconds since 1970. */
  at: number;
  /** How long the cache lasts after it, in seconds. */
  ttl: number;
}

const CACHE_KEY = "chat-cache";
/** How long an agent's cache lasts when it hasn't said: Codex never says, Claude Code not always. */
const DEFAULT_TTL = 300;
let caches: Record<string, ChatCache> = readCaches();
/** The last cache lifetime each agent said, for the turns where it doesn't. */
const ttls: Partial<Record<AgentId, number>> = {};

function readCaches(): Record<string, ChatCache> {
  try {
    return (JSON.parse(localStorage.getItem(CACHE_KEY) ?? "{}") as Record<string, ChatCache>) ?? {};
  } catch {
    return {};
  }
}

/** Keeps how much of a chat's last turn came from the agent's cache. */
export function noteCache(agent: AgentId, chat: string, cache: Cache | null) {
  if (!cache) return;
  if (cache.ttl) ttls[agent] = cache.ttl;
  const now = Date.now();
  const ttl = cache.ttl ?? ttls[agent] ?? caches[chat]?.ttl ?? DEFAULT_TTL;
  // Only chats whose cache could still hold are worth keeping.
  caches = Object.fromEntries(
    Object.entries({ ...caches, [chat]: { ...cache, ttl, at: now } }).filter(
      ([, kept]) => now - kept.at < kept.ttl * 1000,
    ),
  );
  try {
    localStorage.setItem(CACHE_KEY, JSON.stringify(caches));
  } catch {
    // Not remembered this time; it still shows until the app closes.
  }
  for (const listener of listeners) listener();
}

/** How much of `chat`'s last turn came from the agent's cache, as far as this device knows. */
export function useChatCache(chat: string | null): ChatCache | null {
  const known = useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => caches,
  );
  return chat ? (known[chat] ?? null) : null;
}

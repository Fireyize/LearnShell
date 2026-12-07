import { useEffect, useRef, useState, type ReactNode } from "react";
import { Icon } from "../icons/Icon";
import { setAgentChoice, type AgentChoice, type AgentOption } from "../lib/agentChoice";
import { AGENT_NAMES, type AgentId, type ChatMessage, type ChatSummary } from "../lib/commands";
import type { Dictating } from "../lib/dictation";
import { useChatCache, useWeek, type ChatCache } from "../lib/usage";

/** What the bar talks about: a chat, or a lesson on an idea. */
export type Talk = "chat" | "lesson";

interface ChatBarProps {
  talk: Talk;
  options: AgentOption[] | null;
  choice: AgentChoice | null;
  messages: ChatMessage[] | null;
  /** The chat or lesson on screen, once known. */
  shown: string | null;
  /** The earlier chats or lessons, last written in first. */
  list: () => Promise<ChatSummary[]>;
  busy: boolean;
  historyOpen: boolean;
  setHistoryOpen: (open: boolean) => void;
  onOpen: (id: string) => void;
  onStart: () => void;
  dictation: Dictating;
  /** Hints shown before the usage. */
  children?: ReactNode;
}

/**
 * The line under a chat box: the agent and model, how big the chat has grown and how much of the
 * week is used, the earlier chats, a new chat, and dictation.
 */
export function ChatBar({
  talk,
  options,
  choice,
  messages,
  shown,
  list,
  busy,
  historyOpen,
  setHistoryOpen,
  onOpen,
  onStart,
  dictation,
  children,
}: ChatBarProps) {
  return (
    <div className="flex items-center justify-between gap-3 px-4 pb-3 text-xs text-faint">
      <AgentPicker options={options} choice={choice} />
      <div className="flex shrink-0 items-center gap-1">
        {children}
        <Usage talk={talk} messages={messages} agent={choice?.agent} chat={shown} />
        <History
          talk={talk}
          list={list}
          shown={shown}
          open={historyOpen}
          setOpen={setHistoryOpen}
          disabled={busy}
          onPick={(id) => {
            setHistoryOpen(false);
            onOpen(id);
          }}
        />
        <button
          onClick={onStart}
          disabled={busy || messages?.length === 0}
          title={`New ${talk} (Ctrl+N). This one stays in the earlier ${talk}s.`}
          aria-label={`New ${talk}`}
          className="rounded p-1 transition-colors hover:text-text disabled:opacity-40 disabled:hover:text-faint"
        >
          <Icon name="compose" className="size-4" />
        </button>
        <button
          onClick={dictation.toggle}
          disabled={dictation.busy}
          title={dictation.recording ? "Stop dictating (Ctrl+M)" : "Dictate (Ctrl+M)"}
          aria-label={dictation.recording ? "Stop dictating" : "Dictate"}
          aria-pressed={dictation.recording}
          className={`rounded p-1 transition-colors hover:text-text disabled:opacity-40 disabled:hover:text-faint ${
            dictation.recording ? "bg-hover" : ""
          }`}
        >
          <Icon name="mic" className="size-4" color={dictation.recording ? RECORDING : undefined} />
        </button>
      </div>
    </div>
  );
}

/** The mic's colour while it records. */
const RECORDING = "#ef4444";

/**
 * Ctrl+N starts a new chat, Ctrl+H shows the earlier ones, and Ctrl+M starts or stops dictating,
 * also while the agent answers. True when the key was one of them.
 */
export function chatHotkey(
  event: KeyboardEvent | React.KeyboardEvent,
  busy: boolean,
  start: () => void,
  toggleHistory: () => void,
  dictate: () => void,
): boolean {
  if (!(event.ctrlKey || event.metaKey)) return false;
  const key = event.key.toLowerCase();
  if (key === "m") {
    if (!event.repeat) dictate();
  } else if (busy) return false;
  else if (key === "n") start();
  else if (key === "h") toggleHistory();
  else return false;
  event.preventDefault();
  return true;
}

/** Closes a menu on a click outside `root` or on Escape; Escape doesn't also leave the screen. */
function useCloseOutside(open: boolean, root: React.RefObject<HTMLElement | null>, close: () => void) {
  useEffect(() => {
    if (!open) return;
    const onPointer = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) close();
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        close();
      }
    };
    window.addEventListener("pointerdown", onPointer);
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("pointerdown", onPointer);
      window.removeEventListener("keydown", onKey, true);
    };
  }, [open, root, close]);
}

/** Rounds a token count to something quick to read: 950, 12.4k, 1.2M. */
function tokenCount(tokens: number): string {
  if (tokens < 1000) return String(tokens);
  if (tokens < 1_000_000) return `${(tokens / 1000).toFixed(tokens < 10_000 ? 1 : 0)}k`;
  return `${(tokens / 1_000_000).toFixed(1)}M`;
}

/**
 * How big this chat has grown, from the agent's last answer, and how much of the week's limit the
 * agent has used. Every message sends the whole chat along, so a big chat costs that much each time.
 */
function Usage({
  talk,
  messages,
  agent,
  chat,
}: {
  talk: Talk;
  messages: ChatMessage[] | null;
  agent: AgentId | undefined;
  chat: string | null;
}) {
  const week = useWeek(agent);
  const cache = useChatCache(chat);
  const tokens = messages?.findLast((message) => message.tokens != null)?.tokens ?? null;
  if (tokens === null && !week) return null;
  const resets = week?.resetsAt
    ? new Date(week.resetsAt * 1000).toLocaleString(undefined, { weekday: "short", hour: "2-digit", minute: "2-digit" })
    : null;
  const title = [
    tokens !== null &&
      `Each message in this ${talk} sends about ${tokens.toLocaleString()} tokens. A new ${talk} starts small again.`,
    week &&
      agent &&
      `${Math.round(week.percent)}% of this week's ${AGENT_NAMES[agent]} limit used${resets ? `; it starts over ${resets}` : ""}.`,
  ]
    .filter(Boolean)
    .join("\n");
  return (
    <span className="mr-1 flex cursor-default items-center gap-1 tabular-nums">
      {cache && <CacheFlame talk={talk} cache={cache} />}
      <span title={title}>
        {tokens !== null && tokenCount(tokens)}
        {tokens !== null && week && " · "}
        {week && `week ${Math.round(week.percent)}%`}
      </span>
    </span>
  );
}

/** Share of a turn read from the cache that counts as cached. */
const CACHED_SHARE = 0.5;

/**
 * A flame, lit while the chat is cached: the agent's last answer read most of it from its cache,
 * and the cache still lasts, so the next message costs far less.
 */
function CacheFlame({ talk, cache }: { talk: Talk; cache: ChatCache }) {
  const ends = cache.at + cache.ttl * 1000;
  const [, redraw] = useState(0);
  useEffect(() => {
    const left = ends - Date.now();
    if (left <= 0) return;
    const timer = setTimeout(() => redraw((n) => n + 1), Math.min(left, 60_000));
    return () => clearTimeout(timer);
  });
  const share = Math.round((cache.cached / cache.input) * 100);
  const minutes = Math.ceil((ends - Date.now()) / 60_000);
  const lit = cache.cached / cache.input >= CACHED_SHARE && minutes > 0;
  const title = lit
    ? `Cached: the last answer read ${share}% of this ${talk} from the agent's cache. A message in the next ${minutes} min costs far less.`
    : minutes > 0
      ? `Not cached: the last answer read only ${share}% of this ${talk} from the agent's cache.`
      : `Not cached any more: the cache ran out, so the next message reads the whole ${talk} at full cost.`;
  return (
    <span title={title} className={`transition-opacity ${lit ? "" : "opacity-40 grayscale"}`}>
      <Icon name="cache" className="size-3.5" />
    </span>
  );
}

/** What an earlier chat or lesson is called when the learner hasn't written in it. */
export const UNTITLED: Record<Talk, string> = { chat: "Files", lesson: "Not answered yet" };

/** The earlier chats, to go back to one. */
function History({
  talk,
  list,
  shown,
  open,
  setOpen,
  disabled,
  onPick,
}: {
  talk: Talk;
  list: () => Promise<ChatSummary[]>;
  /** The chat on screen. */
  shown: string | null;
  open: boolean;
  setOpen: (open: boolean) => void;
  disabled: boolean;
  onPick: (id: string) => void;
}) {
  const [chats, setChats] = useState<ChatSummary[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const root = useRef<HTMLDivElement>(null);
  useCloseOutside(open, root, () => setOpen(false));

  useEffect(() => {
    if (!open) return;
    setError(null);
    list().then(setChats, (reason) => setError(String(reason)));
  }, [open, list]);

  return (
    <div ref={root} className="relative">
      <button
        onClick={() => setOpen(!open)}
        disabled={disabled}
        title={`Earlier ${talk}s (Ctrl+H)`}
        aria-label={`Earlier ${talk}s`}
        className="rounded p-1 transition-colors hover:text-text disabled:opacity-40 disabled:hover:text-faint"
      >
        <Icon name="history" className="size-4" />
      </button>
      {open && (
        <div className="absolute right-0 bottom-full z-10 mb-2 max-h-80 w-72 animate-pop overflow-y-auto rounded-xl border border-line bg-raised p-1.5 text-sm text-text shadow-2xl shadow-black">
          {error && <p className="px-2.5 py-1.5 text-muted">{error}</p>}
          {chats?.length === 0 && <p className="px-2.5 py-1.5 text-muted">No {talk}s yet.</p>}
          {chats?.map((item) => (
            <button
              key={item.id}
              onClick={() => onPick(item.id)}
              className={`flex w-full items-baseline gap-3 rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-hover ${
                item.id === shown ? "bg-hover" : "text-muted"
              }`}
            >
              <span className="min-w-0 flex-1 truncate">{item.title || UNTITLED[talk]}</span>
              <span className="shrink-0 text-xs text-faint">{when(item.updatedAt)}</span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

/** A time as "14:02" today, otherwise "5 Dec". */
export function when(iso: string): string {
  const date = new Date(iso);
  return date.toDateString() === new Date().toDateString()
    ? date.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" })
    : date.toLocaleDateString(undefined, { day: "numeric", month: "short" });
}

/** The agent and model under the chat box; clicking it lists the others to pick from. */
function AgentPicker({ options, choice }: { options: AgentOption[] | null; choice: AgentChoice | null }) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  useCloseOutside(open, root, () => setOpen(false));

  if (!options) return <span>Looking for agents…</span>;
  if (!choice) return <span>No agent found. Install Claude Code or Codex and sign in.</span>;

  const modelName = (option: AgentOption | undefined, id: string) =>
    option?.models.find((model) => model.id === id)?.name ?? id;
  const current = options.find((option) => option.agent === choice.agent);

  return (
    <div ref={root} className="relative min-w-0">
      <button
        onClick={() => setOpen((value) => !value)}
        className="truncate rounded transition-colors hover:text-text"
      >
        {AGENT_NAMES[choice.agent]} · {modelName(current, choice.model)}
      </button>
      {open && (
        <div className="absolute bottom-full left-0 z-10 mb-2 w-56 animate-pop rounded-xl border border-line bg-raised p-1.5 text-sm text-text shadow-2xl shadow-black">
          {options.map((option) => (
            <div key={option.agent} className="py-1">
              <p className="px-2.5 pb-1 text-xs text-faint">{AGENT_NAMES[option.agent]}</p>
              {option.models.map((model) => {
                const active = option.agent === choice.agent && model.id === choice.model;
                return (
                  <button
                    key={model.id}
                    onClick={() => {
                      setAgentChoice({ agent: option.agent, model: model.id });
                      setOpen(false);
                    }}
                    className={`block w-full rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-hover ${
                      active ? "bg-hover" : "text-muted"
                    }`}
                  >
                    {model.name}
                  </button>
                );
              })}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

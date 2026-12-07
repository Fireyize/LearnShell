import { useEffect, useLayoutEffect, useRef, useState } from "react";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { Icon } from "../icons/Icon";
import { setAgentChoice, useAgentChoice, type AgentChoice, type AgentOption } from "../lib/agentChoice";
import { useChat } from "../lib/chats";
import {
  AGENT_NAMES,
  chatList,
  checkAttachments,
  pasteAttachment,
  type AgentId,
  type Attachment,
  type ChatMessage,
  type ChatSummary,
} from "../lib/commands";
import { useFileDrop } from "../lib/useFileDrop";
import { useChatCache, useWeek, type ChatCache } from "../lib/usage";

interface ChatProps {
  /** The project whose chat this is; `null` for the general chat. */
  project: string | null;
  placeholder: string;
  /** Narrow side panel instead of a full page. */
  compact?: boolean;
}

/** How close to the bottom counts as reading the newest message, so new text keeps it in view. */
const STICK_PX = 80;

/** A conversation with an agent: the messages, then a box to write in. */
export function Chat({ project, placeholder, compact = false }: ChatProps) {
  const { messages, reply, steps, error, chat, send, open, start } = useChat(project);
  const { options, choice } = useAgentChoice();
  const [draft, setDraft] = useState("");
  const [files, setFiles] = useState<Attachment[]>([]);
  /** Why files the learner just added can't be attached. */
  const [problems, setProblems] = useState<string[]>([]);
  const [historyOpen, setHistoryOpen] = useState(false);
  const scroller = useRef<HTMLDivElement>(null);
  const stick = useRef(true);
  const busy = reply !== null;

  // Ctrl+N starts a new chat and Ctrl+H shows the earlier ones, while working in this chat.
  const onChatKey = (event: React.KeyboardEvent) => {
    if (!(event.ctrlKey || event.metaKey) || busy) return;
    const key = event.key.toLowerCase();
    if (key === "n") {
      event.preventDefault();
      void start();
    } else if (key === "h") {
      event.preventDefault();
      setHistoryOpen((value) => !value);
    }
  };

  const attach = async (paths: string[]) => {
    try {
      const checked = await checkAttachments(paths);
      setFiles((current) => [
        ...current,
        ...checked.filter((file) => !file.problem && !current.some((kept) => kept.path === file.path)),
      ]);
      setProblems(checked.flatMap((file) => (file.problem ? [`${file.name}: ${file.problem}`] : [])));
    } catch (error) {
      setProblems([String(error)]);
    }
  };
  const dragging = useFileDrop("chat", (paths) => void attach(paths));

  const submit = () => {
    const text = draft.trim();
    if ((!text && files.length === 0) || busy || !choice) return;
    setDraft("");
    setFiles([]);
    setProblems([]);
    stick.current = true;
    void send(text, files, choice.agent, choice.model);
  };

  // Keep the newest text in view while it arrives, unless the learner scrolled up to read.
  useLayoutEffect(() => {
    const element = scroller.current;
    if (element && stick.current) element.scrollTop = element.scrollHeight;
  }, [messages, reply, steps, error]);

  // Another chat opens at its newest message, and files meant for this one stay behind.
  useEffect(() => {
    stick.current = true;
    setFiles([]);
    setProblems([]);
  }, [project]);
  useEffect(() => {
    stick.current = true;
  }, [chat]);

  const width = compact ? "px-4" : "mx-auto w-full max-w-3xl px-8";

  return (
    <div data-drop="chat" onKeyDown={onChatKey} className="relative flex h-full flex-col">
      <div
        ref={scroller}
        onScroll={(event) => {
          const element = event.currentTarget;
          stick.current = element.scrollHeight - element.scrollTop - element.clientHeight < STICK_PX;
        }}
        className="flex-1 overflow-y-auto"
      >
        <div
          className={`flex flex-col leading-relaxed ${width} ${compact ? "gap-4 py-5" : "gap-6 py-10 text-base"}`}
        >
          {messages?.map((message, index) =>
            message.author === "you" ? (
              <div key={index} className="ml-auto flex max-w-[85%] animate-rise flex-col items-end gap-1.5">
                {message.files.length > 0 && <FileChips names={message.files} className="justify-end" />}
                {message.text && (
                  <p className="rounded-2xl bg-hover px-4 py-2.5 whitespace-pre-wrap">{message.text}</p>
                )}
              </div>
            ) : (
              <Answer key={index} text={message.text} />
            ),
          )}
          {reply && <Answer text={reply} />}
          {reply !== null && <Steps steps={steps} />}
          {error && <p className="animate-rise text-muted">{error}</p>}
        </div>
      </div>
      <div className={`${width} ${compact ? "pb-4" : "pb-8"}`}>
        <div className="rounded-2xl border border-line bg-raised transition-colors focus-within:border-line-strong">
          {files.length > 0 && (
            <div className="px-3 pt-3">
              <FileChips
                names={files.map((file) => file.name)}
                onRemove={(index) => setFiles((current) => current.filter((_, at) => at !== index))}
              />
            </div>
          )}
          {problems.map((problem) => (
            <p key={problem} className="animate-rise px-4 pt-2.5 text-xs text-muted">
              {problem}
            </p>
          ))}
          <textarea
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            onPaste={(event) => {
              const pasted = [...event.clipboardData.files];
              if (pasted.length === 0) return;
              event.preventDefault();
              void Promise.all(pasted.map(pasteAttachment)).then(attach, (error: unknown) =>
                setProblems([`Couldn't paste: ${String(error)}`]),
              );
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
                event.preventDefault();
                submit();
              }
            }}
            placeholder={placeholder}
            className={`block field-sizing-content w-full resize-none overflow-y-auto bg-transparent px-4 pt-3.5 outline-none placeholder:text-faint ${
              compact ? "max-h-[45vh] min-h-16" : "max-h-[40vh] min-h-20 text-base"
            }`}
          />
          <div className="flex items-center justify-between gap-3 px-4 pb-3 text-xs text-faint">
            <AgentPicker options={options} choice={choice} />
            <div className="flex shrink-0 items-center gap-1">
              {!compact && (
                <span className="mr-3">
                  <kbd>Ctrl</kbd> <kbd>Enter</kbd> to send
                </span>
              )}
              <Usage
                messages={messages}
                agent={choice?.agent}
                chat={chat ?? messages?.find((message) => message.chatId)?.chatId ?? null}
              />
              <History
                project={project}
                shown={chat ?? messages?.find((message) => message.chatId)?.chatId ?? null}
                open={historyOpen}
                setOpen={setHistoryOpen}
                disabled={busy}
                onPick={(id) => {
                  setHistoryOpen(false);
                  open(id);
                }}
              />
              <button
                onClick={() => void start()}
                disabled={busy || messages?.length === 0}
                title="New chat (Ctrl+N). This one stays in the earlier chats."
                aria-label="New chat"
                className="rounded p-1 transition-colors hover:text-text disabled:opacity-40 disabled:hover:text-faint"
              >
                <Icon name="compose" className="size-4" />
              </button>
            </div>
          </div>
        </div>
      </div>

      {dragging && (
        <div className="pointer-events-none absolute inset-3 flex items-center justify-center rounded-xl border border-dashed border-text bg-black/80 text-base">
          Attach to your message
        </div>
      )}
    </div>
  );
}

/** File names as small chips; with `onRemove`, each has an × to take it off again. */
function FileChips({
  names,
  onRemove,
  className = "",
}: {
  names: string[];
  onRemove?: (index: number) => void;
  className?: string;
}) {
  return (
    <div className={`flex flex-wrap gap-1.5 ${className}`}>
      {names.map((name, index) => (
        <span
          key={`${name}-${index}`}
          className={`flex max-w-full animate-pop items-center gap-1 rounded-lg bg-hover py-1 text-xs text-muted ${
            onRemove ? "pr-1 pl-2.5" : "px-2.5"
          }`}
        >
          <span className="truncate">{name}</span>
          {onRemove && (
            <button
              onClick={() => onRemove(index)}
              aria-label={`Remove ${name}`}
              className="rounded px-1 transition-colors hover:text-text"
            >
              ×
            </button>
          )}
        </span>
      ))}
    </div>
  );
}

function Answer({ text }: { text: string }) {
  return (
    <div className="markdown animate-rise">
      <Markdown remarkPlugins={[remarkGfm]}>{text}</Markdown>
    </div>
  );
}

/**
 * What the agent is doing while it answers: its last few steps, the newest pulsing; "Thinking…"
 * before the first.
 */
function Steps({ steps }: { steps: string[] }) {
  if (steps.length === 0) return <p className="animate-pulse text-faint">Thinking…</p>;
  const shown = steps.slice(-3);
  return (
    <ul className="flex flex-col gap-1 text-sm text-faint">
      {shown.map((step, index) => (
        <li
          key={steps.length - shown.length + index}
          className={`animate-rise truncate ${index === shown.length - 1 ? "animate-pulse text-muted" : ""}`}
        >
          {step}
        </li>
      ))}
    </ul>
  );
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
  messages,
  agent,
  chat,
}: {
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
      `Each message in this chat sends about ${tokens.toLocaleString()} tokens. A new chat starts small again.`,
    week &&
      agent &&
      `${Math.round(week.percent)}% of this week's ${AGENT_NAMES[agent]} limit used${resets ? `; it starts over ${resets}` : ""}.`,
  ]
    .filter(Boolean)
    .join("\n");
  return (
    <span className="mr-1 flex cursor-default items-center gap-1 tabular-nums">
      {cache && <CacheFlame cache={cache} />}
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
function CacheFlame({ cache }: { cache: ChatCache }) {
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
    ? `Cached: the last answer read ${share}% of this chat from the agent's cache. A message in the next ${minutes} min costs far less.`
    : minutes > 0
      ? `Not cached: the last answer read only ${share}% of this chat from the agent's cache.`
      : "Not cached any more: the cache ran out, so the next message reads the whole chat at full cost.";
  return (
    <span title={title} className={`transition-opacity ${lit ? "" : "opacity-40 grayscale"}`}>
      <Icon name="cache" className="size-3.5" />
    </span>
  );
}

/** The earlier chats, to go back to one. */
function History({
  project,
  shown,
  open,
  setOpen,
  disabled,
  onPick,
}: {
  project: string | null;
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

  useEffect(() => {
    if (!open) return;
    setError(null);
    chatList(project).then(setChats, (reason) => setError(String(reason)));
    const close = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    window.addEventListener("pointerdown", close);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("pointerdown", close);
      window.removeEventListener("keydown", onKey);
    };
  }, [open, project, setOpen]);

  return (
    <div ref={root} className="relative">
      <button
        onClick={() => setOpen(!open)}
        disabled={disabled}
        title="Earlier chats (Ctrl+H)"
        aria-label="Earlier chats"
        className="rounded p-1 transition-colors hover:text-text disabled:opacity-40 disabled:hover:text-faint"
      >
        <Icon name="history" className="size-4" />
      </button>
      {open && (
        <div className="absolute right-0 bottom-full z-10 mb-2 max-h-80 w-72 animate-pop overflow-y-auto rounded-xl border border-line bg-raised p-1.5 text-sm text-text shadow-2xl shadow-black">
          {error && <p className="px-2.5 py-1.5 text-muted">{error}</p>}
          {chats?.length === 0 && <p className="px-2.5 py-1.5 text-muted">No chats yet.</p>}
          {chats?.map((item) => (
            <button
              key={item.id}
              onClick={() => onPick(item.id)}
              className={`flex w-full items-baseline gap-3 rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-hover ${
                item.id === shown ? "bg-hover" : "text-muted"
              }`}
            >
              <span className="min-w-0 flex-1 truncate">{item.title || "Files"}</span>
              <span className="shrink-0 text-xs text-faint">{when(item.updatedAt)}</span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

/** A time as "14:02" today, otherwise "5 Dec". */
function when(iso: string): string {
  const date = new Date(iso);
  return date.toDateString() === new Date().toDateString()
    ? date.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" })
    : date.toLocaleDateString(undefined, { day: "numeric", month: "short" });
}

/** The agent and model under the chat box; clicking it lists the others to pick from. */
function AgentPicker({ options, choice }: { options: AgentOption[] | null; choice: AgentChoice | null }) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const close = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    window.addEventListener("pointerdown", close);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("pointerdown", close);
      window.removeEventListener("keydown", onKey);
    };
  }, [open]);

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

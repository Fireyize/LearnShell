import { useEffect, useLayoutEffect, useRef, useState } from "react";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { setAgentChoice, useAgentChoice, type AgentChoice, type AgentOption } from "../lib/agentChoice";
import { useChat } from "../lib/chats";
import { AGENT_NAMES, checkAttachments, pasteAttachment, type Attachment } from "../lib/commands";
import { useFileDrop } from "../lib/useFileDrop";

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
  const { messages, reply, error, send } = useChat(project);
  const { options, choice } = useAgentChoice();
  const [draft, setDraft] = useState("");
  const [files, setFiles] = useState<Attachment[]>([]);
  /** Why files the learner just added can't be attached. */
  const [problems, setProblems] = useState<string[]>([]);
  const scroller = useRef<HTMLDivElement>(null);
  const stick = useRef(true);
  const busy = reply !== null;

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
  }, [messages, reply, error]);

  // Another chat opens at its newest message, and files meant for this one stay behind.
  useEffect(() => {
    stick.current = true;
    setFiles([]);
    setProblems([]);
  }, [project]);

  const width = compact ? "px-4" : "mx-auto w-full max-w-3xl px-8";

  return (
    <div data-drop="chat" className="relative flex h-full flex-col">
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
          {reply === "" && <p className="animate-pulse text-faint">Thinking…</p>}
          {reply && <Answer text={reply} />}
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
            className={`block w-full resize-none bg-transparent px-4 pt-3.5 outline-none placeholder:text-faint ${
              compact ? "min-h-16" : "min-h-20 text-base"
            }`}
          />
          <div className="flex items-center justify-between gap-3 px-4 pb-3 text-xs text-faint">
            <AgentPicker options={options} choice={choice} />
            {!compact && (
              <span className="shrink-0">
                <kbd>Ctrl</kbd> <kbd>Enter</kbd> to send
              </span>
            )}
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

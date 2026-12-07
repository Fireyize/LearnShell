import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { useLibrary } from "../data/library";
import { useAgentChoice } from "../lib/agentChoice";
import { useChat } from "../lib/chats";
import {
  attachmentImage,
  chatImages,
  chatList,
  checkAttachments,
  pasteAttachment,
  type Attachment,
  type ChatMessage,
} from "../lib/commands";
import { useDictation } from "../lib/dictation";
import { splitRule, type Scope } from "../lib/rules";
import { useFileDrop } from "../lib/useFileDrop";
import { AgentMarkdown, VisualAccent } from "./AgentMarkdown";
import { ChatBar, chatHotkey } from "./ChatBar";
import { ImageView } from "./ImageView";
import { RuleCard, ruleHotkey } from "./RuleCard";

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
  const accent = useLibrary().projectById(project ?? "")?.color;
  const { options, choice } = useAgentChoice();
  const [draft, setDraft] = useState("");
  const [files, setFiles] = useState<Attachment[]>([]);
  /** Why files the learner just added can't be attached. */
  const [problems, setProblems] = useState<string[]>([]);
  const [historyOpen, setHistoryOpen] = useState(false);
  const box = useRef<HTMLTextAreaElement>(null);
  const dictation = useDictation(box);
  const scroller = useRef<HTMLDivElement>(null);
  const stick = useRef(true);
  const busy = reply !== null;
  const place: Scope = project ? "project" : "general";

  const list = useCallback(() => chatList(project), [project]);
  // Ctrl+N starts a new chat, Ctrl+H shows the earlier ones, Ctrl+M dictates, and Ctrl+S or Ctrl+D
  // saves or dismisses a proposed rule, while working in this chat.
  const onChatKey = (event: React.KeyboardEvent) =>
    chatHotkey(
      event,
      busy,
      () => void start(),
      () => setHistoryOpen((value) => !value),
      dictation.toggle,
    ) || ruleHotkey(event, messages, place);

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
        <VisualAccent value={accent}>
          <div className={`flex flex-col leading-relaxed ${width} ${compact ? "gap-4 py-5" : "gap-6 py-10 text-base"}`}>
            {messages?.map((message, index) =>
              message.author === "you" ? (
                <div key={index} className="ml-auto flex max-w-[85%] animate-rise flex-col items-end gap-1.5">
                  {message.files.length > 0 && <SentFiles project={project} message={message} />}
                  {message.text && (
                    <p className="rounded-2xl bg-hover px-4 py-2.5 whitespace-pre-wrap">{message.text}</p>
                  )}
                </div>
              ) : (
                <AgentMessage key={index} message={message} place={place} last={index === messages.length - 1} />
              ),
            )}
            {reply && <Answer text={splitRule(reply).text} streaming />}
            {reply !== null && <Steps steps={steps} />}
            {error && <p className="animate-rise text-muted">{error}</p>}
          </div>
        </VisualAccent>
      </div>
      <div className={`${width} ${compact ? "pb-4" : "pb-8"}`}>
        <div className="rounded-2xl border border-line bg-raised transition-colors focus-within:border-line-strong">
          {files.length > 0 && (
            <div className="px-3 pt-3">
              <Files
                files={files.map(shownOf)}
                onRemove={(index) => setFiles((current) => current.filter((_, at) => at !== index))}
              />
            </div>
          )}
          {problems.map((problem) => (
            <p key={problem} className="animate-rise px-4 pt-2.5 text-xs text-muted">
              {problem}
            </p>
          ))}
          {dictation.line && <p className="animate-rise px-4 pt-2.5 text-xs text-muted">{dictation.line}</p>}
          <textarea
            ref={box}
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
              if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
                event.preventDefault();
                submit();
              }
            }}
            placeholder={placeholder}
            className={`block field-sizing-content w-full resize-none overflow-y-auto bg-transparent px-4 pt-3.5 outline-none placeholder:text-faint ${
              compact ? "max-h-[45vh] min-h-16" : "max-h-[40vh] min-h-20 text-base"
            }`}
          />
          <ChatBar
            talk="chat"
            options={options}
            choice={choice}
            messages={messages}
            shown={chat ?? messages?.find((message) => message.chatId)?.chatId ?? null}
            list={list}
            busy={busy}
            historyOpen={historyOpen}
            setHistoryOpen={setHistoryOpen}
            onOpen={open}
            onStart={() => void start()}
            dictation={dictation}
          >
            {!compact && (
              <span className="mr-3">
                <kbd>Enter</kbd> to send
              </span>
            )}
          </ChatBar>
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

/** An attached file: its name, and where its picture loads from if it's one. */
interface Shown {
  name: string;
  image: string | null;
}

function shownOf(file: Attachment): Shown {
  return { name: file.name, image: attachmentImage(file) };
}

/** A sent message's files, with the pictures that are still in the chat's folder. */
function SentFiles({ project, message }: { project: string | null; message: ChatMessage }) {
  const [images, setImages] = useState<(string | null)[]>([]);
  const { attached, files } = message;
  useEffect(() => {
    if (attached) return;
    let current = true;
    chatImages(project, files).then(
      (found) => current && setImages(found),
      () => {},
    );
    return () => {
      current = false;
    };
  }, [project, attached, files]);
  const shown = attached ? attached.map(shownOf) : files.map((name, index) => ({ name, image: images[index] ?? null }));
  return <Files files={shown} className="justify-end" />;
}

/**
 * Files as small pictures, or as name chips when they aren't pictures; with `onRemove`, each has an
 * × to take it off again.
 */
function Files({
  files,
  onRemove,
  className = "",
}: {
  files: Shown[];
  onRemove?: (index: number) => void;
  className?: string;
}) {
  return (
    <div className={`flex flex-wrap items-end gap-1.5 ${className}`}>
      {files.map((file, index) => (
        <FileTile key={`${file.name}-${index}`} file={file} onRemove={onRemove && (() => onRemove(index))} />
      ))}
    </div>
  );
}

function FileTile({ file, onRemove }: { file: Shown; onRemove?: () => void }) {
  // A picture that won't load shows its name instead.
  const [broken, setBroken] = useState(false);
  const [large, setLarge] = useState(false);
  const remove = onRemove && (
    <button
      onClick={onRemove}
      aria-label={`Remove ${file.name}`}
      className="rounded px-1 transition-colors hover:text-text"
    >
      ×
    </button>
  );
  if (file.image && !broken) {
    return (
      <span className="relative animate-pop">
        <button onClick={() => setLarge(true)} aria-label={`Show ${file.name} bigger`} className="block">
          <img
            src={file.image}
            alt={file.name}
            onError={() => setBroken(true)}
            className="block h-16 max-w-40 rounded-lg border border-line object-cover"
          />
        </button>
        {large && <ImageView src={file.image} alt={file.name} onClose={() => setLarge(false)} />}
        {remove && <span className="absolute top-1 right-1 rounded-md bg-black/70 text-xs text-muted">{remove}</span>}
      </span>
    );
  }
  return (
    <span
      className={`flex max-w-full animate-pop items-center gap-1 rounded-lg bg-hover py-1 text-xs text-muted ${
        remove ? "pr-1 pl-2.5" : "px-2.5"
      }`}
    >
      <span className="truncate">{file.name}</span>
      {remove}
    </span>
  );
}

/** An agent's answer, and the rule it proposes, if any. */
function AgentMessage({ message, place, last }: { message: ChatMessage; place: Scope; last: boolean }) {
  const { text, rule } = splitRule(message.text);
  return (
    <>
      {text && <Answer text={text} />}
      {rule && <RuleCard message={message} rule={rule} place={place} active={last} />}
    </>
  );
}

function Answer({ text, streaming = false }: { text: string; streaming?: boolean }) {
  return <AgentMarkdown text={text} streaming={streaming} className="animate-rise" />;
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

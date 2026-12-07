import "katex/dist/katex.min.css";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { AgentMarkdown, VisualAccent } from "../components/AgentMarkdown";
import { ChatBar, chatHotkey } from "../components/ChatBar";
import { LessonMap, useMapToggle } from "../components/LessonMap";
import { RuleCard, ruleHotkey } from "../components/RuleCard";
import { useLibrary } from "../data/library";
import type { Project } from "../data/sample";
import { useAgentChoice } from "../lib/agentChoice";
import { useLesson } from "../lib/chats";
import { lessonList, type ChatMessage, type Prerequisite } from "../lib/commands";
import { useDictation } from "../lib/dictation";
import { answerText, DONT_KNOW, splitLesson, type Question } from "../lib/question";
import { splitRule } from "../lib/rules";
import type { OpenLesson } from "../view";

interface LessonViewProps {
  lesson: OpenLesson;
}

/** How close to the bottom counts as reading the newest text, so new text keeps it in view. */
const STICK_PX = 80;

/**
 * A lesson fills the whole window: only the teaching, the questions and the learner's answers. Like
 * a chat, an idea keeps its earlier lessons to go back to.
 */
export function LessonView({ lesson }: LessonViewProps) {
  const project = useLibrary().projectById(lesson.project);
  const buildsOn = useMemo(() => prerequisites(project, lesson.title), [project, lesson.title]);
  const idea = project?.ideas.find((candidate) => candidate.label === lesson.title);
  const [mapOpen, setMapOpen] = useMapToggle(idea !== undefined);
  const { messages, reply, error, chat, send, open: openEarlier, start } = useLesson(
    lesson.project,
    lesson.title,
    buildsOn,
  );
  const { options, choice } = useAgentChoice();
  const list = useCallback(() => lessonList(lesson.project, lesson.title), [lesson.project, lesson.title]);
  const [historyOpen, setHistoryOpen] = useState(false);
  const [draft, setDraft] = useState("");
  const [pick, setPick] = useState<string | null>(null);
  const input = useRef<HTMLTextAreaElement>(null);
  const dictation = useDictation(input);
  const scroller = useRef<HTMLDivElement>(null);
  const stick = useRef(true);
  const busy = reply !== null;

  const last = messages?.at(-1);
  // The question waiting for the learner's answer, if there is one.
  const open = useMemo(
    () => (!busy && last?.author === "agent" ? splitLesson(splitRule(last.text).text).question : null),
    [busy, last],
  );
  const answers = useMemo(() => (open?.kind === "choice" ? [...open.answers, DONT_KNOW] : []), [open]);
  // The learner's last message got no answer, or the lesson never started: offer to try again.
  const stuck = error !== null && !busy && (messages?.length === 0 || last?.author === "you");

  // A new lesson starts by itself once it's loaded and an agent is found.
  useEffect(() => {
    if (messages?.length === 0 && reply === null && error === null && choice) {
      send(null, choice.agent, choice.model);
    }
  }, [messages, reply, error, choice, send]);

  // Ctrl+N starts a new lesson, Ctrl+H shows the earlier ones, Ctrl+M dictates into the answer, and
  // Ctrl+S or Ctrl+D saves or dismisses a proposed rule; the lesson fills the window.
  const dictate = dictation.toggle;
  useEffect(() => {
    const onKey = (event: KeyboardEvent) =>
      chatHotkey(
        event,
        busy,
        () => void start(),
        () => setHistoryOpen((value) => !value),
        dictate,
      ) || ruleHotkey(event, messages, "lesson");
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [busy, start, dictate, messages]);

  // Another lesson opens at its newest message.
  useEffect(() => {
    stick.current = true;
  }, [chat]);

  // A new question starts with nothing picked.
  useEffect(() => setPick(null), [last?.id]);

  // An open question goes straight to the answer box; a multiple choice one waits for a pick, so
  // the number keys pick instead of typing.
  useEffect(() => {
    if (open?.kind === "open") input.current?.focus();
    else if (open?.kind === "choice") input.current?.blur();
  }, [open?.kind, last?.id]);

  // Number keys pick an answer, unless the learner is typing.
  useEffect(() => {
    if (answers.length === 0) return;
    const onKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement;
      if (target.tagName === "TEXTAREA" || target.tagName === "INPUT" || event.ctrlKey || event.altKey) return;
      const answer = answers[Number(event.key) - 1];
      if (answer !== undefined) {
        event.preventDefault();
        setPick(answer);
        input.current?.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [answers]);

  // Keep the newest text in view while it arrives, unless the learner scrolled up to read.
  useLayoutEffect(() => {
    const element = scroller.current;
    if (element && stick.current) element.scrollTop = element.scrollHeight;
  }, [messages, reply, error, pick]);

  const submit = () => {
    const text = answerText(pick, draft);
    if (!text || busy || !choice) return;
    setDraft("");
    setPick(null);
    stick.current = true;
    send(text, choice.agent, choice.model);
  };

  const placeholder =
    open?.kind === "choice"
      ? pick
        ? "Why this answer?"
        : "Pick an answer, then say why"
      : open?.kind === "open"
        ? "Your answer, and why you think so"
        : "Ask anything about this";

  return (
    <section className="fixed inset-0 z-10 flex animate-fade flex-col overflow-hidden bg-bg">
      {/* A fixed height, so the map slides in right under it. */}
      <div className="flex h-10 shrink-0 items-center justify-between px-5 text-xs text-faint">
        <span>{project ? `${project.name} · ${lesson.title}` : lesson.title}</span>
        <span className="flex items-center gap-4">
          {idea && (
            <button
              onClick={() => setMapOpen((value) => !value)}
              className={`transition-colors hover:text-text ${mapOpen ? "text-text" : ""}`}
            >
              Map <kbd>N</kbd>
            </button>
          )}
          <span>
            <kbd>Esc</kbd> to leave
          </span>
        </span>
      </div>

      <div
        ref={scroller}
        onScroll={(event) => {
          const element = event.currentTarget;
          stick.current = element.scrollHeight - element.scrollTop - element.clientHeight < STICK_PX;
        }}
        className="flex-1 overflow-y-auto"
      >
        <VisualAccent value={project?.color}>
          <article className="mx-auto flex max-w-2xl flex-col gap-6 px-8 pt-6 pb-10 text-base leading-[1.7]">
            {messages?.map((message) =>
              message.author === "you" ? (
                <p
                  key={message.id}
                  className="ml-auto max-w-[85%] animate-rise rounded-2xl bg-hover px-4 py-2.5 whitespace-pre-wrap"
                >
                  {message.text}
                </p>
              ) : (
                <Teaching
                  key={message.id}
                  text={message.text}
                  message={message}
                  last={message === last}
                  answers={message === last && open ? answers : null}
                  pick={pick}
                  onPick={(answer) => {
                    setPick(answer);
                    input.current?.focus();
                  }}
                />
              ),
            )}
            {reply === "" && <p className="animate-pulse text-faint">Thinking…</p>}
            {reply && <Teaching text={reply} streaming answers={null} pick={null} onPick={() => {}} />}
            {error && (
              <p className="animate-rise text-muted">
                {error}
                {stuck && choice && (
                  <button
                    onClick={() => send(null, choice.agent, choice.model)}
                    className="ml-3 text-text underline decoration-line-strong underline-offset-2"
                  >
                    Try again
                  </button>
                )}
              </p>
            )}
          </article>
        </VisualAccent>
      </div>

      <div className="mx-auto w-full max-w-2xl px-8 pb-6">
        <div className="rounded-2xl border border-line bg-raised transition-colors focus-within:border-line-strong">
          {dictation.line && <p className="animate-rise px-4 pt-2.5 text-xs text-muted">{dictation.line}</p>}
          <textarea
            ref={input}
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
                event.preventDefault();
                submit();
              }
            }}
            placeholder={placeholder}
            className="block min-h-24 w-full resize-none bg-transparent px-4 pt-3.5 outline-none placeholder:text-faint"
          />
          <ChatBar
            talk="lesson"
            options={options}
            choice={choice}
            messages={messages}
            shown={chat ?? messages?.find((message) => message.chatId)?.chatId ?? null}
            list={list}
            busy={busy}
            historyOpen={historyOpen}
            setHistoryOpen={setHistoryOpen}
            onOpen={openEarlier}
            onStart={() => void start()}
            dictation={dictation}
          />
        </div>
        <div className="mt-2 flex justify-end gap-4 text-xs text-faint">
          {answers.length > 0 && (
            <span>
              <kbd>1</kbd>–<kbd>{answers.length}</kbd> to pick
            </span>
          )}
          <span>
            <kbd>Ctrl+M</kbd> to dictate
          </span>
          <span>
            <kbd>Enter</kbd> to send
          </span>
        </div>
      </div>
      {idea && <LessonMap project={lesson.project} idea={idea.id} open={mapOpen} />}
    </section>
  );
}

interface TeachingProps {
  text: string;
  /** The message is still arriving. */
  streaming?: boolean;
  /** The saved message, once it's whole; the rule it proposes can then be saved. */
  message?: ChatMessage;
  /** Whether it's the newest message, whose rule the hotkeys act on. */
  last?: boolean;
  /** The answers to pick from while the question waits for the learner; `null` otherwise. */
  answers: string[] | null;
  pick: string | null;
  onPick: (answer: string) => void;
}

/** One message from the teacher: the teaching, the rule it proposes, then its question. */
function Teaching({ text, streaming = false, message, last = false, answers, pick, onPick }: TeachingProps) {
  const { text: shown, rule } = splitRule(text);
  const { teaching, question } = splitLesson(shown);
  return (
    <div className="flex animate-rise flex-col gap-5">
      {teaching && <Rich text={teaching} streaming={streaming} />}
      {rule && message && <RuleCard message={message} rule={rule} place="lesson" active={last} />}
      {question && <QuestionCard question={question} answers={answers} pick={pick} onPick={onPick} />}
    </div>
  );
}

function QuestionCard({
  question,
  answers,
  pick,
  onPick,
}: Pick<TeachingProps, "answers" | "pick" | "onPick"> & { question: Question }) {
  const shown = answers ?? (question.kind === "choice" ? question.answers : []);
  return (
    <div className={`rounded-xl border border-line p-4 ${answers ? "bg-raised" : ""}`}>
      <div className={answers ? "font-medium" : "text-muted"}>
        <Rich text={question.prompt} />
      </div>
      {shown.length > 0 && (
        <div className="mt-3.5 flex flex-col gap-2">
          {shown.map((answer, index) =>
            answers ? (
              <button
                key={answer}
                onClick={() => onPick(answer)}
                className={`flex items-baseline gap-3 rounded-lg border px-3 py-2 text-left transition-colors hover:bg-hover ${
                  answer === pick ? "border-line-strong bg-hover" : "border-line"
                } ${answer === DONT_KNOW ? "border-dashed text-muted" : ""}`}
              >
                <kbd className="shrink-0">{index + 1}</kbd>
                <Rich text={answer} />
              </button>
            ) : (
              <div key={answer} className="px-3 text-sm text-faint">
                <Rich text={answer} />
              </div>
            ),
          )}
        </div>
      )}
    </div>
  );
}

/** Markdown with math, as the teacher writes it. */
function Rich({ text, streaming = false }: { text: string; streaming?: boolean }) {
  return <AgentMarkdown text={displayMathOnOwnLines(text)} math streaming={streaming} />;
}

/** Agents often write a display formula as `$$…$$` on one line, which Markdown reads as inline. */
function displayMathOnOwnLines(text: string): string {
  return text.replace(/^[ \t]*\$\$([^\n]+?)\$\$[ \t]*$/gm, (_, formula: string) => `$$\n${formula}\n$$`);
}

/** The ideas `title` builds on, with how well each is held, for the teacher. */
function prerequisites(project: Project | undefined, title: string): Prerequisite[] {
  const idea = project?.ideas.find((candidate) => candidate.label === title);
  if (!project || !idea) return [];
  return project.edges.flatMap(([before, after]) => {
    const prerequisite = after === idea.id ? project.ideas.find((candidate) => candidate.id === before) : undefined;
    return prerequisite ? [{ title: prerequisite.label, state: prerequisite.state }] : [];
  });
}

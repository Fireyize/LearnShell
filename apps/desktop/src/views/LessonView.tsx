import "katex/dist/katex.min.css";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import Markdown from "react-markdown";
import rehypeKatex from "rehype-katex";
import remarkGfm from "remark-gfm";
import remarkMath from "remark-math";
import { useLibrary } from "../data/library";
import type { Project } from "../data/sample";
import { useAgentChoice } from "../lib/agentChoice";
import { useLesson } from "../lib/chats";
import type { Prerequisite } from "../lib/commands";
import { answerText, DONT_KNOW, splitLesson, type Question } from "../lib/question";
import type { OpenLesson } from "../view";

interface LessonViewProps {
  lesson: OpenLesson;
}

/** How close to the bottom counts as reading the newest text, so new text keeps it in view. */
const STICK_PX = 80;

/** A lesson fills the whole window: only the teaching, the questions and the learner's answers. */
export function LessonView({ lesson }: LessonViewProps) {
  const project = useLibrary().projectById(lesson.project);
  const buildsOn = useMemo(() => prerequisites(project, lesson.title), [project, lesson.title]);
  const { messages, reply, error, send } = useLesson(lesson.project, lesson.title, buildsOn);
  const { options, choice } = useAgentChoice();
  const [draft, setDraft] = useState("");
  const [pick, setPick] = useState<string | null>(null);
  const listening = useHeldKey("Alt");
  const input = useRef<HTMLTextAreaElement>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const stick = useRef(true);
  const busy = reply !== null;

  const last = messages?.at(-1);
  // The question waiting for the learner's answer, if there is one.
  const open = useMemo(
    () => (!busy && last?.author === "agent" ? splitLesson(last.text).question : null),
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
    <section className="fixed inset-0 z-10 flex animate-fade flex-col bg-bg">
      <div className="flex items-center justify-between px-5 py-3 text-xs text-faint">
        <span>{project ? `${project.name} · ${lesson.title}` : lesson.title}</span>
        <span>
          <kbd>Esc</kbd> to leave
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
          {reply && <Teaching text={reply} answers={null} pick={null} onPick={() => {}} />}
          {options && !choice && (
            <p className="text-muted">No agent found. Install Claude Code or Codex and sign in.</p>
          )}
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
      </div>

      <div className="mx-auto w-full max-w-2xl px-8 pb-6">
        <textarea
          ref={input}
          value={draft}
          onChange={(event) => setDraft(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
              event.preventDefault();
              submit();
            }
          }}
          placeholder={placeholder}
          className="min-h-24 w-full resize-none rounded-lg border border-line bg-raised px-3.5 py-3 outline-none placeholder:text-faint focus:border-line-strong"
        />
        <div className="mt-2 flex justify-end gap-4 text-xs text-faint">
          {answers.length > 0 && (
            <span>
              <kbd>1</kbd>–<kbd>{answers.length}</kbd> to pick
            </span>
          )}
          {listening ? (
            <span className="text-text">● Listening…</span>
          ) : (
            <span>
              Hold <kbd>Alt</kbd> to dictate
            </span>
          )}
          <span>
            <kbd>Ctrl</kbd> <kbd>Enter</kbd> to send
          </span>
        </div>
      </div>
    </section>
  );
}

interface TeachingProps {
  text: string;
  /** The answers to pick from while the question waits for the learner; `null` otherwise. */
  answers: string[] | null;
  pick: string | null;
  onPick: (answer: string) => void;
}

/** One message from the teacher: the teaching, then its question. */
function Teaching({ text, answers, pick, onPick }: TeachingProps) {
  const { teaching, question } = splitLesson(text);
  return (
    <div className="flex animate-rise flex-col gap-5">
      {teaching && <Rich text={teaching} />}
      {question && <QuestionCard question={question} answers={answers} pick={pick} onPick={onPick} />}
    </div>
  );
}

function QuestionCard({ question, answers, pick, onPick }: Omit<TeachingProps, "text"> & { question: Question }) {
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
function Rich({ text }: { text: string }) {
  return (
    <div className="markdown">
      <Markdown remarkPlugins={[remarkGfm, remarkMath]} rehypePlugins={[rehypeKatex]}>
        {displayMathOnOwnLines(text)}
      </Markdown>
    </div>
  );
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

/** True while `key` is held down. */
function useHeldKey(key: string): boolean {
  const [held, setHeld] = useState(false);
  useEffect(() => {
    const down = (event: KeyboardEvent) => {
      if (event.key === key) {
        event.preventDefault();
        setHeld(true);
      }
    };
    const up = (event: KeyboardEvent) => {
      if (event.key === key) setHeld(false);
    };
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    return () => {
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
    };
  }, [key]);
  return held;
}

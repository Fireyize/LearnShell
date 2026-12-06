import { ArrowLeft } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { LESSON_TEXT, projectById } from "../data/sample";
import type { OpenLesson } from "../view";

interface LessonViewProps {
  lesson: OpenLesson;
  onLeave: () => void;
}

/** A lesson fills the whole window: only the material and the answer box. */
export function LessonView({ lesson, onLeave }: LessonViewProps) {
  const text = LESSON_TEXT[lesson.title] ?? {
    paragraphs: [`The lesson on ${lesson.title} starts here.`],
    question: "The agent's first question appears here.",
  };
  const [answers, setAnswers] = useState<string[]>([]);
  const [draft, setDraft] = useState("");
  const listening = useHeldKey("Alt");
  const input = useRef<HTMLTextAreaElement>(null);

  useEffect(() => input.current?.focus(), []);

  const send = () => {
    const answer = draft.trim();
    if (!answer) return;
    setAnswers((previous) => [...previous, answer]);
    setDraft("");
  };

  return (
    <section className="fixed inset-0 z-10 flex animate-fade flex-col bg-bg">
      <div className="flex items-center justify-between px-3 py-2 text-xs text-faint">
        <span className="flex items-center gap-2">
          <button
            type="button"
            onClick={onLeave}
            aria-label="Back"
            className="flex size-8 items-center justify-center rounded-md text-muted transition-colors hover:bg-hover hover:text-text"
          >
            <ArrowLeft className="size-4" />
          </button>
          {projectById(lesson.project).name} · {lesson.title}
        </span>
        <span>
          <kbd>Esc</kbd> to leave
        </span>
      </div>

      <div className="flex-1 overflow-y-auto">
        <article className="mx-auto max-w-2xl px-8 pt-6 pb-10 text-base leading-[1.7]">
          {text.paragraphs.map((paragraph) => (
            <p key={paragraph} className="mb-3.5">
              {paragraph}
            </p>
          ))}
          <p className="mt-6 border-t border-line pt-5 font-medium">{text.question}</p>
          {answers.map((answer) => (
            <p key={answer} className="mt-5 rounded-lg border border-line bg-raised px-4 py-3 text-muted">
              {answer}
            </p>
          ))}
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
              send();
            }
          }}
          placeholder="Your answer, and why you think so"
          className="min-h-24 w-full resize-none rounded-lg border border-line bg-raised px-3.5 py-3 outline-none placeholder:text-faint focus:border-line-strong"
        />
        <div className="mt-2 flex justify-end gap-4 text-xs text-faint">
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

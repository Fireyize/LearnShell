import { useCallback, useEffect, useState } from "react";
import type { Idea } from "../data/sample";
import { Icon } from "../icons/Icon";
import { pickLesson, startLesson } from "../lib/chats";
import { lessonList, type ChatSummary, type Source } from "../lib/commands";
import { STATE_COLOR, STATE_LABEL } from "../lib/ideaStates";
import { SOURCE_ICON } from "../lib/sourceKinds";
import type { OpenLesson } from "../view";
import { UNTITLED, when } from "./ChatBar";
import { InnerMapView } from "./InnerMapView";

interface IdeaViewProps {
  project: string;
  idea: Idea;
  /** The project's sources. */
  sources: Source[];
  /** Whether Enter starts a lesson: not while a lesson covers the page. */
  active: boolean;
  /** Back to the graph. */
  onClose: () => void;
  /** Opens a source, marking `find` in it. */
  onOpenSource: (source: string, find: string) => void;
  onOpenLesson: (lesson: OpenLesson) => void;
}

/**
 * One idea where the graph usually is: its state, its inner map, the sources it was built from and
 * its earlier lessons. Nothing here calls the agent until the learner starts a lesson.
 */
export function IdeaView({ project, idea, sources, active, onClose, onOpenSource, onOpenLesson }: IdeaViewProps) {
  const [lessons, setLessons] = useState<ChatSummary[]>([]);
  const found = (idea.sources ?? []).flatMap((id) => sources.filter((source) => source.id === id));

  // Loaded again when a lesson closes, which may have added one.
  useEffect(() => {
    if (!active) return;
    let current = true;
    lessonList(project, idea.label).then(
      (list) => current && setLessons(list),
      () => current && setLessons([]),
    );
    return () => {
      current = false;
    };
  }, [project, idea.label, active]);

  const open = useCallback(
    (chat: string) => {
      pickLesson(project, idea.label, chat);
      onOpenLesson({ project, title: idea.label });
    },
    [project, idea.label, onOpenLesson],
  );
  const start = useCallback(async () => {
    await startLesson(project, idea.label);
    onOpenLesson({ project, title: idea.label });
  }, [project, idea.label, onOpenLesson]);

  // Enter starts a lesson, unless the learner is typing or a button has the focus.
  useEffect(() => {
    if (!active) return;
    const onKey = (event: KeyboardEvent) => {
      const target = event.target instanceof HTMLElement ? event.target : null;
      if (event.key !== "Enter" || event.ctrlKey || event.altKey || event.metaKey || event.shiftKey) return;
      if (target?.closest("input, textarea, select, button, a, [contenteditable]")) return;
      event.preventDefault();
      void start();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [active, start]);

  return (
    <div className="flex h-full flex-col">
      <div className="px-8 pt-4">
        <button
          onClick={onClose}
          className="mb-3 -ml-2 rounded-md px-2 py-1 text-sm text-muted transition-colors hover:bg-raised hover:text-text"
        >
          ← Back to the graph
        </button>
      </div>
      <header className="flex items-center gap-3 border-b border-line px-8 pb-4">
        <span className="size-2.5 shrink-0 rounded-full" style={{ background: STATE_COLOR[idea.state] }} />
        <div className="min-w-0 flex-1">
          <h2 className="truncate text-base font-medium">{idea.label}</h2>
          <p className="text-sm text-faint">{STATE_LABEL[idea.state]}</p>
        </div>
        <button
          onClick={() => void start()}
          className="flex shrink-0 items-center gap-2.5 rounded-md bg-text px-3 py-1.5 text-sm font-medium text-black transition-opacity hover:opacity-85"
        >
          Start lesson
          <kbd className="border-black/20! text-black/60!">Enter</kbd>
        </button>
      </header>
      <div className="flex min-h-0 flex-1">
        <div className="min-w-0 flex-1">
          <InnerMapView project={project} idea={idea.id} />
        </div>
        {(found.length > 0 || lessons.length > 0) && (
          <aside className="w-64 shrink-0 overflow-y-auto border-l border-line px-5 py-4 text-sm">
            {found.length > 0 && (
              <section className="mb-5">
                <h3 className="mb-1.5 text-xs text-faint">Sources</h3>
                <ul>
                  {found.map((source) => (
                    <li key={source.id}>
                      <button
                        onClick={() => onOpenSource(source.id, idea.label)}
                        className="-mx-2 flex w-[calc(100%+1rem)] items-center gap-2 rounded-md px-2 py-1.5 text-left text-muted transition-colors hover:bg-raised hover:text-text"
                      >
                        <Icon name={SOURCE_ICON[source.kind]} className="size-4 shrink-0" color="var(--faint)" />
                        <span className="truncate">{source.title}</span>
                      </button>
                    </li>
                  ))}
                </ul>
              </section>
            )}
            {lessons.length > 0 && (
              <section>
                <h3 className="mb-1.5 text-xs text-faint">Lessons</h3>
                <ul>
                  {lessons.map((lesson) => (
                    <li key={lesson.id}>
                      <button
                        onClick={() => open(lesson.id)}
                        className="-mx-2 flex w-[calc(100%+1rem)] items-baseline gap-3 rounded-md px-2 py-1.5 text-left text-muted transition-colors hover:bg-raised hover:text-text"
                      >
                        <span className="min-w-0 flex-1 truncate">{lesson.title || UNTITLED.lesson}</span>
                        <span className="shrink-0 text-xs text-faint">{when(lesson.updatedAt)}</span>
                      </button>
                    </li>
                  ))}
                </ul>
              </section>
            )}
          </aside>
        )}
      </div>
    </div>
  );
}

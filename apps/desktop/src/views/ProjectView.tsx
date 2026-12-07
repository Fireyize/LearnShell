import { Chat } from "../components/Chat";
import { ExamFacts } from "../components/ExamFacts";
import { ResizeHandle } from "../components/ResizeHandle";
import { IdeaGraph } from "../components/IdeaGraph";
import { IdeaView } from "../components/IdeaView";
import { SourceView } from "../components/SourceView";
import { useEffect } from "react";
import { Icon } from "../icons/Icon";
import type { Project } from "../data/sample";
import { tint } from "../lib/color";
import { pasteAttachment, type Source } from "../lib/commands";
import { addDays, relativeDays, shortDate, startOfToday } from "../lib/dates";
import { SOURCE_ICON } from "../lib/sourceKinds";
import { addFiles, addPasted, useSources } from "../lib/sources";
import { useFileDrop } from "../lib/useFileDrop";
import { usePanelWidth } from "../lib/usePanelWidth";
import type { OpenLesson } from "../view";

interface ProjectViewProps {
  project: Project;
  /** The id of the idea open in place of the graph, if any. */
  idea?: string;
  /** The source open in place of the graph or the idea, if any. */
  source?: string;
  /** Words to mark in that source. */
  find?: string;
  /** Whether a lesson covers the page. */
  covered: boolean;
  onOpenIdea: (idea: string) => void;
  /** Back to the graph. */
  onCloseIdea: () => void;
  onOpenSource: (source: string, find?: string) => void;
  /**
   * Back to the idea or the graph under the source; `gone` when the source was deleted, so history
   * doesn't lead back to it.
   */
  onCloseSource: (gone: boolean) => void;
  onOpenLesson: (lesson: OpenLesson) => void;
}

export function ProjectView({
  project,
  idea: ideaId,
  source,
  find,
  covered,
  onOpenIdea,
  onCloseIdea,
  onOpenSource,
  onCloseSource,
  onOpenLesson,
}: ProjectViewProps) {
  const idea = project.ideas.find((candidate) => candidate.id === ideaId);
  const { sources, adding, problem } = useSources(project.id);
  const dragging = useFileDrop("sources", (paths) => void addFiles(project.id, paths));
  usePasteSources(project.id);
  const exam = project.exam;
  const chat = usePanelWidth("project-chat", 360, 280, 720, "left");

  return (
    <div className="flex h-full">
      <div data-drop="sources" className="relative flex min-w-0 flex-1 flex-col">
        {/* A faint card in the project's colour sets the header apart from the graph or source below. */}
        <header
          className="mx-4 mt-4 mb-2 flex items-start gap-3 rounded-xl px-4 py-4"
          style={{ background: tint(project.color, 8) }}
        >
          <Icon name={project.icon} className="mt-1 size-5 shrink-0" color={project.color} />
          <div className="min-w-0">
            <h1 className="text-xl font-semibold tracking-tight">{project.name}</h1>
            {exam ? (
              <>
                <p className="mt-0.5 mb-3">
                  Exam {shortDate(addDays(startOfToday(), exam.inDays))} · {relativeDays(exam.inDays)}
                </p>
                <div className="text-sm">
                  <ExamFacts exam={exam} color={project.color} inline />
                </div>
              </>
            ) : (
              <p className="mt-0.5 text-muted">{project.goal}</p>
            )}
          </div>
        </header>

        <div className="min-h-80 flex-1">
          {source ? (
            <SourceView
              key={`${source}/${find ?? ""}`}
              project={project.id}
              id={source}
              find={find}
              back={idea?.label}
              onClose={() => onCloseSource(false)}
              onDeleted={() => onCloseSource(true)}
            />
          ) : idea ? (
            <IdeaView
              key={idea.id}
              project={project.id}
              idea={idea}
              sources={sources}
              active={!covered}
              onClose={onCloseIdea}
              onOpenSource={onOpenSource}
              onOpenLesson={onOpenLesson}
            />
          ) : (
            <IdeaGraph
              project={project}
              sources={sources}
              onOpenIdea={(opened) => onOpenIdea(opened.id)}
              onOpenSource={onOpenSource}
            />
          )}
        </div>

        {(sources.length > 0 || adding > 0 || problem) && (
          <section className="max-h-56 shrink-0 overflow-y-auto border-t border-line px-8 py-4">
            <h2 className="mb-2 text-xs text-faint">Sources</h2>
            <ul className="grid grid-cols-2 gap-x-6">
              {sources.map((item) => {
                const open = item.id === source;
                return (
                  <li key={item.id}>
                    <button
                      // Clicking the open source again goes back to the graph.
                      onClick={() => (open ? onCloseSource(false) : onOpenSource(item.id))}
                      title={sourceTip(item)}
                      className={`-mx-2 flex w-[calc(100%+1rem)] items-center gap-2.5 rounded-md px-2 py-1.5 text-left transition-colors ${
                        open ? "bg-raised text-text" : "text-muted hover:bg-raised hover:text-text"
                      }`}
                    >
                      <Icon name={SOURCE_ICON[item.kind]} className="size-4 shrink-0" color="var(--faint)" />
                      <span className="truncate">{item.title}</span>
                    </button>
                  </li>
                );
              })}
              {adding > 0 && <li className="animate-pulse py-1.5 text-faint">Adding…</li>}
            </ul>
            {problem && <p className="mt-2 text-sm text-faint">{problem}</p>}
          </section>
        )}

        {dragging && (
          <div className="pointer-events-none absolute inset-3 flex items-center justify-center rounded-xl border border-dashed border-text bg-black/80 text-base">
            Add to {project.name}
          </div>
        )}
      </div>

      <aside className="relative shrink-0 border-l border-line" style={{ width: chat.width }}>
        <ResizeHandle edge="left" onPointerDown={chat.startDrag} />
        <Chat project={project.id} placeholder="Ask, or have it research" compact />
      </aside>
    </div>
  );
}

/** Where a source came from and how long it is, shown on hover. */
function sourceTip(source: Source): string {
  if (source.kind === "video" && source.chars < 200) return `${source.origin}
No transcript: paste it here to add it`;
  const length = `${source.chars.toLocaleString()} characters`;
  return source.origin ? `${source.origin}
${length}` : length;
}

/**
 * Ctrl+V on the project page, outside text fields and the chat, adds to the knowledge base: a web
 * address becomes that page, other text a note, and pasted files are added as files.
 */
function usePasteSources(project: string) {
  useEffect(() => {
    const onPaste = (event: ClipboardEvent) => {
      const target = event.target instanceof HTMLElement ? event.target : null;
      if (target?.closest("input, textarea, [contenteditable], [data-drop='chat']")) return;
      const data = event.clipboardData;
      if (!data) return;
      const files = [...data.files];
      const text = data.getData("text/plain");
      if (files.length > 0) {
        event.preventDefault();
        void Promise.all(files.map(pasteAttachment)).then((paths) => addFiles(project, paths));
      } else if (text.trim()) {
        event.preventDefault();
        void addPasted(project, text);
      }
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  }, [project]);
}

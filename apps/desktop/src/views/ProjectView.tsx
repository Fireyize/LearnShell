import { Chat } from "../components/Chat";
import { ExamFacts } from "../components/ExamFacts";
import { ResizeHandle } from "../components/ResizeHandle";
import { IdeaGraph } from "../components/IdeaGraph";
import { useEffect } from "react";
import { Icon, type IconName } from "../icons/Icon";
import type { Project } from "../data/sample";
import { pasteAttachment, type Source, type SourceKind } from "../lib/commands";
import { addDays, relativeDays, shortDate, startOfToday } from "../lib/dates";
import { addFiles, addPasted, removeSource, useSources } from "../lib/sources";
import { useFileDrop } from "../lib/useFileDrop";
import { usePanelWidth } from "../lib/usePanelWidth";
import type { OpenLesson } from "../view";

const SOURCE_ICON: Record<SourceKind, IconName> = {
  pdf: "page",
  slides: "slides",
  document: "notes",
  image: "image",
  video: "transcript",
  web: "chain",
  notes: "notes",
};

interface ProjectViewProps {
  project: Project;
  onOpenLesson: (lesson: OpenLesson) => void;
}

export function ProjectView({ project, onOpenLesson }: ProjectViewProps) {
  const { sources, adding, problem } = useSources(project.id);
  const dragging = useFileDrop("sources", (paths) => void addFiles(project.id, paths));
  usePasteSources(project.id);
  const exam = project.exam;
  const chat = usePanelWidth("project-chat", 360, 280, 720, "left");

  return (
    <div className="flex h-full">
      <div data-drop="sources" className="relative flex min-w-0 flex-1 flex-col">
        <header className="flex items-start gap-3 px-8 pt-7 pb-2">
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
          <IdeaGraph
            project={project}
            onOpenIdea={(idea) => onOpenLesson({ project: project.id, title: idea.label })}
          />
        </div>

        {(sources.length > 0 || adding > 0 || problem) && (
          <section className="max-h-56 shrink-0 overflow-y-auto border-t border-line px-8 py-4">
            <h2 className="mb-2 text-xs text-faint">Sources</h2>
            <ul className="grid grid-cols-2 gap-x-6">
              {sources.map((source) => (
                <li key={source.id} className="group flex items-center gap-2.5 py-1.5 text-muted">
                  <Icon name={SOURCE_ICON[source.kind]} className="size-4 shrink-0" color="var(--faint)" />
                  <span className="truncate" title={sourceTip(source)}>
                    {source.title}
                  </span>
                  <button
                    onClick={() => void removeSource(project.id, source.id)}
                    aria-label={`Remove ${source.title}`}
                    className="ml-auto rounded px-1 text-faint opacity-0 transition-opacity group-hover:opacity-100 hover:text-text"
                  >
                    ×
                  </button>
                </li>
              ))}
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

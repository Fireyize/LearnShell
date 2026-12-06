import type { LucideIcon } from "lucide-react";
import { FileText, NotebookPen, Presentation, Subtitles } from "lucide-react";
import { Chat } from "../components/Chat";
import { ResizeHandle } from "../components/ResizeHandle";
import { IdeaGraph } from "../components/IdeaGraph";
import { PROJECT_CHAT, type Project, type Source, type SourceKind } from "../data/sample";
import { addDays, relativeDays, shortDate, startOfToday } from "../lib/dates";
import { useFileDrop } from "../lib/useFileDrop";
import { usePanelWidth } from "../lib/usePanelWidth";
import type { OpenLesson } from "../view";

const SOURCE_ICON: Record<SourceKind, LucideIcon> = {
  pdf: FileText,
  slides: Presentation,
  transcript: Subtitles,
  notes: NotebookPen,
};

interface ProjectViewProps {
  project: Project;
  sources: Source[];
  onAddSources: (sources: Source[]) => void;
  onOpenLesson: (lesson: OpenLesson) => void;
}

export function ProjectView({ project, sources, onAddSources, onOpenLesson }: ProjectViewProps) {
  const dragging = useFileDrop((paths) => onAddSources(paths.map(sourceFromPath)));
  const Icon = project.icon;
  const exam = project.exam;
  const chat = usePanelWidth("project-chat", 360, 280, 720, "left");

  return (
    <div className="relative flex h-full">
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex items-start gap-3 px-8 pt-7 pb-2">
          <Icon className="mt-1 size-5" style={{ color: project.color }} />
          <div>
            <h1 className="text-xl font-semibold tracking-tight">{project.name}</h1>
            {exam ? (
              <>
                <p>
                  Exam {shortDate(addDays(startOfToday(), exam.inDays))} · {relativeDays(exam.inDays)}
                </p>
                <p className="text-muted">
                  {exam.format} · {exam.professor} · {exam.place} · Allowed: {exam.allowed}
                </p>
              </>
            ) : (
              <p className="text-muted">{project.goal}</p>
            )}
          </div>
        </header>

        <div className="min-h-80 flex-1">
          <IdeaGraph
            project={project}
            onOpenIdea={(idea) => onOpenLesson({ project: project.id, title: idea.label })}
          />
        </div>

        {sources.length > 0 && (
          <section className="max-h-56 shrink-0 overflow-y-auto border-t border-line px-8 py-4">
            <h2 className="mb-2 text-xs text-faint">Sources</h2>
            <ul className="grid grid-cols-2 gap-x-6">
              {sources.map((source) => {
                const SourceIcon = SOURCE_ICON[source.kind];
                return (
                  <li key={source.name} className="flex items-center gap-2.5 py-1.5 text-muted">
                    <SourceIcon className="size-4 shrink-0 text-faint" />
                    <span className="truncate">{source.name}</span>
                  </li>
                );
              })}
            </ul>
          </section>
        )}
      </div>

      <aside className="relative shrink-0 border-l border-line" style={{ width: chat.width }}>
        <ResizeHandle edge="left" onPointerDown={chat.startDrag} />
        <Chat
          initial={PROJECT_CHAT[project.id] ?? []}
          placeholder="Change the tree, add material, ask anything"
          compact
        />
      </aside>

      {dragging && (
        <div className="absolute inset-3 flex items-center justify-center rounded-xl border border-dashed border-text bg-black/80 text-base">
          Add to {project.name}
        </div>
      )}
    </div>
  );
}

function sourceFromPath(path: string): Source {
  const name = path.split(/[\\/]/).pop() ?? path;
  const extension = name.split(".").pop()?.toLowerCase() ?? "";
  const kind: SourceKind =
    extension === "pdf"
      ? "pdf"
      : ["ppt", "pptx", "key", "odp"].includes(extension)
        ? "slides"
        : ["txt", "vtt", "srt"].includes(extension)
          ? "transcript"
          : "notes";
  return { kind, name };
}

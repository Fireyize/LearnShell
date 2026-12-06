import type { LucideIcon } from "lucide-react";
import { FileText, NotebookPen, Presentation, Subtitles } from "lucide-react";
import { IdeaGraph } from "../components/IdeaGraph";
import type { Project, Source, SourceKind } from "../data/sample";
import { addDays, relativeDays, shortDate, startOfToday } from "../lib/dates";
import { useFileDrop } from "../lib/useFileDrop";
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

  return (
    <div className="relative flex h-full flex-col">
      <header className="flex items-center gap-3 px-8 pt-7 pb-2">
        <Icon className="size-5" style={{ color: project.color }} />
        <div>
          <h1 className="text-xl font-semibold tracking-tight">{project.name}</h1>
          <p className="text-muted">
            {project.examInDays === null
              ? project.goal
              : `Exam ${shortDate(addDays(startOfToday(), project.examInDays))} · ${relativeDays(project.examInDays)}`}
          </p>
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

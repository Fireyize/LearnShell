import { Chat } from "../components/Chat";
import { ExamFacts } from "../components/ExamFacts";
import { ResizeHandle } from "../components/ResizeHandle";
import { IdeaGraph } from "../components/IdeaGraph";
import { Icon, type IconName } from "../icons/Icon";
import { PROJECT_CHAT, type Project, type Source, type SourceKind } from "../data/sample";
import { tint } from "../lib/color";
import { addDays, relativeDays, shortDate, startOfToday } from "../lib/dates";
import { useFileDrop } from "../lib/useFileDrop";
import { usePanelWidth } from "../lib/usePanelWidth";
import type { OpenLesson } from "../view";

const SOURCE_ICON: Record<SourceKind, IconName> = {
  pdf: "page",
  slides: "slides",
  transcript: "transcript",
  notes: "notes",
};

interface ProjectViewProps {
  project: Project;
  sources: Source[];
  onAddSources: (sources: Source[]) => void;
  onOpenLesson: (lesson: OpenLesson) => void;
}

export function ProjectView({ project, sources, onAddSources, onOpenLesson }: ProjectViewProps) {
  const dragging = useFileDrop((paths) => onAddSources(paths.map(sourceFromPath)));
  const exam = project.exam;
  const chat = usePanelWidth("project-chat", 360, 280, 720, "left");

  return (
    <div className="relative flex h-full">
      <div className="flex min-w-0 flex-1 flex-col">
        <header
          className="mx-6 mt-6 flex items-start gap-3.5 rounded-xl px-5 py-4"
          style={{ background: tint(project.color, 22) }}
        >
          <Icon name={project.icon} className="mt-0.5 size-6 shrink-0" color={project.color} />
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

        {sources.length > 0 && (
          <section className="max-h-56 shrink-0 overflow-y-auto border-t border-line px-8 py-4">
            <h2 className="mb-2 text-xs text-faint">Sources</h2>
            <ul className="grid grid-cols-2 gap-x-6">
              {sources.map((source) => {
                return (
                  <li key={source.name} className="flex items-center gap-2.5 py-1.5 text-muted">
                    <Icon name={SOURCE_ICON[source.kind]} className="size-4 shrink-0" color="var(--faint)" />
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

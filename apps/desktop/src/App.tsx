import { useEffect, useState } from "react";
import { CommandPalette } from "./components/CommandPalette";
import { Sidebar } from "./components/Sidebar";
import { PROJECTS, projectById, type Source } from "./data/sample";
import type { OpenLesson, View } from "./view";
import { ChatView } from "./views/ChatView";
import { LessonView } from "./views/LessonView";
import { PlanView } from "./views/PlanView";
import { ProjectView } from "./views/ProjectView";
import { SettingsView } from "./views/SettingsView";

export function App() {
  const [view, setView] = useState<View>({ kind: "plan" });
  const [lesson, setLesson] = useState<OpenLesson | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [sources, setSources] = useState<Record<string, Source[]>>(() =>
    Object.fromEntries(PROJECTS.map((project) => [project.id, project.sources])),
  );

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setPaletteOpen((open) => !open);
      } else if (event.key === "Escape") {
        // Close the top layer only: the palette first, then the lesson.
        if (paletteOpen) setPaletteOpen(false);
        else setLesson(null);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [paletteOpen]);

  return (
    <div className="flex h-screen">
      <Sidebar view={view} onNavigate={setView} />
      <main key={view.kind === "project" ? view.id : view.kind} className="min-w-0 flex-1 animate-fade overflow-y-auto">
        {view.kind === "plan" && <PlanView onOpenLesson={setLesson} />}
        {view.kind === "chat" && <ChatView />}
        {view.kind === "settings" && <SettingsView />}
        {view.kind === "project" && (
          <ProjectView
            key={view.id}
            project={projectById(view.id)}
            sources={sources[view.id] ?? []}
            onAddSources={(added) =>
              setSources((all) => ({ ...all, [view.id]: [...(all[view.id] ?? []), ...added] }))
            }
            onOpenLesson={setLesson}
          />
        )}
      </main>

      {lesson && <LessonView lesson={lesson} />}
      {paletteOpen && (
        <CommandPalette onNavigate={setView} onOpenLesson={setLesson} onClose={() => setPaletteOpen(false)} />
      )}
    </div>
  );
}

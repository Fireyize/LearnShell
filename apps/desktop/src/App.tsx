import { useCallback, useEffect, useState } from "react";
import { CommandPalette } from "./components/CommandPalette";
import { Sidebar } from "./components/Sidebar";
import { PROJECTS, projectById, type Source } from "./data/sample";
import { sameView, type OpenLesson, type View } from "./view";
import { ChatView } from "./views/ChatView";
import { LessonView } from "./views/LessonView";
import { PlanView } from "./views/PlanView";
import { ProjectView } from "./views/ProjectView";
import { SettingsView } from "./views/SettingsView";

export function App() {
  // The screens visited before this one, so Back (arrow, mouse button) can return to them.
  const [nav, setNav] = useState<{ view: View; past: View[] }>({ view: { kind: "plan" }, past: [] });
  const view = nav.view;
  const navigate = useCallback(
    (next: View) =>
      setNav((current) => (sameView(current.view, next) ? current : { view: next, past: [...current.past, current.view] })),
    [],
  );
  const [lesson, setLesson] = useState<OpenLesson | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [sources, setSources] = useState<Record<string, Source[]>>(() =>
    Object.fromEntries(PROJECTS.map((project) => [project.id, project.sources])),
  );

  // Back leaves the top layer first: the palette, then the lesson, then the previous screen.
  const back = useCallback(() => {
    if (paletteOpen) setPaletteOpen(false);
    else if (lesson) setLesson(null);
    else
      setNav((current) => {
        const previous = current.past.at(-1);
        return previous ? { view: previous, past: current.past.slice(0, -1) } : current;
      });
  }, [paletteOpen, lesson]);

  // The mouse's back button (button 3), like in a browser.
  useEffect(() => {
    const onMouseUp = (event: MouseEvent) => {
      if (event.button === 3) {
        event.preventDefault();
        back();
      }
    };
    window.addEventListener("mouseup", onMouseUp);
    return () => window.removeEventListener("mouseup", onMouseUp);
  }, [back]);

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
      <Sidebar view={view} onNavigate={navigate} canGoBack={nav.past.length > 0} onBack={back} />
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

      {lesson && <LessonView lesson={lesson} onLeave={() => setLesson(null)} />}
      {paletteOpen && (
        <CommandPalette onNavigate={navigate} onOpenLesson={setLesson} onClose={() => setPaletteOpen(false)} />
      )}
    </div>
  );
}

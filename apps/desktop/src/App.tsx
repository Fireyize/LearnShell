import { useCallback, useEffect, useRef, useState } from "react";
import { CommandPalette } from "./components/CommandPalette";
import { Sidebar } from "./components/Sidebar";
import { useLibrary } from "./data/library";
import type { Source } from "./data/sample";
import { stepBack, stepForward, visit, type History, type OpenLesson, type View } from "./view";
import { ChatView } from "./views/ChatView";
import { LessonView } from "./views/LessonView";
import { PlanView } from "./views/PlanView";
import { ProjectView } from "./views/ProjectView";
import { SettingsView } from "./views/SettingsView";

export function App() {
  const [nav, setNav] = useState<History>({ current: { view: { kind: "plan" }, lesson: null }, past: [], future: [] });
  const { view, lesson } = nav.current;
  const navigate = useCallback(
    (next: View) => setNav((history) => visit(history, { view: next, lesson: null })),
    [],
  );
  const openLesson = useCallback(
    (next: OpenLesson) => setNav((history) => visit(history, { view: history.current.view, lesson: next })),
    [],
  );
  const [paletteOpen, setPaletteOpen] = useState(false);
  const { projectById } = useLibrary();
  const project = view.kind === "project" ? projectById(view.id) : undefined;
  // Sources added by dropping files, on top of each project's own. Not stored yet.
  const [addedSources, setAddedSources] = useState<Record<string, Source[]>>({});

  // Back closes the palette first; otherwise back and forward step through history, like a browser.
  const back = useCallback(() => {
    if (paletteOpen) setPaletteOpen(false);
    else setNav(stepBack);
  }, [paletteOpen]);
  const forward = useCallback(() => {
    setPaletteOpen(false);
    setNav(stepForward);
  }, []);

  // The mouse's back (3) and forward (4) buttons.
  useEffect(() => {
    const onMouseUp = (event: MouseEvent) => {
      if (event.button === 3 || event.button === 4) {
        event.preventDefault();
        if (event.button === 3) back();
        else forward();
      }
    };
    window.addEventListener("mouseup", onMouseUp);
    return () => window.removeEventListener("mouseup", onMouseUp);
  }, [back, forward]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setPaletteOpen((open) => !open);
      } else if (event.key === "Escape" && (paletteOpen || lesson)) {
        // Escape leaves the top layer only: the palette first, then the lesson.
        back();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [paletteOpen, lesson, back]);

  // Fade the screen in whenever it comes into view, including on back and forward and when a lesson closes.
  const main = useRef<HTMLElement>(null);
  useEffect(() => {
    if (nav.current.lesson || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    main.current?.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 150, easing: "ease-out" });
  }, [nav.current]);

  return (
    <div className="flex h-screen">
      <Sidebar view={view} onNavigate={navigate} />
      <main ref={main} key={view.kind === "project" ? view.id : view.kind} className="min-w-0 flex-1 overflow-y-auto">
        {view.kind === "plan" && <PlanView onOpenLesson={openLesson} />}
        {view.kind === "chat" && <ChatView />}
        {view.kind === "settings" && <SettingsView />}
        {project && (
          <ProjectView
            key={project.id}
            project={project}
            sources={[...project.sources, ...(addedSources[project.id] ?? [])]}
            onAddSources={(added) =>
              setAddedSources((all) => ({ ...all, [project.id]: [...(all[project.id] ?? []), ...added] }))
            }
            onOpenLesson={openLesson}
          />
        )}
      </main>

      {lesson && <LessonView key={`${lesson.project}/${lesson.title}`} lesson={lesson} />}
      {paletteOpen && (
        <CommandPalette onNavigate={navigate} onOpenLesson={openLesson} onClose={() => setPaletteOpen(false)} />
      )}
    </div>
  );
}

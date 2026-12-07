import { useCallback, useEffect, useRef, useState } from "react";
import { CommandPalette } from "./components/CommandPalette";
import { Sidebar } from "./components/Sidebar";
import { useLibrary } from "./data/library";
import { sameScreen, stepBack, stepForward, visit, type History, type OpenLesson, type Place, type View } from "./view";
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
  /** Swaps the current screen without a history step, for a place that's gone, like a deleted source. */
  const replace = useCallback(
    (next: View) => setNav((history) => ({ ...history, current: { view: next, lesson: null } })),
    [],
  );
  const openLesson = useCallback(
    (next: OpenLesson) => setNav((history) => visit(history, { view: history.current.view, lesson: next })),
    [],
  );
  const [paletteOpen, setPaletteOpen] = useState(false);
  const { projectById } = useLibrary();
  const project = view.kind === "project" ? projectById(view.id) : undefined;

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
        // Escape leaves the top layer only: the palette first, then the lesson, then an open source.
        back();
      } else if (event.key === "Escape" && view.kind === "project" && !typing(event.target)) {
        // A source goes back to the idea it was opened from, if any; an idea goes back to the graph.
        if (view.source) navigate({ kind: "project", id: view.id, idea: view.idea });
        else if (view.idea) navigate({ kind: "project", id: view.id });
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [paletteOpen, lesson, back, view, navigate]);

  // Fade the screen in whenever it comes into view, including on back and forward and when a lesson closes.
  // Opening or closing a source only swaps the middle of the project page, so that doesn't fade.
  const main = useRef<HTMLElement>(null);
  const shown = useRef<Place | null>(null);
  useEffect(() => {
    const previous = shown.current;
    shown.current = nav.current;
    if (nav.current.lesson || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    if (previous && !previous.lesson && sameScreen(previous.view, nav.current.view)) return;
    main.current?.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 150, easing: "ease-out" });
  }, [nav.current]);

  return (
    <div className="flex h-screen">
      <Sidebar view={view} onNavigate={navigate} />
      <main ref={main} key={view.kind === "project" ? view.id : view.kind} className="min-w-0 flex-1 overflow-y-auto">
        {view.kind === "plan" && <PlanView onNavigate={navigate} />}
        {view.kind === "chat" && <ChatView />}
        {view.kind === "settings" && <SettingsView />}
        {view.kind === "project" && project && (
          <ProjectView
            key={project.id}
            project={project}
            idea={view.idea}
            source={view.source}
            find={view.find}
            covered={lesson !== null}
            onOpenIdea={(idea) => navigate({ kind: "project", id: project.id, idea })}
            onCloseIdea={() => navigate({ kind: "project", id: project.id })}
            // A source opened from an idea's page goes back to that page.
            onOpenSource={(source, find) => navigate({ kind: "project", id: project.id, idea: view.idea, source, find })}
            onCloseSource={(gone) => (gone ? replace : navigate)({ kind: "project", id: project.id, idea: view.idea })}
            onOpenLesson={openLesson}
          />
        )}
      </main>

      {lesson && <LessonView key={`${lesson.project}/${lesson.title}`} lesson={lesson} />}
      {paletteOpen && <CommandPalette onNavigate={navigate} onClose={() => setPaletteOpen(false)} />}
    </div>
  );
}

/** Whether a key goes into a text box. */
function typing(target: EventTarget | null): boolean {
  return target instanceof HTMLElement && target.closest("input, textarea, select, [contenteditable]") !== null;
}

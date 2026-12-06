import { useState } from "react";
import { useLibrary } from "../data/library";
import type { OpenLesson, View } from "../view";

type Hit = { label: string; detail: string } & ({ view: View } | { lesson: OpenLesson });

const SCREENS: Hit[] = [
  { label: "Plan", detail: "", view: { kind: "plan" } },
  { label: "Chat", detail: "", view: { kind: "chat" } },
  { label: "Settings", detail: "", view: { kind: "settings" } },
];

const MAX_HITS = 8;

interface CommandPaletteProps {
  onNavigate: (view: View) => void;
  onOpenLesson: (lesson: OpenLesson) => void;
  onClose: () => void;
}

/** Ctrl+K: type to jump to any screen, project or lesson. */
export function CommandPalette({ onNavigate, onOpenLesson, onClose }: CommandPaletteProps) {
  const { projects } = useLibrary();
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const hits = [
    ...SCREENS,
    ...projects.map((project): Hit => ({ label: project.name, detail: project.category, view: { kind: "project", id: project.id } })),
    ...projects.flatMap((project) =>
      project.ideas.map((idea): Hit => ({ label: idea.label, detail: project.name, lesson: { project: project.id, title: idea.label } })),
    ),
  ].filter((hit) => hit.label.toLowerCase().includes(query.toLowerCase())).slice(0, MAX_HITS);

  const choose = (hit: Hit | undefined) => {
    if (!hit) return;
    onClose();
    if ("view" in hit) onNavigate(hit.view);
    else onOpenLesson(hit.lesson);
  };

  return (
    <div className="fixed inset-0 z-20 flex animate-fade justify-center bg-black/70 pt-24" onMouseDown={onClose}>
      <div
        className="h-fit w-[28rem] animate-pop rounded-xl border border-line-strong bg-raised p-2"
        onMouseDown={(event) => event.stopPropagation()}
      >
        <input
          autoFocus
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
            setActive(0);
          }}
          onKeyDown={(event) => {
            if (event.key === "ArrowDown") setActive((index) => Math.min(index + 1, hits.length - 1));
            else if (event.key === "ArrowUp") setActive((index) => Math.max(index - 1, 0));
            else if (event.key === "Enter") choose(hits[active]);
            else return;
            event.preventDefault();
          }}
          placeholder="Jump to…"
          className="mb-1 w-full border-b border-line bg-transparent px-2.5 pt-1.5 pb-3 outline-none placeholder:text-faint"
        />
        {hits.map((hit, index) => (
          <button
            type="button"
            key={`${hit.label}-${hit.detail}`}
            onMouseEnter={() => setActive(index)}
            onClick={() => choose(hit)}
            className={`flex w-full justify-between rounded-md px-2.5 py-2 text-left ${index === active ? "bg-hover" : ""}`}
          >
            <span>{hit.label}</span>
            <span className="text-xs text-faint">{hit.detail}</span>
          </button>
        ))}
      </div>
    </div>
  );
}

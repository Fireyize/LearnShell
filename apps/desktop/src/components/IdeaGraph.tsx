import { useMemo, useRef, useState } from "react";
import type { Idea, IdeaState, Project } from "../data/sample";
import { Icon, type IconName } from "../icons/Icon";
import type { Source } from "../lib/commands";
import { CURRENT_RING, STATE_COLOR, STATE_LABEL } from "../lib/ideaStates";
import { SOURCE_ICON } from "../lib/sourceKinds";
import { FlowGraph } from "./FlowGraph";

type IdeaNodeData = { label: string; icon: IconName; state: IdeaState; current: boolean };

const CARD_WIDTH = 256;

interface IdeaGraphProps {
  project: Project;
  sources: Source[];
  onOpenIdea: (idea: Idea) => void;
  /** Opens a source, marking `find` in it. */
  onOpenSource: (source: string, find: string) => void;
}

/** Which idea's card shows, and where in the graph. */
interface Hover {
  idea: Idea;
  left: number;
  top: number;
}

/**
 * The project's ideas as a graph: foundations at the bottom, each idea above what it builds on.
 * Hovering an idea lights up its lines and shows which sources it comes from.
 */
export function IdeaGraph({ project, sources, onOpenIdea, onOpenSource }: IdeaGraphProps) {
  const nodes = useMemo(
    () => project.ideas.map((idea) => ({ id: idea.id, data: ideaData(idea, project) })),
    [project],
  );
  const box = useRef<HTMLDivElement>(null);
  const [hover, setHover] = useState<Hover | null>(null);
  const hideTimer = useRef<number | undefined>(undefined);

  const show = (id: string) => {
    window.clearTimeout(hideTimer.current);
    const idea = project.ideas.find((candidate) => candidate.id === id);
    const node = box.current?.querySelector(`.react-flow__node[data-id="${CSS.escape(id)}"]`);
    const outer = box.current?.getBoundingClientRect();
    if (!idea || !node || !outer) return;
    const at = node.getBoundingClientRect();
    // Beside the idea, on whichever side has room.
    const right = at.right - outer.left + 4;
    const left = right + CARD_WIDTH > outer.width ? at.left - outer.left - CARD_WIDTH - 4 : right;
    setHover({ idea, left: Math.max(8, left), top: Math.max(8, at.top - outer.top) });
  };
  // A short delay lets the pointer move from the idea onto its card.
  const hide = () => {
    window.clearTimeout(hideTimer.current);
    hideTimer.current = window.setTimeout(() => setHover(null), 150);
  };

  return (
    <div ref={box} className="relative h-full">
      <FlowGraph
        nodes={nodes}
        edges={project.edges}
        render={showIdea}
        focus={hover?.idea.id ?? null}
        onNodeClick={(id) => {
          const idea = project.ideas.find((candidate) => candidate.id === id);
          if (idea) onOpenIdea(idea);
        }}
        onNodeEnter={show}
        onNodeLeave={hide}
        onMoveStart={() => setHover(null)}
      />
      <div className="pointer-events-none absolute bottom-3 left-3 flex gap-4 text-xs text-faint">
        {(Object.keys(STATE_LABEL) as IdeaState[]).map((state) => (
          <span key={state} className="flex items-center gap-1.5">
            <span className="size-2 rounded-full" style={{ background: STATE_COLOR[state] }} />
            {STATE_LABEL[state]}
          </span>
        ))}
      </div>
      {hover && (
        <IdeaCard
          key={hover.idea.id}
          hover={hover}
          sources={sources}
          onEnter={() => window.clearTimeout(hideTimer.current)}
          onLeave={hide}
          onOpenSource={(source) => onOpenSource(source, hover.idea.label)}
        />
      )}
    </div>
  );
}

interface IdeaCardProps {
  hover: Hover;
  sources: Source[];
  onEnter: () => void;
  onLeave: () => void;
  onOpenSource: (source: string) => void;
}

/** The sources an idea comes from, shown while it's hovered. */
function IdeaCard({ hover, sources, onEnter, onLeave, onOpenSource }: IdeaCardProps) {
  const { idea } = hover;
  const found = (idea.sources ?? []).flatMap((id) => sources.filter((source) => source.id === id));

  return (
    <div
      onMouseEnter={onEnter}
      onMouseLeave={onLeave}
      className="absolute z-10 animate-pop rounded-xl border border-line-strong bg-raised p-3 text-sm"
      style={{ left: hover.left, top: hover.top, width: CARD_WIDTH }}
    >
      <p className="flex items-center gap-2 font-medium">
        <span className="size-2 shrink-0 rounded-full" style={{ background: STATE_COLOR[idea.state] }} />
        <span className="truncate">{idea.label}</span>
      </p>
      <div className="mt-2.5 border-t border-line pt-2">
        {found.length === 0 ? (
          <p className="text-faint">No sources linked yet</p>
        ) : (
          <ul>
            {found.map((source) => (
              <li key={source.id}>
                <button
                  onClick={() => onOpenSource(source.id)}
                  className="-mx-1.5 flex w-[calc(100%+0.75rem)] items-center gap-2 rounded-md px-1.5 py-1 text-left text-muted transition-colors hover:bg-black hover:text-text"
                >
                  <Icon name={SOURCE_ICON[source.kind]} className="size-4 shrink-0" color="var(--faint)" />
                  <span className="truncate">{source.title}</span>
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}

const showIdea = (data: IdeaNodeData) => <IdeaBody {...data} />;

/** An idea's circle with its icon, and its label underneath. */
function IdeaBody({ label, icon, state, current }: IdeaNodeData) {
  const color = STATE_COLOR[state];
  return (
    <div className="relative flex w-28 cursor-pointer flex-col items-center gap-2">
      <div
        data-circle
        className="flex size-12 items-center justify-center rounded-full border-2 transition-transform hover:scale-110"
        style={{
          borderColor: color,
          background: `color-mix(in oklab, ${color} 18%, black)`,
          boxShadow: current ? CURRENT_RING : undefined,
        }}
      >
        <Icon name={icon} className="size-5" color={state === "new" ? "var(--muted)" : color} />
      </div>
      <span data-bottom className={`text-center text-xs leading-tight ${current ? "text-text" : "text-muted"}`}>
        {label}
      </span>
    </div>
  );
}

const ideaData = (idea: Idea, project: Project): IdeaNodeData => ({
  label: idea.label,
  icon: idea.icon,
  state: idea.state,
  current: idea.id === project.current,
});

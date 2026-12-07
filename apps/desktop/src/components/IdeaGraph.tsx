import {
  Handle,
  Position,
  ReactFlow,
  type Edge,
  type EdgeProps,
  type Node,
  type NodeProps,
} from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import { createContext, useContext, useEffect, useMemo, useRef, useState } from "react";
import type { Idea, IdeaState, Project } from "../data/sample";
import { Icon, type IconName } from "../icons/Icon";
import type { Source } from "../lib/commands";
import { placeGraph, type IdeaSizes, type Line, type Placed } from "../lib/graphLayout";
import { SOURCE_ICON } from "../lib/sourceKinds";

const STATE_COLOR: Record<IdeaState, string> = {
  solid: "var(--solid)",
  fading: "var(--fading)",
  new: "var(--new)",
};

const STATE_LABEL: Record<IdeaState, string> = { solid: "Solid", fading: "Fading", new: "New" };

/** How visible an idea or line is while another idea is hovered and it isn't connected. */
const DIMMED = 0.3;

type IdeaNodeData = { label: string; icon: IconName; state: IdeaState; current: boolean };
type IdeaNode = Node<IdeaNodeData, "idea">;
type LineEdge = Edge<Pick<Line, "path" | "arrow">, "line">;

/** The hovered idea and the ideas it's connected to, or null while none is hovered. */
const Focus = createContext<{ id: string; near: Set<string> } | null>(null);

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
  // The graph starts over when an agent changes it, since its nodes are only read when it starts.
  const shape = useMemo(() => JSON.stringify([project.id, project.ideas, project.edges]), [project]);
  const { measure, placed } = usePlaced(project, shape);
  const box = useRef<HTMLDivElement>(null);
  const [hover, setHover] = useState<Hover | null>(null);
  const hideTimer = useRef<number | undefined>(undefined);

  const focus = useMemo(() => {
    if (!hover) return null;
    const { id } = hover.idea;
    const near = new Set([id]);
    for (const [from, to] of project.edges) {
      if (from === id) near.add(to);
      if (to === id) near.add(from);
    }
    return { id, near };
  }, [hover, project.edges]);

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
      {measure}
      {placed && (
        <Focus value={focus}>
          <ReactFlow
            key={shape}
            defaultNodes={placed.nodes}
            defaultEdges={placed.edges}
            nodeTypes={NODE_TYPES}
            edgeTypes={EDGE_TYPES}
            fitView
            fitViewOptions={{ padding: 0.25, maxZoom: 1 }}
            nodesDraggable={false}
            nodesConnectable={false}
            elementsSelectable={false}
            proOptions={{ hideAttribution: true }}
            onNodeClick={(_, node) => {
              const idea = project.ideas.find((candidate) => candidate.id === node.id);
              if (idea) onOpenIdea(idea);
            }}
            onNodeMouseEnter={(_, node) => show(node.id)}
            onNodeMouseLeave={hide}
            onMoveStart={() => setHover(null)}
            style={{ background: "transparent" }}
          />
        </Focus>
      )}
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

function IdeaNodeView({ id, data }: NodeProps<IdeaNode>) {
  const focus = useContext(Focus);
  return (
    <div
      className="transition-opacity duration-150 ease-out"
      style={{ opacity: focus && !focus.near.has(id) ? DIMMED : 1 }}
    >
      {/* React Flow needs both ends of a line on a handle; the lines draw their own ends. */}
      <Handle type="source" position={Position.Top} className="opacity-0!" isConnectable={false} />
      <IdeaBody {...data} />
      <Handle type="target" position={Position.Bottom} className="opacity-0!" isConnectable={false} />
    </div>
  );
}

/** An idea's circle with its icon, and its label underneath. Also measured before the graph is laid out. */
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
          boxShadow: current ? "0 0 0 3px black, 0 0 0 4px var(--text)" : undefined,
        }}
      >
        <Icon name={icon} className="size-5" color={state === "new" ? "var(--muted)" : color} />
      </div>
      <span data-label className={`text-center text-xs leading-tight ${current ? "text-text" : "text-muted"}`}>
        {label}
      </span>
    </div>
  );
}

/** A line from an idea up to an idea that builds on it, lit while either end is hovered. */
function LineView({ source, target, data }: EdgeProps<LineEdge>) {
  const focus = useContext(Focus);
  const lit = focus !== null && (focus.id === source || focus.id === target);
  const color = lit ? "var(--text)" : "var(--line-strong)";
  if (!data) return null;
  return (
    <g className="transition-opacity duration-150 ease-out" style={{ opacity: focus && !lit ? DIMMED : 1 }}>
      <path
        d={data.path}
        fill="none"
        strokeWidth={1.5}
        className="transition-[stroke] duration-150 ease-out"
        style={{ stroke: color }}
      />
      <path d={data.arrow} className="transition-[fill] duration-150 ease-out" style={{ fill: color }} />
    </g>
  );
}

const NODE_TYPES = { idea: IdeaNodeView };
const EDGE_TYPES = { line: LineView };

const ideaData = (idea: Idea, project: Project): IdeaNodeData => ({
  label: idea.label,
  icon: idea.icon,
  state: idea.state,
  current: idea.id === project.current,
});

/**
 * Lays the graph out: first the ideas are measured off screen (`measure` renders them), then ELK
 * places them. `placed` stays null until the layout for this `shape` is ready.
 */
function usePlaced(project: Project, shape: string) {
  const [placed, setPlaced] = useState<{ shape: string; nodes: IdeaNode[]; edges: LineEdge[] } | null>(null);
  const ruler = useRef<HTMLDivElement>(null);
  const ready = placed?.shape === shape;

  useEffect(() => {
    if (ready) return;
    let current = true;
    void document.fonts.ready
      .then(() => {
        const sizes = measureIdeas(ruler.current);
        return sizes && placeGraph(project, sizes);
      })
      .then((result) => {
        if (current && result) setPlaced({ shape, ...toFlow(project, result) });
      });
    return () => {
      current = false;
    };
    // The shape stands for everything about the project that the layout reads.
  }, [shape, ready]);

  const measure = ready ? null : (
    <div ref={ruler} aria-hidden className="pointer-events-none invisible absolute">
      {project.ideas.map((idea) => (
        <div key={idea.id} data-id={idea.id}>
          <IdeaBody {...ideaData(idea, project)} />
        </div>
      ))}
    </div>
  );
  return { measure, placed: ready ? placed : null };
}

function measureIdeas(ruler: HTMLDivElement | null): IdeaSizes | null {
  const first = ruler?.querySelector<HTMLElement>("[data-circle]");
  if (!ruler || !first) return null;
  const bottoms = new Map<string, number>();
  for (const idea of ruler.querySelectorAll<HTMLElement>("[data-id]")) {
    const label = idea.querySelector<HTMLElement>("[data-label]");
    if (label) bottoms.set(idea.dataset.id ?? "", label.offsetTop + label.offsetHeight);
  }
  const width = ruler.querySelector<HTMLElement>("[data-id] > div")?.offsetWidth ?? 0;
  return { width, circle: first.offsetHeight, bottoms };
}

function toFlow(project: Project, { at, lines }: Placed): { nodes: IdeaNode[]; edges: LineEdge[] } {
  const nodes = project.ideas.map(
    (idea): IdeaNode => ({
      id: idea.id,
      type: "idea",
      position: at.get(idea.id) ?? { x: 0, y: 0 },
      data: ideaData(idea, project),
    }),
  );
  const edges = lines.map(
    (line): LineEdge => ({
      id: `${line.from}>${line.to}`,
      source: line.from,
      target: line.to,
      type: "line",
      data: { path: line.path, arrow: line.arrow },
    }),
  );
  return { nodes, edges };
}

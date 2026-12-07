import {
  Handle,
  Position,
  ReactFlow,
  type Edge,
  type Node,
  type NodeProps,
} from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import { useMemo, useRef, useState } from "react";
import type { Idea, IdeaState, Project } from "../data/sample";
import { Icon, type IconName } from "../icons/Icon";
import type { Mention, Source } from "../lib/commands";
import { SOURCE_ICON } from "../lib/sourceKinds";

const STATE_COLOR: Record<IdeaState, string> = {
  solid: "var(--solid)",
  fading: "var(--fading)",
  new: "var(--new)",
};

const STATE_LABEL: Record<IdeaState, string> = { solid: "Solid", fading: "Fading", new: "New" };

const LAYER_GAP = 120;
const NODE_GAP = 160;

type IdeaNodeData = { label: string; icon: IconName; state: IdeaState; current: boolean };
type IdeaNode = Node<IdeaNodeData, "idea">;

const CARD_WIDTH = 256;

interface IdeaGraphProps {
  project: Project;
  sources: Source[];
  /** For each idea, the sources that mention it. */
  byIdea: Record<string, Mention[]>;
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
 * Hovering an idea shows what it builds on and which sources it comes from.
 */
export function IdeaGraph({ project, sources, byIdea, onOpenIdea, onOpenSource }: IdeaGraphProps) {
  const { nodes, edges } = useMemo(() => layout(project), [project]);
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
      <ReactFlow
        key={project.id}
        defaultNodes={nodes}
        defaultEdges={edges}
        nodeTypes={NODE_TYPES}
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
          project={project}
          sources={sources}
          mentions={byIdea[hover.idea.id] ?? []}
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
  project: Project;
  sources: Source[];
  mentions: Mention[];
  onEnter: () => void;
  onLeave: () => void;
  onOpenSource: (source: string) => void;
}

/** What an idea builds on and the sources that mention it, shown while it's hovered. */
function IdeaCard({ hover, project, sources, mentions, onEnter, onLeave, onOpenSource }: IdeaCardProps) {
  const { idea } = hover;
  const buildsOn = project.edges
    .filter(([, to]) => to === idea.id)
    .map(([from]) => project.ideas.find((candidate) => candidate.id === from)?.label)
    .filter((label) => label !== undefined);
  const found = mentions.flatMap((mention) => {
    const source = sources.find((candidate) => candidate.id === mention.sourceId);
    return source ? [{ mention, source }] : [];
  });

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
      {buildsOn.length > 0 && (
        <p className="mt-2 text-muted">
          <span className="text-faint">Builds on </span>
          {buildsOn.join(", ")}
        </p>
      )}
      <div className="mt-2.5 border-t border-line pt-2">
        {found.length === 0 ? (
          <p className="text-faint">No source mentions it yet</p>
        ) : (
          <ul>
            {found.map(({ mention, source }) => (
              <li key={mention.sourceId}>
                <button
                  onClick={() => onOpenSource(mention.sourceId)}
                  className="-mx-1.5 flex w-[calc(100%+0.75rem)] items-center gap-2 rounded-md px-1.5 py-1 text-left text-muted transition-colors hover:bg-black hover:text-text"
                >
                  <Icon name={SOURCE_ICON[source.kind]} className="size-4 shrink-0" color="var(--faint)" />
                  <span className="truncate">{source.title}</span>
                  <span className="ml-auto shrink-0 text-xs text-faint tabular-nums">{mention.count}×</span>
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}

function IdeaNodeView({ data }: NodeProps<IdeaNode>) {
  const color = STATE_COLOR[data.state];
  return (
    <div className="flex w-28 cursor-pointer flex-col items-center gap-2">
      {/* Edges run from an idea's top to the bottom of the idea that builds on it. */}
      <Handle type="source" position={Position.Top} className="opacity-0!" isConnectable={false} />
      <div
        className="flex size-12 items-center justify-center rounded-full border-2 transition-transform hover:scale-110"
        style={{
          borderColor: color,
          background: `color-mix(in oklab, ${color} 18%, black)`,
          boxShadow: data.current ? "0 0 0 3px black, 0 0 0 4px var(--text)" : undefined,
        }}
      >
        <Icon name={data.icon} className="size-5" color={data.state === "new" ? "var(--muted)" : color} />
      </div>
      <span className={`text-center text-xs leading-tight ${data.current ? "text-text" : "text-muted"}`}>
        {data.label}
      </span>
      <Handle type="target" position={Position.Bottom} className="opacity-0!" isConnectable={false} />
    </div>
  );
}

const NODE_TYPES = { idea: IdeaNodeView };

/** Places each idea one layer above the deepest idea it builds on. */
function layout(project: Project): { nodes: IdeaNode[]; edges: Edge[] } {
  const prerequisites = new Map<string, string[]>();
  for (const [from, to] of project.edges) {
    prerequisites.set(to, [...(prerequisites.get(to) ?? []), from]);
  }

  const depth = new Map<string, number>();
  const depthOf = (id: string): number => {
    const known = depth.get(id);
    if (known !== undefined) return known;
    const value = Math.max(-1, ...(prerequisites.get(id) ?? []).map(depthOf)) + 1;
    depth.set(id, value);
    return value;
  };

  const layers: Idea[][] = [];
  for (const idea of project.ideas) {
    const layer = depthOf(idea.id);
    (layers[layer] ??= []).push(idea);
  }

  // Order each layer so ideas sit near the ideas they connect to, which keeps lines from crossing.
  // Sweep up (by prerequisites), down (by dependents), then up again.
  const dependents = new Map<string, string[]>();
  for (const [from, to] of project.edges) {
    dependents.set(from, [...(dependents.get(from) ?? []), to]);
  }
  const x = new Map<string, number>();
  const place = (layer: Idea[]) =>
    layer.forEach((idea, index) => x.set(idea.id, (index - (layer.length - 1) / 2) * NODE_GAP));
  const meanX = (ids: string[] | undefined, fallback: number) => {
    const known = (ids ?? []).map((id) => x.get(id)).filter((value) => value !== undefined);
    return known.length ? known.reduce((sum, value) => sum + value, 0) / known.length : fallback;
  };
  const sortBy = (layer: Idea[], neighbours: Map<string, string[]>) => {
    layer.sort((a, b) => meanX(neighbours.get(a.id), x.get(a.id) ?? 0) - meanX(neighbours.get(b.id), x.get(b.id) ?? 0));
    place(layer);
  };
  layers.forEach(place);
  for (const layer of layers.slice(1)) sortBy(layer, prerequisites);
  for (const layer of layers.slice(0, -1).reverse()) sortBy(layer, dependents);
  for (const layer of layers.slice(1)) sortBy(layer, prerequisites);

  const top = layers.length - 1;
  const nodes = layers.flatMap((layer, layerIndex) =>
    layer.map(
      (idea): IdeaNode => ({
        id: idea.id,
        type: "idea",
        position: { x: x.get(idea.id) ?? 0, y: (top - layerIndex) * LAYER_GAP },
        data: { label: idea.label, icon: idea.icon, state: idea.state, current: idea.id === project.current },
      }),
    ),
  );

  const edges = project.edges.map(
    ([from, to]): Edge => ({
      id: `${from}-${to}`,
      source: from,
      target: to,
      style: { stroke: "var(--line-strong)", strokeWidth: 1.5 },
    }),
  );

  return { nodes, edges };
}

import {
  Handle,
  Position,
  ReactFlow,
  type Edge,
  type Node,
  type NodeProps,
} from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import type { LucideIcon } from "lucide-react";
import { useMemo } from "react";
import type { Idea, IdeaState, Project } from "../data/sample";

const STATE_COLOR: Record<IdeaState, string> = {
  solid: "var(--solid)",
  fading: "var(--fading)",
  new: "var(--new)",
};

const STATE_LABEL: Record<IdeaState, string> = { solid: "Solid", fading: "Fading", new: "New" };

const LAYER_GAP = 120;
const NODE_GAP = 160;

type IdeaNodeData = { label: string; icon: LucideIcon; state: IdeaState; current: boolean };
type IdeaNode = Node<IdeaNodeData, "idea">;

interface IdeaGraphProps {
  project: Project;
  onOpenIdea: (idea: Idea) => void;
}

/** The project's ideas as a graph: foundations at the bottom, each idea above what it builds on. */
export function IdeaGraph({ project, onOpenIdea }: IdeaGraphProps) {
  const { nodes, edges } = useMemo(() => layout(project), [project]);

  return (
    <div className="relative h-full">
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
    </div>
  );
}

function IdeaNodeView({ data }: NodeProps<IdeaNode>) {
  const color = STATE_COLOR[data.state];
  const Icon = data.icon;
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
        <Icon className="size-5" style={{ color: data.state === "new" ? "var(--muted)" : color }} />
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

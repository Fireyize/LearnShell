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
import { createContext, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { placeGraph, type Line, type NodeSizes, type Placed } from "../lib/graphLayout";

/** How visible a node or line is while another node is hovered and it isn't connected. */
const DIMMED = 0.3;

export interface GraphNode<T> {
  id: string;
  data: T;
}

type FlowNode = Node<Record<string, unknown>, "node">;
type LineEdge = Edge<Pick<Line, "path" | "arrow">, "line">;

/** The focused node and the nodes it's connected to, or null while none is focused. */
const Focus = createContext<{ id: string; near: Set<string> } | null>(null);
/** How a node shows. */
const Render = createContext<(data: unknown) => ReactNode>(() => null);

interface FlowGraphProps<T extends Record<string, unknown>> {
  nodes: GraphNode<T>[];
  /** [prerequisite, node that builds on it] */
  edges: [string, string][];
  /**
   * One node as it shows; it's also measured off screen before the layout. Every node is as wide
   * as the others. A `data-circle` element is the circle at its top, if it has one, and lines arrive
   * under its `data-bottom` element, or under the whole node.
   */
  render: (data: T) => ReactNode;
  /** The node whose lines are lit while its neighbours stay and the rest dims; `null` for none. */
  focus: string | null;
  onNodeClick?: (id: string) => void;
  onNodeEnter?: (id: string) => void;
  onNodeLeave?: () => void;
  onMoveStart?: () => void;
}

/**
 * Nodes that build on each other, foundations at the bottom and each node above what it builds on,
 * with lines that run around the nodes. Fills its parent, which must be positioned.
 */
export function FlowGraph<T extends Record<string, unknown>>({
  nodes,
  edges,
  render,
  focus,
  onNodeClick,
  onNodeEnter,
  onNodeLeave,
  onMoveStart,
}: FlowGraphProps<T>) {
  // The graph starts over when its nodes or lines change, since they're only read when it starts.
  const shape = useMemo(() => JSON.stringify([nodes, edges]), [nodes, edges]);
  const { measure, placed } = usePlaced(nodes, edges, shape, render);

  const near = useMemo(() => {
    if (!focus) return null;
    const connected = new Set([focus]);
    for (const [from, to] of edges) {
      if (from === focus) connected.add(to);
      if (to === focus) connected.add(from);
    }
    return { id: focus, near: connected };
  }, [focus, edges]);

  return (
    <>
      {measure}
      {placed && (
        <Focus value={near}>
          <Render value={render as (data: unknown) => ReactNode}>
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
              onNodeClick={(_, node) => onNodeClick?.(node.id)}
              onNodeMouseEnter={(_, node) => onNodeEnter?.(node.id)}
              onNodeMouseLeave={() => onNodeLeave?.()}
              onMoveStart={() => onMoveStart?.()}
              style={{ background: "transparent" }}
            />
          </Render>
        </Focus>
      )}
    </>
  );
}

function NodeView({ id, data }: NodeProps<FlowNode>) {
  const focus = useContext(Focus);
  const render = useContext(Render);
  return (
    <div
      className="transition-opacity duration-150 ease-out"
      style={{ opacity: focus && !focus.near.has(id) ? DIMMED : 1 }}
    >
      {/* React Flow needs both ends of a line on a handle; the lines draw their own ends. */}
      <Handle type="source" position={Position.Top} className="opacity-0!" isConnectable={false} />
      {render(data)}
      <Handle type="target" position={Position.Bottom} className="opacity-0!" isConnectable={false} />
    </div>
  );
}

/** A line from a node up to a node that builds on it, lit while either end is focused. */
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

const NODE_TYPES = { node: NodeView };
const EDGE_TYPES = { line: LineView };

/**
 * Lays the graph out: first the nodes are measured off screen (`measure` renders them), then ELK
 * places them. `placed` stays null until the layout for this `shape` is ready.
 */
function usePlaced<T extends Record<string, unknown>>(
  nodes: GraphNode<T>[],
  edges: [string, string][],
  shape: string,
  render: (data: T) => ReactNode,
) {
  const [placed, setPlaced] = useState<{ shape: string; nodes: FlowNode[]; edges: LineEdge[] } | null>(null);
  const ruler = useRef<HTMLDivElement>(null);
  const ready = placed?.shape === shape;

  useEffect(() => {
    if (ready) return;
    let current = true;
    void document.fonts.ready
      .then(() => {
        const sizes = measureNodes(ruler.current);
        return sizes && placeGraph({ ids: nodes.map((node) => node.id), edges }, sizes);
      })
      .then((result) => {
        if (current && result) setPlaced({ shape, ...toFlow(nodes, result) });
      });
    return () => {
      current = false;
    };
    // The shape stands for everything about the nodes and lines that the layout reads.
  }, [shape, ready]);

  const measure = ready ? null : (
    <div ref={ruler} aria-hidden className="pointer-events-none invisible absolute">
      {nodes.map((node) => (
        <div key={node.id} data-id={node.id} className="relative">
          {render(node.data)}
        </div>
      ))}
    </div>
  );
  return { measure, placed: ready ? placed : null };
}

function measureNodes(ruler: HTMLDivElement | null): NodeSizes | null {
  const first = ruler?.querySelector<HTMLElement>("[data-id] > *");
  if (!ruler || !first) return null;
  const bottoms = new Map<string, number>();
  for (const node of ruler.querySelectorAll<HTMLElement>("[data-id]")) {
    const bottom = node.querySelector<HTMLElement>("[data-bottom]");
    bottoms.set(node.dataset.id ?? "", bottom ? bottom.offsetTop + bottom.offsetHeight : node.offsetHeight);
  }
  const circle = ruler.querySelector<HTMLElement>("[data-circle]")?.offsetHeight ?? 0;
  return { width: first.offsetWidth, circle, bottoms };
}

function toFlow<T extends Record<string, unknown>>(
  nodes: GraphNode<T>[],
  { at, lines }: Placed,
): { nodes: FlowNode[]; edges: LineEdge[] } {
  return {
    nodes: nodes.map(
      (node): FlowNode => ({
        id: node.id,
        type: "node",
        position: at.get(node.id) ?? { x: 0, y: 0 },
        data: node.data,
      }),
    ),
    edges: lines.map(
      (line): LineEdge => ({
        id: `${line.from}>${line.to}`,
        source: line.from,
        target: line.to,
        type: "line",
        data: { path: line.path, arrow: line.arrow },
      }),
    ),
  };
}

import type { ELK, ElkExtendedEdge, ElkPoint } from "elkjs/lib/elk-api";
import type { Project } from "../data/sample";

/** How the ideas measure on screen, all as wide as each other. */
export interface IdeaSizes {
  width: number;
  /** The circle's diameter; the circle sits at the top of the idea. */
  circle: number;
  /** From the idea's top to the bottom of its label, per idea id. */
  bottoms: Map<string, number>;
}

export interface Placed {
  /** Top left corner of each idea, by id. */
  at: Map<string, ElkPoint>;
  lines: Line[];
}

/** A line from an idea up to an idea that builds on it, as SVG paths. */
export interface Line {
  from: string;
  to: string;
  path: string;
  arrow: string;
}

const ARROW_LENGTH = 6;
const ARROW_WIDTH = 7;
/** Between the arrow's tip and the label it points at. */
const TIP_GAP = 4;
/** Between lines that meet the same idea. */
const SPREAD = 8;

const OPTIONS = {
  "elk.algorithm": "layered",
  "elk.direction": "UP",
  "elk.edgeRouting": "ORTHOGONAL",
  // Every foundation on the bottom row, each idea one row above the highest idea it builds on.
  "elk.layered.layering.strategy": "LONGEST_PATH_SOURCE",
  "elk.spacing.nodeNode": "48",
  "elk.layered.spacing.nodeNodeBetweenLayers": "44",
  "elk.spacing.edgeNode": "24",
  "elk.spacing.edgeEdge": "12",
};

// ELK is large, so it loads the first time a graph is laid out.
let engine: Promise<ELK> | undefined;
const elk = () => (engine ??= import("elkjs/lib/elk.bundled.js").then(({ default: Elk }) => new Elk()));

/**
 * Places the ideas in rows, foundations at the bottom, and routes each line through the gaps
 * between ideas: ELK decides the order in each row and where a line passes a row it skips, and the
 * lines are drawn as smooth curves through those points.
 */
export async function placeGraph(project: Project, sizes: IdeaSizes): Promise<Placed> {
  const height = Math.max(0, ...sizes.bottoms.values());
  const graph = await (
    await elk()
  ).layout({
    id: "root",
    layoutOptions: OPTIONS,
    children: project.ideas.map((idea) => ({ id: idea.id, width: sizes.width, height })),
    edges: project.edges.map(([from, to]) => ({ id: `${from}>${to}`, sources: [from], targets: [to] })),
  });

  const at = new Map((graph.children ?? []).map((node) => [node.id, { x: node.x ?? 0, y: node.y ?? 0 }]));
  const rows = [...new Set([...at.values()].map((point) => point.y))];
  const routes = (graph.edges ?? []).map((edge) => ({ edge, points: route(edge) }));

  // Lines meeting one idea sit side by side, in the order ELK gave their ends.
  const radius = sizes.circle / 2;
  const span = radius * 1.2;
  const outs = sideBySide(routes, span, (route) => route.edge.sources[0], (points) => points[0]);
  const ins = sideBySide(routes, span, (route) => route.edge.targets[0], (points) => points.at(-1));

  const lines = routes.flatMap(({ edge, points }): Line[] => {
    const [from, to] = [edge.sources[0], edge.targets[0]];
    const source = from && at.get(from);
    const target = to && at.get(to);
    if (!source || !target) return [];
    // Leave from the circle's rim, arrive just under the label.
    const out = outs.get(edge.id) ?? 0;
    const start = { x: source.x + sizes.width / 2 + out, y: source.y + radius - Math.sqrt(radius ** 2 - out ** 2) };
    const tip = {
      x: target.x + sizes.width / 2 + (ins.get(edge.id) ?? 0),
      y: target.y + (sizes.bottoms.get(to) ?? height) + TIP_GAP,
    };
    // Rows the line skips: it runs straight up through each, where ELK left room for it.
    const passes = rows
      .filter((row) => row < source.y && row > target.y)
      .sort((a, b) => b - a)
      .flatMap((row) => {
        const x = xAt(points, row + height / 2);
        return [{ x, y: row + height }, { x, y: row }];
      });
    const waypoints = [start, ...passes, { x: tip.x, y: tip.y + ARROW_LENGTH }];
    const half = ARROW_WIDTH / 2;
    return [
      {
        from,
        to,
        path: curve(waypoints),
        arrow: `M${tip.x},${tip.y}L${tip.x - half},${tip.y + ARROW_LENGTH}L${tip.x + half},${tip.y + ARROW_LENGTH}Z`,
      },
    ];
  });

  return { at, lines };
}

function route(edge: ElkExtendedEdge): ElkPoint[] {
  const section = edge.sections?.[0];
  return section ? [section.startPoint, ...(section.bendPoints ?? []), section.endPoint] : [];
}

/**
 * Each line's offset from the middle of the idea it meets at `end`, so lines there don't overlap;
 * all of an idea's lines fit within `span`.
 */
function sideBySide<T extends { edge: ElkExtendedEdge; points: ElkPoint[] }>(
  routes: T[],
  span: number,
  idea: (route: T) => string | undefined,
  end: (points: ElkPoint[]) => ElkPoint | undefined,
): Map<string, number> {
  const groups = new Map<string | undefined, T[]>();
  for (const route of routes) groups.set(idea(route), [...(groups.get(idea(route)) ?? []), route]);
  const offsets = new Map<string, number>();
  for (const group of groups.values()) {
    group.sort((a, b) => (end(a.points)?.x ?? 0) - (end(b.points)?.x ?? 0));
    const step = group.length > 1 ? Math.min(SPREAD, span / (group.length - 1)) : 0;
    group.forEach((route, index) => offsets.set(route.edge.id, (index - (group.length - 1) / 2) * step));
  }
  return offsets;
}

/** Where the route crosses the height `y`. */
function xAt(points: ElkPoint[], y: number): number {
  for (const [index, a] of points.entries()) {
    const b = points[index + 1];
    if (!b || (y - a.y) * (y - b.y) > 0) continue;
    return a.y === b.y ? a.x : a.x + ((b.x - a.x) * (y - a.y)) / (b.y - a.y);
  }
  return points[0]?.x ?? 0;
}

/**
 * A smooth path through the points, upright at each one: a straight run where two points line up,
 * otherwise an S-curve that stays between their heights, so it never reaches into a row of ideas.
 */
function curve(points: ElkPoint[]): string {
  const [first, ...rest] = points;
  if (!first) return "";
  let path = `M${first.x},${first.y}`;
  let previous = first;
  for (const point of rest) {
    const middle = (previous.y + point.y) / 2;
    path +=
      previous.x === point.x
        ? `L${point.x},${point.y}`
        : `C${previous.x},${middle} ${point.x},${middle} ${point.x},${point.y}`;
    previous = point;
  }
  return path;
}

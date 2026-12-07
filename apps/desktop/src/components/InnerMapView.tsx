import { useMemo, useState } from "react";
import type { IdeaState } from "../data/sample";
import { CURRENT_RING, STATE_COLOR } from "../lib/ideaStates";
import { useInnerMap } from "../lib/maps";
import { FlowGraph } from "./FlowGraph";

type StepData = { title: string; state: IdeaState; current: boolean };

interface InnerMapViewProps {
  project: string;
  /** The idea's id. */
  idea: string;
}

/**
 * An idea's inner map: its small steps, each above the steps it builds on, laid out and lit like
 * the idea graph. Fills its parent.
 */
export function InnerMapView({ project, idea }: InnerMapViewProps) {
  const { map, problem } = useInnerMap(project, idea);
  const [hovered, setHovered] = useState<string | null>(null);
  const nodes = useMemo(
    () =>
      (map?.steps ?? []).map((step) => ({
        id: step.id,
        data: { title: step.title, state: step.state, current: step.id === map?.current },
      })),
    [map],
  );
  const edges = useMemo(
    () => (map?.steps ?? []).flatMap((step) => step.buildsOn.map((from): [string, string] => [from, step.id])),
    [map],
  );

  if (!map) return problem ? <p className="px-8 py-6 text-faint">{problem}</p> : null;
  if (map.steps.length === 0) {
    return <p className="px-8 py-6 text-faint">Its inner map is built in the first lesson.</p>;
  }
  return (
    <div className="relative h-full">
      <FlowGraph
        nodes={nodes}
        edges={edges}
        render={showStep}
        focus={hovered}
        onNodeEnter={setHovered}
        onNodeLeave={() => setHovered(null)}
      />
    </div>
  );
}

const showStep = (data: StepData) => <StepCard {...data} />;

/** A step as a small card, its border in the colour of how well it's held. */
function StepCard({ title, state, current }: StepData) {
  return (
    <div
      className={`w-40 rounded-lg border bg-bg px-3 py-2 text-center text-xs leading-snug ${
        current ? "text-text" : "text-muted"
      }`}
      style={{ borderColor: STATE_COLOR[state], boxShadow: current ? CURRENT_RING : undefined }}
    >
      {title}
    </div>
  );
}

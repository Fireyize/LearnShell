import { useCallback, useEffect, useState } from "react";
import { AGENT_NAMES, type AgentStatus, detectAgents } from "../lib/commands";

type Detection =
  | { state: "checking" }
  | { state: "done"; agents: AgentStatus[] }
  | { state: "failed"; message: string };

/** Shows which agents LearnShell can teach with on this machine. */
export function AgentList() {
  const [detection, setDetection] = useState<Detection>({ state: "checking" });

  const check = useCallback(() => {
    setDetection({ state: "checking" });
    detectAgents().then(
      (agents) => setDetection({ state: "done", agents }),
      (error: unknown) => setDetection({ state: "failed", message: String(error) }),
    );
  }, []);

  useEffect(check, [check]);

  return (
    <section className="flex flex-col gap-3">
      <div className="flex items-center justify-between">
        <h2 className="text-sm font-medium">Agents</h2>
        <button
          type="button"
          onClick={check}
          disabled={detection.state === "checking"}
          className="text-xs text-muted transition hover:text-text disabled:opacity-50"
        >
          {detection.state === "checking" ? "Checking…" : "Check again"}
        </button>
      </div>

      {detection.state === "failed" ? (
        <p className="text-sm text-muted">Couldn't check for agents: {detection.message}</p>
      ) : (
        <ul className="grid grid-cols-2 gap-3">
          {detection.state === "done"
            ? detection.agents.map((status) => <AgentCard key={status.agent} status={status} />)
            : Object.keys(AGENT_NAMES).map((id) => <AgentCardSkeleton key={id} />)}
        </ul>
      )}

      <p className="text-xs leading-relaxed text-muted">
        LearnShell starts each agent's own program, which uses your existing sign-in. Your logins
        never pass through LearnShell.
      </p>
    </section>
  );
}

function AgentCard({ status }: { status: AgentStatus }) {
  const name = AGENT_NAMES[status.agent];

  return (
    <li className="flex flex-col gap-1.5 rounded-xl border border-border bg-surface px-4 py-3">
      <div className="flex items-center gap-2">
        <span
          className={`size-2 rounded-full ${status.installed ? "bg-ok" : "bg-muted/40"}`}
          aria-hidden="true"
        />
        <span className="text-sm font-medium">{name}</span>
      </div>
      <span className="text-xs text-muted">
        {status.installed
          ? `Ready${status.version ? ` · v${status.version}` : ""}`
          : `Not found. Install ${name}, sign in, then check again.`}
      </span>
    </li>
  );
}

function AgentCardSkeleton() {
  return <li className="h-[62px] animate-pulse rounded-xl border border-border bg-surface" />;
}

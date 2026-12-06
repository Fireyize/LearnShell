import { useEffect, useState, type ReactNode } from "react";
import { ICON_STYLES, setIconStyle, useIconStyle } from "../icons/style";
import { AGENT_NAMES, appVersion, detectAgents, type AgentStatus } from "../lib/commands";

const PROMPTS = [
  {
    name: "General chat",
    text: "You are the LearnShell assistant. You can read every project and its sources, create projects, add sources, and change the plan. Explain what you changed in one or two sentences.",
  },
  {
    name: "Teacher",
    text: "Find out what the learner already holds, then build toward the goal one reasoning step at a time. After each step, ask for a free answer with reasoning. Judge understanding only from that reasoning, never from self-ratings.",
  },
];

export function SettingsView() {
  const [agents, setAgents] = useState<AgentStatus[] | null>(null);
  const [version, setVersion] = useState<string | null>(null);
  const iconStyle = useIconStyle();

  useEffect(() => {
    detectAgents().then(setAgents, () => setAgents([]));
    appVersion().then(setVersion, () => setVersion(null));
  }, []);

  return (
    <div className="mx-auto max-w-2xl px-8 py-8">
      <h1 className="text-xl font-semibold tracking-tight">Settings</h1>

      {/* Experiment: compare icon sets, then keep one and remove this switch. */}
      <Section title="Icons (experiment)">
        <div className="flex gap-1 p-1.5">
          {ICON_STYLES.map((style) => (
            <button
              key={style.id}
              type="button"
              onClick={() => setIconStyle(style.id)}
              className={`flex-1 rounded-md px-3 py-1.5 transition-colors ${
                iconStyle === style.id ? "bg-hover text-text" : "text-muted hover:text-text"
              }`}
            >
              {style.label}
            </button>
          ))}
        </div>
      </Section>

      <Section title="Agents">
        {agents === null ? (
          <Row label="Looking for agents…" />
        ) : (
          agents.map((status) => (
            <Row
              key={status.agent}
              label={AGENT_NAMES[status.agent]}
              value={status.installed ? (status.version ?? "installed") : "not installed"}
            />
          ))
        )}
      </Section>

      {PROMPTS.map((prompt) => (
        <Section key={prompt.name} title={`${prompt.name} prompt`} bare>
          <textarea
            defaultValue={prompt.text}
            className="min-h-32 w-full resize-y rounded-lg border border-line bg-raised px-3.5 py-3 font-mono text-[0.8125rem] leading-relaxed outline-none focus:border-line-strong"
          />
        </Section>
      ))}

      <Section title="Server">
        <Row label="Address">
          <input
            defaultValue="http://homeserver:4580"
            className="w-56 bg-transparent text-right font-mono text-xs outline-none"
          />
        </Row>
        <Row label="Sync" value="not connected yet" />
      </Section>

      <Section title="About">
        <Row label="Version" value={version ?? "–"} />
      </Section>
    </div>
  );
}

function Section({ title, bare, children }: { title: string; bare?: boolean; children: ReactNode }) {
  return (
    <section className="mt-8">
      <h2 className="mb-2 text-xs text-faint">{title}</h2>
      {bare ? children : <div className="overflow-hidden rounded-lg border border-line">{children}</div>}
    </section>
  );
}

function Row({ label, value, children }: { label: string; value?: string; children?: ReactNode }) {
  return (
    <div className="flex items-center justify-between border-line px-3.5 py-3 not-first:border-t">
      <span>{label}</span>
      {value !== undefined && <span className="font-mono text-xs text-muted">{value}</span>}
      {children}
    </div>
  );
}

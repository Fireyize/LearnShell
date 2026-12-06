import { useCallback, useEffect, useState, type FormEvent, type ReactNode } from "react";
import { useLibrary } from "../data/library";
import { ICON_STYLES, setIconStyle, useIconStyle } from "../icons/style";
import {
  AGENT_NAMES,
  appVersion,
  connectServer,
  detectAgents,
  disconnectServer,
  moveToServer,
  serverStatus,
  type AgentStatus,
  type ServerStatus,
} from "../lib/commands";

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

      <Section title="Icons">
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

      <ServerSection />

      <Section title="About">
        <Row label="Version" value={version ?? "–"} />
      </Section>
    </div>
  );
}

const BUTTON = "rounded-md border border-line px-3 py-1 text-xs transition-colors hover:bg-hover disabled:opacity-50";
const FIELD = "w-64 bg-transparent text-right font-mono text-xs outline-none placeholder:text-faint";

/** Where the data lives: on this computer until a server is connected, then on the server. */
function ServerSection() {
  const { reload } = useLibrary();
  const [status, setStatus] = useState<ServerStatus | null>(null);
  const [address, setAddress] = useState("");
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(() => serverStatus().then(setStatus, (reason) => setError(String(reason))), []);
  useEffect(() => void refresh(), [refresh]);

  /** Runs one server action, then shows the data from wherever it lives now. */
  const run = async (action: () => Promise<unknown>) => {
    setBusy(true);
    setError(null);
    try {
      await action();
      await Promise.all([refresh(), reload()]);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  };

  const connect = (event: FormEvent) => {
    event.preventDefault();
    void run(async () => {
      await connectServer(address, code);
      setCode("");
    });
  };

  if (!status) return null;
  const projects = (count: number) => `${count} ${count === 1 ? "project" : "projects"}`;

  return (
    <Section title="Server">
      {status.address === null ? (
        <form onSubmit={connect}>
          <Row label="Data" value="on this computer" />
          <Row label="Address">
            <input
              value={address}
              onChange={(event) => setAddress(event.target.value)}
              placeholder="http://192.168.1.20:4580"
              className={FIELD}
            />
          </Row>
          <Row
            label={
              <span>
                Pairing code
                <span className="block text-xs text-faint">In the server's log in Portainer.</span>
              </span>
            }
          >
            <input
              value={code}
              onChange={(event) => setCode(event.target.value)}
              placeholder="ABCD-2345"
              className={FIELD}
            />
          </Row>
          <Row label={error ?? ""}>
            <button type="submit" disabled={busy || !address.trim() || !code.trim()} className={BUTTON}>
              Connect
            </button>
          </Row>
        </form>
      ) : (
        <>
          <Row label="Address" value={status.address} />
          <Row label="Status" value={status.problem ?? "connected"} />
          {status.localProjects > 0 && (
            <Row
              label={
                <span>
                  {projects(status.localProjects)} on this computer
                  <span className="block text-xs text-faint">Moving deletes them here once the server has them.</span>
                </span>
              }
            >
              <button
                type="button"
                disabled={busy || status.problem !== null}
                onClick={() => void run(moveToServer)}
                className={BUTTON}
              >
                Move to server
              </button>
            </Row>
          )}
          <Row label={error ?? ""}>
            <button type="button" disabled={busy} onClick={() => void run(disconnectServer)} className={BUTTON}>
              Disconnect
            </button>
          </Row>
        </>
      )}
    </Section>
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

function Row({ label, value, children }: { label: ReactNode; value?: string; children?: ReactNode }) {
  return (
    <div className="flex items-center justify-between border-line px-3.5 py-3 not-first:border-t">
      <span>{label}</span>
      {value !== undefined && <span className="font-mono text-xs text-muted">{value}</span>}
      {children}
    </div>
  );
}

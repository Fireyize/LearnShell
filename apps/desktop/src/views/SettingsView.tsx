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
  /** What the last action did, or why it failed. */
  const [message, setMessage] = useState<string | null>(null);
  const [confirmingDisconnect, setConfirmingDisconnect] = useState(false);

  const refresh = useCallback(
    () =>
      serverStatus().then((next) => {
        setStatus(next);
        // The last server's address, so connecting again only needs a code.
        setAddress((typed) => typed || (next.address ?? ""));
      }, (reason) => setMessage(String(reason))),
    [],
  );
  useEffect(() => void refresh(), [refresh]);

  /** Runs one server action, then shows the data from wherever it lives now. */
  const run = async (action: () => Promise<string | null>) => {
    setBusy(true);
    setMessage(null);
    try {
      setMessage(await action());
    } catch (reason) {
      setMessage(String(reason));
    } finally {
      await Promise.all([refresh(), reload()]);
      setBusy(false);
      setConfirmingDisconnect(false);
    }
  };

  const connect = (event: FormEvent) => {
    event.preventDefault();
    void run(async () => {
      const moved = await connectServer(address, code);
      setCode("");
      return moved > 0 ? `Connected. ${projects(moved)} moved to the server.` : "Connected.";
    });
  };

  if (!status) return null;

  return (
    <Section title="Server">
      {!status.connected ? (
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
          <Row label={<Labelled text="Pairing code" hint="The newest one in the server's log in Portainer." />}>
            <input
              value={code}
              onChange={(event) => setCode(event.target.value)}
              placeholder="ABCD-2345"
              className={FIELD}
            />
          </Row>
          <Row label={message ?? ""}>
            <button type="submit" disabled={busy || !address.trim() || !code.trim()} className={BUTTON}>
              {busy ? "Connecting…" : "Connect"}
            </button>
          </Row>
        </form>
      ) : (
        <>
          <Row label="Address" value={status.address ?? ""} />
          <Row label="Status" value={status.problem ?? "connected"} />
          {status.localProjects > 0 && (
            <Row
              label={
                <Labelled
                  text={`${projects(status.localProjects)} on this computer`}
                  hint="Moving deletes them here once the server has them."
                />
              }
            >
              <button
                type="button"
                disabled={busy || status.problem !== null}
                onClick={() =>
                  void run(async () => `${projects(await moveToServer())} moved to the server.`)
                }
                className={BUTTON}
              >
                Move to server
              </button>
            </Row>
          )}
          {confirmingDisconnect ? (
            <Row
              label={
                <Labelled
                  text="Disconnect?"
                  hint="Your projects stay on the server. Connecting again needs a new code from its log."
                />
              }
            >
              <div className="flex gap-2">
                <button type="button" onClick={() => setConfirmingDisconnect(false)} className={BUTTON}>
                  Cancel
                </button>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() =>
                    void run(async () => {
                      await disconnectServer();
                      return null;
                    })
                  }
                  className={BUTTON}
                >
                  Disconnect
                </button>
              </div>
            </Row>
          ) : (
            <Row label={message ?? ""}>
              <button type="button" disabled={busy} onClick={() => setConfirmingDisconnect(true)} className={BUTTON}>
                Disconnect
              </button>
            </Row>
          )}
        </>
      )}
    </Section>
  );
}

function projects(count: number) {
  return `${count} ${count === 1 ? "project" : "projects"}`;
}

/** A row label with a quieter line of explanation under it. */
function Labelled({ text, hint }: { text: string; hint: string }) {
  return (
    <span>
      {text}
      <span className="block text-xs text-faint">{hint}</span>
    </span>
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

import { useCallback, useEffect, useState, type FormEvent, type ReactNode } from "react";
import { useLibrary } from "../data/library";
import { ICON_STYLES, setIconStyle, useIconStyle } from "../icons/style";
import {
  AGENT_NAMES,
  appVersion,
  checkUpdate,
  connectServer,
  detectAgents,
  disconnectServer,
  installUpdate,
  moveToServer,
  pairingCode,
  serverStatus,
  type AgentStatus,
  type ServerStatus,
} from "../lib/commands";
import { addRule, deleteRule, editRule, listRules, SCOPES, type Rule } from "../lib/rules";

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

      <RulesSection />

      <ServerSection />

      <Section title="About">
        <VersionRow version={version} />
      </Section>
    </div>
  );
}

const BUTTON = "rounded-md border border-line px-3 py-1 text-xs transition-colors hover:bg-hover disabled:opacity-50";
const FIELD = "w-64 bg-transparent text-right font-mono text-xs outline-none placeholder:text-faint";
const RULE_FIELD = "block field-sizing-content w-full resize-none bg-transparent outline-none placeholder:text-faint";

/** Whether a key press in a text box means "done": Enter without Shift, outside an IME composition. */
const done = (event: React.KeyboardEvent) => event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing;

/**
 * The learner's standing rules for the agents, by who follows them. Each turn gets them after the
 * prompt the app ships with. Agents propose rules in the chats; here they're changed or written.
 */
function RulesSection() {
  const { projects } = useLibrary();
  const [rules, setRules] = useState<Rule[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  const load = useCallback(() => listRules().then(setRules, (reason) => setProblem(String(reason))), []);
  // Loads again when the library does, for example after connecting a server.
  useEffect(() => void load(), [load, projects]);

  const run = async (action: () => Promise<unknown>) => {
    setProblem(null);
    try {
      await action();
    } catch (reason) {
      setProblem(String(reason));
    }
    await load();
  };

  return (
    <Section title="Rules">
      {SCOPES.map(({ scope, name }) => (
        <div key={scope} className="border-line not-first:border-t">
          <h3 className="px-3.5 pt-3 pb-1 text-xs text-faint">{name}</h3>
          {rules
            ?.filter((rule) => rule.scope === scope)
            .map((rule) => <RuleRow key={rule.id} rule={rule} run={run} />)}
          <NewRule onAdd={(text) => run(() => addRule(scope, text))} />
        </div>
      ))}
      {problem && <p className="border-t border-line px-3.5 py-3 text-xs text-muted">{problem}</p>}
    </Section>
  );
}

/** One rule, changed in place and saved when the box is left; deleting asks first. */
function RuleRow({ rule, run }: { rule: Rule; run: (action: () => Promise<unknown>) => Promise<void> }) {
  const [text, setText] = useState(rule.text);
  const [confirming, setConfirming] = useState(false);
  useEffect(() => setText(rule.text), [rule.text]);

  const save = () => {
    const changed = text.trim();
    if (changed && changed !== rule.text) void run(() => editRule(rule, changed));
    else setText(rule.text);
  };

  return (
    <div className="group flex items-start gap-3 px-3.5 py-1.5">
      <textarea
        value={text}
        rows={1}
        onChange={(event) => setText(event.target.value)}
        onBlur={save}
        onKeyDown={(event) => {
          if (!done(event)) return;
          event.preventDefault();
          event.currentTarget.blur();
        }}
        className={RULE_FIELD}
      />
      {confirming ? (
        <div className="flex shrink-0 gap-2">
          <button type="button" onClick={() => setConfirming(false)} className={BUTTON}>
            Cancel
          </button>
          <button type="button" onClick={() => void run(() => deleteRule(rule))} className={BUTTON}>
            Delete
          </button>
        </div>
      ) : (
        <button
          type="button"
          onClick={() => setConfirming(true)}
          className="shrink-0 text-xs text-faint opacity-0 transition-opacity group-hover:opacity-100 hover:text-text focus:opacity-100"
        >
          Delete
        </button>
      )}
    </div>
  );
}

/** A box to write a new rule in; Enter adds it. */
function NewRule({ onAdd }: { onAdd: (text: string) => Promise<void> }) {
  const [text, setText] = useState("");
  return (
    <textarea
      value={text}
      rows={1}
      placeholder="Add a rule"
      onChange={(event) => setText(event.target.value)}
      onKeyDown={(event) => {
        if (!done(event)) return;
        event.preventDefault();
        const added = text.trim();
        if (!added) return;
        setText("");
        void onAdd(added);
      }}
      className={`${RULE_FIELD} px-3.5 pt-1.5 pb-3`}
    />
  );
}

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
          {status.version && <Row label="Server version" value={status.version} />}
          <AddDevice disabled={busy || status.problem !== null} />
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
                  hint="Your projects stay on the server. Connecting again needs a new pairing code."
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

/**
 * Shows the code that connects another computer or phone to this server, so only the first device
 * needs the server's log.
 */
function AddDevice({ disabled }: { disabled: boolean }) {
  const [code, setCode] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const shown = code !== null;

  // Once a device uses the code, the server makes a fresh one, so the shown code stays one that works.
  useEffect(() => {
    if (!shown) return;
    const timer = setInterval(() => pairingCode().then(setCode, () => {}), 3000);
    return () => clearInterval(timer);
  }, [shown]);

  const show = () => {
    setError(null);
    pairingCode().then(setCode, (reason) => setError(String(reason)));
  };

  const copy = () => {
    if (!code) return;
    void navigator.clipboard.writeText(code).then(() => {
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    });
  };

  if (!shown) {
    return (
      <Row label={<Labelled text="Add a device" hint={error ?? "Shows a code that connects another computer or phone."} />}>
        <button type="button" disabled={disabled} onClick={show} className={BUTTON}>
          Show code
        </button>
      </Row>
    );
  }

  return (
    <Row
      label={
        <Labelled
          text={<span className="animate-fade font-mono text-base tracking-widest">{code}</span>}
          hint="On the new device, enter this server's address and this code. It works once."
        />
      }
    >
      <div className="flex gap-2">
        <button type="button" onClick={copy} className={BUTTON}>
          {copied ? "Copied" : "Copy"}
        </button>
        <button type="button" onClick={() => setCode(null)} className={BUTTON}>
          Done
        </button>
      </div>
    </Row>
  );
}

type UpdateState =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "current" }
  | { kind: "available"; version: string }
  | { kind: "installing" }
  | { kind: "failed"; message: string };

/**
 * The app's version, with updates from GitHub. It checks quietly when Settings opens, and
 * installs only when the owner clicks Update.
 */
function VersionRow({ version }: { version: string | null }) {
  const [update, setUpdate] = useState<UpdateState>({ kind: "idle" });

  const check = useCallback(async (quiet: boolean) => {
    setUpdate({ kind: "checking" });
    try {
      const found = await checkUpdate();
      setUpdate(found ? { kind: "available", version: found.version } : { kind: "current" });
    } catch (reason) {
      // Offline, or no release yet: a quiet check just leaves the button for later.
      setUpdate(quiet ? { kind: "idle" } : { kind: "failed", message: String(reason) });
    }
  }, []);
  useEffect(() => void check(true), [check]);

  const install = async () => {
    setUpdate({ kind: "installing" });
    try {
      await installUpdate();
    } catch (reason) {
      setUpdate({ kind: "failed", message: String(reason) });
    }
  };

  const hint =
    update.kind === "current"
      ? "This is the newest version."
      : update.kind === "available"
        ? `Version ${update.version} is ready.`
        : update.kind === "installing"
          ? "Downloading. LearnShell restarts by itself when it's done."
          : update.kind === "failed"
            ? update.message
            : null;

  return (
    <Row label={hint ? <Labelled text="Version" hint={hint} /> : "Version"}>
      <div className="flex items-center gap-3">
        <span className="font-mono text-xs text-muted">{version ?? "–"}</span>
        {update.kind === "available" ? (
          <button type="button" onClick={() => void install()} className={BUTTON}>
            Update
          </button>
        ) : (
          <button
            type="button"
            disabled={update.kind === "checking" || update.kind === "installing"}
            onClick={() => void check(false)}
            className={BUTTON}
          >
            {update.kind === "checking" ? "Checking…" : update.kind === "installing" ? "Updating…" : "Check for updates"}
          </button>
        )}
      </div>
    </Row>
  );
}

function projects(count: number) {
  return `${count} ${count === 1 ? "project" : "projects"}`;
}

/** A row label with a quieter line of explanation under it. */
function Labelled({ text, hint }: { text: ReactNode; hint: string }) {
  return (
    <span>
      {text}
      <span className="block text-xs text-faint">{hint}</span>
    </span>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mt-8">
      <h2 className="mb-2 text-xs text-faint">{title}</h2>
      <div className="overflow-hidden rounded-lg border border-line">{children}</div>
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

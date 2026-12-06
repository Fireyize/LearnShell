// Typed wrappers around the Rust commands in `src-tauri/src/lib.rs`.
import { invoke } from "@tauri-apps/api/core";

export type AgentId = "claudeCode" | "codex";

export interface AgentStatus {
  agent: AgentId;
  installed: boolean;
  version: string | null;
}

export const AGENT_NAMES: Record<AgentId, string> = {
  claudeCode: "Claude Code",
  codex: "Codex",
};

export function appVersion(): Promise<string> {
  return invoke("app_version");
}

/** Looks for a newer release on GitHub. Resolves to `null` when this is the newest version. */
export function checkUpdate(): Promise<{ version: string } | null> {
  return invoke("check_update");
}

/** Installs the update the last check found; the app restarts into the new version. */
export function installUpdate(): Promise<void> {
  return invoke("install_update");
}

export function detectAgents(): Promise<AgentStatus[]> {
  return invoke("detect_agents");
}

/** Sends a request to the LearnShell API, wherever the data lives. `path` is below `/api`, like `/projects`. */
export function api<T>(method: "GET" | "POST" | "PUT" | "DELETE", path: string, body?: unknown): Promise<T> {
  return invoke("api", { method, path, body: body ?? null });
}

/** Fills the data on this computer with `data` if it was created on this start. */
export function seedLocal(data: unknown): Promise<boolean> {
  return invoke("seed_local", { data });
}

export interface ServerStatus {
  /** Whether the data lives on the server right now. */
  connected: boolean;
  /** The connected server, or the last one, to fill in when connecting again. */
  address: string | null;
  /** Why the connected server can't be used right now. */
  problem: string | null;
  /** Projects still on this computer, ready to move to the server. */
  localProjects: number;
}

export function serverStatus(): Promise<ServerStatus> {
  return invoke("server_status");
}

/**
 * Pairs with the server using the pairing code from its log (the server's access key works too).
 * An empty server gets this computer's projects right away; resolves to how many moved.
 */
export function connectServer(address: string, code: string): Promise<number> {
  return invoke("connect_server", { address, code });
}

/** Stops using the server and removes this computer's key there. The projects stay on the server. */
export function disconnectServer(): Promise<void> {
  return invoke("disconnect_server");
}

/** Moves the data on this computer to the connected server. Resolves to how many projects moved. */
export function moveToServer(): Promise<number> {
  return invoke("move_to_server");
}

/** The code that pairs another device with the connected server: the newest one in its log. */
export async function pairingCode(): Promise<string> {
  return (await api<{ code: string }>("GET", "/pairing-code")).code;
}

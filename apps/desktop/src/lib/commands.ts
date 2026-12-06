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

export function detectAgents(): Promise<AgentStatus[]> {
  return invoke("detect_agents");
}

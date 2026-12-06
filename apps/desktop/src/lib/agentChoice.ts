// Which agent and model the chats use, remembered on this device. The models come from the agents
// installed on this computer.
import { useEffect, useState, useSyncExternalStore } from "react";
import { agentModels, detectAgents, type AgentId, type AgentModel } from "./commands";

export interface AgentChoice {
  agent: AgentId;
  model: string;
}

export interface AgentOption {
  agent: AgentId;
  models: AgentModel[];
}

const KEY = "chat-agent";
/** What a new chat uses on Claude Code before the learner picks something else. */
const CLAUDE_DEFAULT = "opus";
const listeners = new Set<() => void>();

function read(): AgentChoice | null {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? "null") as AgentChoice | null;
    if (saved && typeof saved.agent === "string" && typeof saved.model === "string") return saved;
  } catch {
    // Storage can be unavailable or hold something else; pick the default instead.
  }
  return null;
}

let saved = read();

export function setAgentChoice(choice: AgentChoice) {
  saved = choice;
  try {
    localStorage.setItem(KEY, JSON.stringify(choice));
  } catch {
    // Not remembered this time; the choice still applies until the app closes.
  }
  for (const listener of listeners) listener();
}

// Asked once per start: finding the agents starts each of them.
let options: Promise<AgentOption[]> | null = null;

function loadOptions(): Promise<AgentOption[]> {
  options ??= detectAgents().then((agents) =>
    Promise.all(
      agents
        .filter((status) => status.installed)
        .map(async (status) => ({
          agent: status.agent,
          models: await agentModels(status.agent).catch(() => []),
        })),
    ).then((found) => found.filter((option) => option.models.length > 0)),
  );
  return options;
}

/** The installed agents with their models, and the one in use. `null` while still looking. */
export function useAgentChoice(): { options: AgentOption[] | null; choice: AgentChoice | null } {
  const [found, setFound] = useState<AgentOption[] | null>(null);
  const current = useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => saved,
  );

  useEffect(() => {
    let live = true;
    loadOptions().then(
      (loaded) => live && setFound(loaded),
      () => live && setFound([]),
    );
    return () => {
      live = false;
    };
  }, []);

  if (!found) return { options: null, choice: null };
  return { options: found, choice: valid(current, found) };
}

/** The saved choice if it's still installed, otherwise the first agent with its default model. */
function valid(choice: AgentChoice | null, found: AgentOption[]): AgentChoice | null {
  const option = found.find((candidate) => candidate.agent === choice?.agent);
  if (choice && option?.models.some((model) => model.id === choice.model)) return choice;
  const first = found[0];
  const model = first?.models.find((candidate) => candidate.id === CLAUDE_DEFAULT) ?? first?.models[0];
  return first && model ? { agent: first.agent, model: model.id } : null;
}

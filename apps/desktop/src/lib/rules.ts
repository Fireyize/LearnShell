// The learner's standing rules for the agents. An agent proposes one as `<rule scope="…">…</rule>`
// in its message (see `src-tauri/prompts/rules.md`); it's saved only when the learner says yes.
import { updateMessage } from "./chats";
import { api, type ChatMessage } from "./commands";

/** Who follows a rule: every agent, the general chat, the project chats or the teacher. */
export type Scope = "all" | "general" | "project" | "lesson";

export const SCOPES: { scope: Scope; name: string }[] = [
  { scope: "all", name: "All agents" },
  { scope: "general", name: "General chat" },
  { scope: "project", name: "Project chats" },
  { scope: "lesson", name: "Teacher" },
];

export interface Rule {
  id: string;
  scope: Scope;
  text: string;
  position: number;
  createdAt: string;
}

/** What the learner did with the rule a message proposed. */
export type RuleState = "saved" | "dismissed";

/** A rule an agent proposed; `scope` is `null` when it named none the app knows. */
export interface Proposal {
  scope: Scope | null;
  text: string;
}

const OPEN_TAG = "<rule";
const RULE = /<rule(?:\s+scope="([^"]*)")?\s*>([\s\S]*?)<\/rule>/g;

/**
 * The message without its rule tags, and the first rule it proposes. A tag still arriving is
 * hidden until it's complete.
 */
export function splitRule(text: string): { text: string; rule: Proposal | null } {
  let rule: Proposal | null = null;
  let rest = text.replace(RULE, (_, scope: string | undefined, body: string) => {
    const known = SCOPES.find((candidate) => candidate.scope === scope)?.scope ?? null;
    rule ??= { scope: known, text: body.trim() };
    return "";
  });
  const open = rest.indexOf(OPEN_TAG);
  if (open >= 0) rest = rest.slice(0, open);
  else {
    for (let length = Math.min(OPEN_TAG.length - 1, rest.length); length > 0; length--) {
      if (rest.endsWith(OPEN_TAG.slice(0, length))) {
        rest = rest.slice(0, -length);
        break;
      }
    }
  }
  return { text: rest.replace(/\n{3,}/g, "\n\n").trim(), rule };
}

export const listRules = () => api<Rule[]>("GET", "/rules");

/** Adds a rule at the end; with `messageId`, the message that proposed it is marked saved too. */
export const addRule = (scope: Scope, text: string, messageId?: string) =>
  api<Rule>("POST", "/rules", { scope, text, messageId });

export const editRule = (rule: Rule, text: string) =>
  api<Rule>("PUT", `/rules/${encodeURIComponent(rule.id)}`, { scope: rule.scope, text });

export const deleteRule = (rule: Rule) => api<null>("DELETE", `/rules/${encodeURIComponent(rule.id)}`);

const dismissRule = (messageId: string) =>
  api<null>("PUT", `/messages/${encodeURIComponent(messageId)}/rule`, { state: "dismissed" });

/** Messages whose rule is being saved or dismissed right now, so a second click does nothing. */
const deciding = new Set<string>();

/**
 * Saves the rule `message` proposed, or dismisses it, and shows that on the message. A rule without
 * a known scope goes to `place`, the agent that proposed it.
 */
export async function decideRule(message: ChatMessage, rule: Proposal, place: Scope, state: RuleState) {
  if (message.ruleState || deciding.has(message.id)) return;
  deciding.add(message.id);
  try {
    if (state === "saved") await addRule(rule.scope ?? place, rule.text, message.id);
    else await dismissRule(message.id);
    updateMessage(message.id, { ruleState: state, ruleProblem: undefined });
  } catch (error) {
    const verb = state === "saved" ? "save" : "dismiss";
    updateMessage(message.id, { ruleProblem: `Couldn't ${verb} it: ${String(error)}` });
  } finally {
    deciding.delete(message.id);
  }
}

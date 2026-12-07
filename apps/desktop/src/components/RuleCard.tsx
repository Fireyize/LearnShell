import type { ChatMessage } from "../lib/commands";
import { decideRule, SCOPES, splitRule, type Proposal, type Scope } from "../lib/rules";

interface RuleCardProps {
  message: ChatMessage;
  rule: Proposal;
  /** The agent that proposed it, whose scope a rule without one gets. */
  place: Scope;
  /** The newest message's rule, which the hotkeys act on. */
  active: boolean;
}

/** A rule an agent proposed: saved only when the learner says yes. */
export function RuleCard({ message, rule, place, active }: RuleCardProps) {
  const scope = SCOPES.find((candidate) => candidate.scope === (rule.scope ?? place))?.name;
  const state = message.ruleState;
  const decide = (next: "saved" | "dismissed") => void decideRule(message, rule, place, next);
  return (
    <div className="animate-rise rounded-xl border border-line px-4 py-3">
      <p className={`whitespace-pre-wrap ${state === "dismissed" ? "text-faint" : ""}`}>{rule.text}</p>
      <div className="mt-2 flex items-center justify-between gap-3 text-xs text-faint">
        <span>{scope}</span>
        {state ? (
          <span>{state === "saved" ? "Saved" : "Dismissed"}</span>
        ) : (
          <span className="flex gap-4">
            <button onClick={() => decide("dismissed")} className="transition-colors hover:text-text">
              Dismiss {active && <kbd>Ctrl+D</kbd>}
            </button>
            <button onClick={() => decide("saved")} className="text-text">
              Save {active && <kbd>Ctrl+S</kbd>}
            </button>
          </span>
        )}
      </div>
      {message.ruleProblem && <p className="mt-2 text-xs text-muted">{message.ruleProblem}</p>}
    </div>
  );
}

/** Ctrl+S saves the rule the newest message proposes, Ctrl+D dismisses it. */
export function ruleHotkey(
  event: KeyboardEvent | React.KeyboardEvent,
  messages: ChatMessage[] | null,
  place: Scope,
): boolean {
  if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return false;
  const key = event.key.toLowerCase();
  const last = messages?.at(-1);
  if ((key !== "s" && key !== "d") || last?.author !== "agent" || last.ruleState) return false;
  const { rule } = splitRule(last.text);
  if (!rule) return false;
  event.preventDefault();
  void decideRule(last, rule, place, key === "s" ? "saved" : "dismissed");
  return true;
}

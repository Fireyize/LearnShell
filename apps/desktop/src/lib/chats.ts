// The chats' messages and replies in progress, kept outside the screens so a reply keeps arriving
// while the learner looks at something else.
import { useCallback, useEffect, useSyncExternalStore } from "react";
import { chatMessages, sendChat, type AgentId, type Attachment, type ChatMessage } from "./commands";

export interface ChatState {
  /** `null` until loaded. */
  messages: ChatMessage[] | null;
  /** The answer so far while the agent writes; empty while it thinks; `null` when it's done. */
  reply: string | null;
  error: string | null;
}

const EMPTY: ChatState = { messages: null, reply: null, error: null };
const chats = new Map<string, ChatState>();
const listeners = new Set<() => void>();

function keyOf(project: string | null): string {
  return project ?? "";
}

function change(project: string | null, next: Partial<ChatState>) {
  const key = keyOf(project);
  chats.set(key, { ...(chats.get(key) ?? EMPTY), ...next });
  for (const listener of listeners) listener();
}

async function load(project: string | null) {
  try {
    change(project, { messages: await chatMessages(project) });
  } catch (error) {
    change(project, {
      messages: chats.get(keyOf(project))?.messages ?? [],
      error: `Couldn't load this chat: ${String(error)}`,
    });
  }
}

/** One chat: the general one without a project, otherwise that project's. */
export function useChat(project: string | null) {
  const state = useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => chats.get(keyOf(project)) ?? EMPTY,
  );

  // Load again on every visit, unless an answer is still coming: the data may have changed
  // elsewhere, for example on another device.
  useEffect(() => {
    if (chats.get(keyOf(project))?.reply == null) {
      change(project, { error: null });
      void load(project);
    }
  }, [project]);

  const send = useCallback(
    async (text: string, files: Attachment[], agent: AgentId, model: string) => {
      const mine: ChatMessage = {
        id: `pending-${Date.now()}`,
        projectId: project,
        author: "you",
        text,
        agent: "",
        model: "",
        files: files.map((file) => file.name),
        createdAt: new Date().toISOString(),
      };
      const before = chats.get(keyOf(project))?.messages ?? [];
      change(project, { messages: [...before, mine], reply: "", error: null });
      try {
        const paths = files.map((file) => file.path);
        const answer = await sendChat(project, text, paths, agent, model, (piece) =>
          change(project, { reply: (chats.get(keyOf(project))?.reply ?? "") + piece }),
        );
        change(project, { messages: [...(chats.get(keyOf(project))?.messages ?? []), answer], reply: null });
      } catch (error) {
        change(project, { reply: null, error: `Couldn't answer: ${String(error)}` });
      }
      // The saved messages, in case saving the learner's own one failed.
      await load(project);
    },
    [project],
  );

  return { ...state, send };
}

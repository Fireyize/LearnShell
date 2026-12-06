// The chats' and lessons' messages and replies in progress, kept outside the screens so a reply
// keeps arriving while the learner looks at something else.
import { useCallback, useEffect, useSyncExternalStore } from "react";
import {
  chatMessages,
  lessonMessages,
  sendChat,
  sendLesson,
  type AgentId,
  type Attachment,
  type ChatMessage,
  type Prerequisite,
} from "./commands";

export interface ChatState {
  /** `null` until loaded. */
  messages: ChatMessage[] | null;
  /** The answer so far while the agent writes; empty while it thinks; `null` when it's done. */
  reply: string | null;
  error: string | null;
}

const EMPTY: ChatState = { messages: null, reply: null, error: null };
/** Every conversation by its key: a chat's or a lesson's. */
const talks = new Map<string, ChatState>();
const listeners = new Set<() => void>();

function change(key: string, next: Partial<ChatState>) {
  talks.set(key, { ...(talks.get(key) ?? EMPTY), ...next });
  for (const listener of listeners) listener();
}

async function load(key: string, read: () => Promise<ChatMessage[]>) {
  try {
    change(key, { messages: await read() });
  } catch (error) {
    change(key, { messages: talks.get(key)?.messages ?? [], error: `Couldn't load this: ${String(error)}` });
  }
}

/**
 * Shows the learner's message right away if there is one, lets the agent answer, and keeps its
 * answer as it arrives. Loads the saved messages again at the end, in case saving one failed.
 */
async function talk(
  key: string,
  mine: ChatMessage | null,
  answer: (onText: (piece: string) => void) => Promise<ChatMessage>,
  read: () => Promise<ChatMessage[]>,
) {
  const before = talks.get(key)?.messages ?? [];
  change(key, { messages: mine ? [...before, mine] : before, reply: "", error: null });
  try {
    const saved = await answer((piece) => change(key, { reply: (talks.get(key)?.reply ?? "") + piece }));
    change(key, { messages: [...(talks.get(key)?.messages ?? []), saved], reply: null });
  } catch (error) {
    change(key, { reply: null, error: `Couldn't answer: ${String(error)}` });
  }
  await load(key, read);
}

function pending(project: string | null, text: string, files: string[]): ChatMessage {
  return {
    id: `pending-${Date.now()}`,
    projectId: project,
    author: "you",
    text,
    agent: "",
    model: "",
    files,
    createdAt: new Date().toISOString(),
  };
}

function useTalk(key: string, read: () => Promise<ChatMessage[]>): ChatState {
  const state = useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => talks.get(key) ?? EMPTY,
  );

  // Load again on every visit, unless an answer is still coming: the data may have changed
  // elsewhere, for example on another device.
  useEffect(() => {
    if (talks.get(key)?.reply == null) {
      change(key, { error: null });
      void load(key, read);
    }
  }, [key, read]);

  return state;
}

/** One chat: the general one without a project, otherwise that project's. */
export function useChat(project: string | null) {
  const key = `chat:${project ?? ""}`;
  const read = useCallback(() => chatMessages(project), [project]);
  const state = useTalk(key, read);

  const send = useCallback(
    (text: string, files: Attachment[], agent: AgentId, model: string) =>
      talk(
        key,
        pending(
          project,
          text,
          files.map((file) => file.name),
        ),
        (onText) =>
          sendChat(
            project,
            text,
            files.map((file) => file.path),
            agent,
            model,
            onText,
          ),
        read,
      ),
    [key, project, read],
  );

  return { ...state, send };
}

/**
 * One lesson in a project, named by its idea. `send` without text starts the lesson, or answers
 * the learner's last message again after a failed answer.
 */
export function useLesson(project: string, lesson: string, buildsOn: Prerequisite[]) {
  const key = `lesson:${project}\n${lesson}`;
  const read = useCallback(() => lessonMessages(project, lesson), [project, lesson]);
  const state = useTalk(key, read);

  const send = useCallback(
    (text: string | null, agent: AgentId, model: string) => {
      if (talks.get(key)?.reply != null) return;
      void talk(
        key,
        text === null ? null : { ...pending(project, text, []), lesson },
        (onText) => sendLesson(project, lesson, buildsOn, text, agent, model, onText),
        read,
      );
    },
    [key, project, lesson, buildsOn, read],
  );

  return { ...state, send };
}

// The chats' and lessons' messages and replies in progress, kept outside the screens so a reply
// keeps arriving while the learner looks at something else.
import { useCallback, useEffect, useSyncExternalStore } from "react";
import {
  chatMessages,
  lessonMessages,
  newChat,
  newLesson,
  sendChat,
  sendLesson,
  type AgentId,
  type Attachment,
  type ChatMessage,
  type Prerequisite,
  type Progress,
  type Sent,
} from "./commands";
import { useLibrary } from "../data/library";
import { reloadSources } from "./sources";
import { noteCache, noteWeek } from "./usage";

export interface ChatState {
  /** `null` until loaded. */
  messages: ChatMessage[] | null;
  /** The answer so far while the agent writes; empty while it thinks; `null` when it's done. */
  reply: string | null;
  /** What the agent did so far while it answers, newest last. */
  steps: string[];
  error: string | null;
  /** The earlier chat or lesson shown; `null` for the one in use. */
  chat: string | null;
}

const EMPTY: ChatState = { messages: null, reply: null, steps: [], error: null, chat: null };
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
  agent: AgentId,
  answer: (onProgress: (progress: Progress) => void) => Promise<Sent>,
  read: () => Promise<ChatMessage[]>,
) {
  const before = talks.get(key)?.messages ?? [];
  change(key, { messages: mine ? [...before, mine] : before, reply: "", steps: [], error: null });
  try {
    const sent = await answer((progress) => {
      const now = talks.get(key);
      if ("text" in progress) change(key, { reply: (now?.reply ?? "") + progress.text });
      else change(key, { steps: [...(now?.steps ?? []), progress.step] });
    });
    noteWeek(agent, sent.week);
    noteCache(agent, sent.message.chatId ?? key, sent.cache);
    change(key, { messages: [...(talks.get(key)?.messages ?? []), sent.message], reply: null, steps: [] });
  } catch (error) {
    change(key, { reply: null, steps: [], error: `Couldn't answer: ${String(error)}` });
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

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

function useTalk(key: string, read: () => Promise<ChatMessage[]>): ChatState {
  const state = useSyncExternalStore(subscribe, () => talks.get(key) ?? EMPTY);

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

/**
 * Which of a place's chats is shown: the one in use, or an earlier one the learner opened. `open`
 * shows an earlier one; `start` begins a fresh one with `begin`, and the old one stays.
 */
function useSwitch(key: string, what: string, begin: () => Promise<unknown>) {
  const chat = useSyncExternalStore(subscribe, () => talks.get(key)?.chat ?? null);

  /** Shows an earlier one; writing in it makes it the one in use again. */
  const open = useCallback(
    (id: string) => {
      if (talks.get(key)?.reply != null) return;
      change(key, { chat: id, messages: null, error: null });
    },
    [key],
  );

  const start = useCallback(async () => {
    if (talks.get(key)?.reply != null) return;
    try {
      await begin();
      change(key, { chat: null, messages: [], error: null });
    } catch (error) {
      change(key, { error: `Couldn't start a new ${what}: ${String(error)}` });
    }
  }, [key, what, begin]);

  return { chat, open, start };
}

/**
 * One chat: the general one without a project, otherwise that project's. Shows the chat in use
 * unless the learner opened an earlier one; a new chat keeps the old ones.
 */
export function useChat(project: string | null) {
  const key = `chat:${project ?? ""}`;
  const begin = useCallback(() => newChat(project), [project]);
  const { chat, open, start } = useSwitch(key, "chat", begin);
  const read = useCallback(() => chatMessages(project, chat), [project, chat]);
  const state = useTalk(key, read);
  const { reload } = useLibrary();

  const send = useCallback(
    (text: string, files: Attachment[], agent: AgentId, model: string) =>
      talk(
        key,
        pending(
          project,
          text,
          files.map((file) => file.name),
        ),
        agent,
        (onProgress) =>
          sendChat(
            project,
            chat,
            text,
            files.map((file) => file.path),
            agent,
            model,
            onProgress,
          ),
        read,
        // A project chat's agent may have changed the knowledge base and the idea graph.
      ).then(() => {
        if (!project) return;
        void reloadSources(project);
        void reload();
      }),
    [key, project, chat, read, reload],
  );

  return { ...state, send, open, start };
}

/**
 * A lesson on an idea in a project. Shows the idea's lesson in use unless the learner opened an
 * earlier one; a new lesson keeps the old ones. `send` without text starts the lesson, or answers
 * the learner's last message again after a failed answer.
 */
export function useLesson(project: string, lesson: string, buildsOn: Prerequisite[]) {
  const key = `lesson:${project}\n${lesson}`;
  const begin = useCallback(() => newLesson(project, lesson), [project, lesson]);
  const { chat, open, start } = useSwitch(key, "lesson", begin);
  const read = useCallback(() => lessonMessages(project, lesson, chat), [project, lesson, chat]);
  const state = useTalk(key, read);

  const send = useCallback(
    (text: string | null, agent: AgentId, model: string) => {
      if (talks.get(key)?.reply != null) return;
      void talk(
        key,
        text === null ? null : { ...pending(project, text, []), lesson },
        agent,
        (onProgress) => sendLesson(project, lesson, chat, buildsOn, text, agent, model, onProgress),
        read,
      );
    },
    [key, project, lesson, chat, buildsOn, read],
  );

  return { ...state, send, open, start };
}

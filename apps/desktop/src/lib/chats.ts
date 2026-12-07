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
import { reloadMaps } from "./maps";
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

function pending(project: string | null, text: string, files: Attachment[]): ChatMessage {
  return {
    id: `pending-${Date.now()}`,
    projectId: project,
    author: "you",
    text,
    agent: "",
    model: "",
    files: files.map((file) => file.name),
    attached: files,
    createdAt: new Date().toISOString(),
  };
}

/** Changes a loaded message wherever it's shown. */
export function updateMessage(id: string, fields: Partial<ChatMessage>) {
  for (const [key, state] of talks) {
    if (state.messages?.some((message) => message.id === id)) {
      change(key, {
        messages: state.messages.map((message) => (message.id === id ? { ...message, ...fields } : message)),
      });
    }
  }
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
  const open = useCallback((id: string) => pick(key, id), [key]);
  const start = useCallback(() => fresh(key, what, begin), [key, what, begin]);
  return { chat, open, start };
}

/** Shows an earlier one, or with `null` the one in use; writing in it makes it the one in use again. */
function pick(key: string, id: string | null) {
  if (talks.get(key)?.reply != null) return;
  change(key, { chat: id, messages: null, error: null });
}

/** Begins a fresh one with `begin`; the old one stays. */
async function fresh(key: string, what: string, begin: () => Promise<unknown>) {
  if (talks.get(key)?.reply != null) return;
  try {
    await begin();
    change(key, { chat: null, messages: [], error: null });
  } catch (error) {
    change(key, { error: `Couldn't start a new ${what}: ${String(error)}` });
  }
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
        pending(project, text, files),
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
        // A project chat's agent may have changed the knowledge base, the idea graph and the maps.
      ).then(() => {
        if (!project) return;
        void reloadSources(project);
        void reload();
        reloadMaps(project);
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
  const key = lessonKey(project, lesson);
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
        // The teacher may have built or changed the idea's inner map.
      ).then(() => reloadMaps(project));
    },
    [key, project, lesson, chat, buildsOn, read],
  );

  return { ...state, send, open, start };
}

const lessonKey = (project: string, lesson: string) => `lesson:${project}\n${lesson}`;

/** Shows an earlier lesson on an idea the next time it opens, or with `null` the one in use. */
export function pickLesson(project: string, lesson: string, chat: string | null) {
  pick(lessonKey(project, lesson), chat);
}

/** Starts a fresh lesson on an idea, which begins by itself when it opens; the old ones stay. */
export function startLesson(project: string, lesson: string): Promise<void> {
  return fresh(lessonKey(project, lesson), "lesson", () => newLesson(project, lesson));
}

// Typed wrappers around the Rust commands in `src-tauri/src/lib.rs`.
import { Channel, convertFileSrc, invoke } from "@tauri-apps/api/core";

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

export interface AgentModel {
  /** What the agent's `--model` takes, like `opus`. */
  id: string;
  name: string;
}

export function agentModels(agent: AgentId): Promise<AgentModel[]> {
  return invoke("agent_models", { agent });
}

/** How much of the week's limit an agent has used. */
export interface Week {
  /** From 0 to 100. */
  percent: number;
  /** When the week starts over, in seconds since 1970. */
  resetsAt: number | null;
}

/** How much of the week's limit `agent` has used, if it can say without an answer (Codex can). */
export function agentWeek(agent: AgentId): Promise<Week | null> {
  return invoke("agent_week", { agent });
}

export interface ChatMessage {
  id: string;
  /** `null` in the general chat. */
  projectId: string | null;
  /** The chat or lesson it belongs to. */
  chatId?: string | null;
  /** The idea a lesson's message belongs to; `null` in a chat. */
  lesson?: string | null;
  author: "you" | "agent";
  text: string;
  /** Which agent and model wrote an agent's message. */
  agent: string;
  model: string;
  /** The names of the files the learner attached. */
  files: string[];
  /** Only on a message still being sent: the files as the learner picked them. */
  attached?: Attachment[];
  /** How many tokens the agent's turn held, when it said. */
  tokens?: number | null;
  /** What the learner did with the rule an agent's message proposed. */
  ruleState?: "saved" | "dismissed" | null;
  /** Only while shown: why saving or dismissing its rule failed. */
  ruleProblem?: string;
  createdAt: string;
}

/** An agent's saved answer, and how much of the week's limit it says is used. */
export interface Sent {
  message: ChatMessage;
  week: Week | null;
  /** How much of the turn came from the agent's cache, if it said. */
  cache: Cache | null;
}

/** How much of a turn's input the agent read from its cache, which costs far less than new input. */
export interface Cache {
  input: number;
  cached: number;
  /** How long the agent keeps its cache after the turn, in seconds, if it said. */
  ttl: number | null;
}

/** What arrives while the agent answers: the next piece of its answer, or what it's doing now. */
export type Progress = { text: string } | { step: string };

function progressChannel(onProgress: (progress: Progress) => void): Channel<Progress> {
  const channel = new Channel<Progress>();
  channel.onmessage = onProgress;
  return channel;
}

/** One chat's messages, oldest first: `chat`, or the one in use. No project means the general chat. */
export async function chatMessages(project: string | null, chat: string | null): Promise<ChatMessage[]> {
  const messages = await invoke<ChatMessage[]>("chat_messages", { project, chat });
  // A server from before files were stored leaves them out.
  return messages.map((message) => ({ ...message, files: message.files ?? [] }));
}

/** One conversation in a project, in the general chat, or one lesson on an idea. */
export interface ChatSummary {
  id: string;
  projectId: string | null;
  /** The idea a lesson teaches; `null` for a chat. */
  lesson?: string | null;
  /** The learner's first words in it. */
  title: string;
  createdAt: string;
  /** When it was last written in. */
  updatedAt: string;
}

/** A project's chats, or the general chat's, last written in first. */
export function chatList(project: string | null): Promise<ChatSummary[]> {
  return invoke("chat_list", { project });
}

/** Starts a fresh chat, which is the one in use from now on. The old ones stay. */
export function newChat(project: string | null): Promise<ChatSummary> {
  return invoke("chat_new", { project });
}

/** One lesson's messages, oldest first: `chat`, or the idea's lesson in use. */
export function lessonMessages(project: string, lesson: string, chat: string | null): Promise<ChatMessage[]> {
  return invoke("lesson_messages", { project, lesson, chat });
}

/** An idea's lessons, last written in first. */
export function lessonList(project: string, lesson: string): Promise<ChatSummary[]> {
  return invoke("lesson_list", { project, lesson });
}

/** Starts a fresh lesson on an idea, which is the one in use from now on. The old ones stay. */
export function newLesson(project: string, lesson: string): Promise<ChatSummary> {
  return invoke("lesson_new", { project, lesson });
}

/** An idea a lesson's idea builds on, with how well the learner holds it. */
export interface Prerequisite {
  title: string;
  state: "new" | "fading" | "solid";
}

/**
 * Saves the learner's answer in `chat`, or the idea's lesson in use, and lets the agent teach on.
 * Without `text`, the agent starts the lesson, or answers the learner's last message again if it
 * got no answer. `buildsOn` are the ideas this one builds on; the agent also gets the learner's
 * answers in their lessons. `onProgress` gets each piece of the answer and each step as they
 * arrive; resolves to the saved answer.
 */
export function sendLesson(
  project: string,
  lesson: string,
  chat: string | null,
  buildsOn: Prerequisite[],
  text: string | null,
  agent: AgentId,
  model: string,
  onProgress: (progress: Progress) => void,
): Promise<Sent> {
  return invoke("lesson_send", {
    project,
    lesson,
    chat,
    buildsOn,
    text,
    agent,
    model,
    onProgress: progressChannel(onProgress),
  });
}

export interface Attachment {
  /** Where the file is on this computer. */
  path: string;
  name: string;
  /** Why it can't be attached. */
  problem: string | null;
  /** Whether it's a picture the window may show. */
  image: boolean;
}

/** Where the window loads an attachment's picture from; `null` when it isn't one. */
export function attachmentImage(file: Attachment): string | null {
  return file.image ? convertFileSrc(file.path) : null;
}

/**
 * Where the window loads the pictures among a chat's attached files from; `null` for a file that
 * isn't one or is gone.
 */
export async function chatImages(project: string | null, names: string[]): Promise<(string | null)[]> {
  const paths: (string | null)[] = await invoke("chat_images", { project, names });
  return paths.map((path) => (path === null ? null : convertFileSrc(path)));
}

/** Checks files dropped on a chat before they're sent. */
export function checkAttachments(paths: string[]): Promise<Attachment[]> {
  return invoke("check_attachments", { paths });
}

/** Keeps a pasted file until it's sent; resolves to where it waits. */
export async function pasteAttachment(file: File): Promise<string> {
  return invoke("paste_attachment", new Uint8Array(await file.arrayBuffer()), {
    headers: { "file-name": encodeURIComponent(file.name) },
  });
}

/**
 * Saves the message with its files (paths on this computer) in `chat`, or the chat in use, and
 * lets the agent answer it on this computer. `onProgress` gets each piece of the answer and each
 * step as they arrive; resolves to the saved answer.
 */
export function sendChat(
  project: string | null,
  chat: string | null,
  text: string,
  files: string[],
  agent: AgentId,
  model: string,
  onProgress: (progress: Progress) => void,
): Promise<Sent> {
  return invoke("chat_send", {
    project,
    chat,
    text,
    files,
    agent,
    model,
    onProgress: progressChannel(onProgress),
  });
}

export type SourceKind = "pdf" | "slides" | "document" | "image" | "video" | "web" | "notes";

/** One source in a project's knowledge base, without its text. */
export interface Source {
  id: string;
  projectId: string;
  title: string;
  kind: SourceKind;
  /** The file it came from, or its web address. */
  origin: string;
  /** How long its text is. */
  chars: number;
}

/** A project's knowledge base, in the order it's best learned in. */
export function sourceList(project: string): Promise<Source[]> {
  return api("GET", `/projects/${encodeURIComponent(project)}/sources`);
}

/** One source with its whole text. */
export interface SourceText {
  id: string;
  projectId: string;
  title: string;
  kind: SourceKind;
  origin: string;
  text: string;
}

export function sourceRead(project: string, id: string): Promise<SourceText> {
  return api("GET", `/projects/${encodeURIComponent(project)}/sources/${encodeURIComponent(id)}`);
}

export function deleteSource(project: string, id: string): Promise<void> {
  return api("DELETE", `/projects/${encodeURIComponent(project)}/sources/${encodeURIComponent(id)}`);
}

/** Adds files to a project's knowledge base; resolves to how many were added and why others weren't. */
export function addSourceFiles(project: string, paths: string[]): Promise<{ added: number; problems: string[] }> {
  return invoke("sources_add_files", { project, paths });
}

/** Adds a web page or a video to a project's knowledge base. */
export function addSourceLink(project: string, url: string): Promise<Source> {
  return invoke("sources_add_link", { project, url });
}

/** Adds pasted text to a project's knowledge base. */
export function addSourceText(project: string, text: string): Promise<Source> {
  return invoke("sources_add_text", { project, text });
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
  /** The connected server's version. */
  version: string | null;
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

/** What a dictation reports, in order, ending with `done`. */
export type Heard =
  | { kind: "text"; text: string }
  | { kind: "downloading" }
  | { kind: "downloaded" }
  | { kind: "problem"; message: string }
  | { kind: "done" };

/** Starts dictating; each piece of speech arrives through `onHeard` as text. */
export function dictationStart(onHeard: (heard: Heard) => void): Promise<void> {
  const channel = new Channel<Heard>();
  channel.onmessage = onHeard;
  return invoke("dictation_start", { onHeard: channel });
}

/** Stops dictating; the speech not written down yet still arrives. */
export function dictationStop(): Promise<void> {
  return invoke("dictation_stop");
}

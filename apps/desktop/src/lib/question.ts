// The question at the end of a lesson message. The agent writes it as
// `<question kind="choice">` with one answer per line (`+ ` marks the right one, `- ` the others),
// or `<question kind="open">`; see `src-tauri/prompts/lesson.md`.

export type Question =
  | { kind: "open"; prompt: string }
  /** `answers` are shuffled; which one is right stays with the agent. */
  | { kind: "choice"; prompt: string; answers: string[] };

const OPEN_TAG = "<question";
const ANSWER = /^\s*[-+]\s+(.*\S)\s*$/;

/** The teaching before the question, and the question once it's complete. */
export function splitLesson(text: string): { teaching: string; question: Question | null } {
  const start = text.lastIndexOf(OPEN_TAG);
  if (start < 0) return { teaching: withoutPartialTag(text), question: null };
  const teaching = text.slice(0, start).trimEnd();
  const match = /^<question\s+kind="(choice|open)"\s*>([\s\S]*?)<\/question>/.exec(text.slice(start));
  if (!match) return { teaching, question: null };
  const [, kind, body = ""] = match;
  const lines = body.split("\n");
  const answers = lines.flatMap((line) => ANSWER.exec(line)?.[1] ?? []);
  const prompt = lines
    .filter((line) => !ANSWER.test(line))
    .join("\n")
    .trim();
  if (kind === "choice" && answers.length >= 2) {
    return { teaching, question: { kind: "choice", prompt, answers: shuffled(answers, text.trim()) } };
  }
  return { teaching, question: { kind: "open", prompt: body.trim() } };
}

/** Hides the start of a question tag while it's still arriving. */
function withoutPartialTag(text: string): string {
  for (let length = Math.min(OPEN_TAG.length - 1, text.length); length > 0; length--) {
    if (text.endsWith(OPEN_TAG.slice(0, length))) return text.slice(0, -length);
  }
  return text;
}

/** The same order for the same seed, so a question keeps its order however often it's shown. */
function shuffled<T>(items: T[], seed: string): T[] {
  let state = [...seed].reduce((hash, char) => (Math.imul(hash, 31) + char.charCodeAt(0)) | 0, 7);
  const random = () => {
    state = (Math.imul(state, 1103515245) + 12345) | 0;
    return ((state >>> 16) & 0x7fff) / 0x8000;
  };
  const result = [...items];
  for (let index = result.length - 1; index > 0; index--) {
    const other = Math.floor(random() * (index + 1));
    [result[index], result[other]] = [result[other] as T, result[index] as T];
  }
  return result;
}

/** What the learner's answer says to the agent. */
export function answerText(pick: string | null, reasoning: string): string {
  const why = reasoning.trim();
  if (pick === null) return why;
  const chosen = pick === DONT_KNOW ? "I don't know." : `My answer: ${pick}`;
  return why ? `${chosen}\n\nMy reasoning: ${why}` : chosen;
}

export const DONT_KNOW = "I don't know";

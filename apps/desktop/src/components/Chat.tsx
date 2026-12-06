import { useState } from "react";
import { CHAT_MODEL, type ChatMessage } from "../data/sample";

interface ChatProps {
  initial: ChatMessage[];
  placeholder: string;
  /** Narrow side panel instead of a full page. */
  compact?: boolean;
}

/** A conversation with an agent: the messages, then a box to write in. */
export function Chat({ initial, placeholder, compact = false }: ChatProps) {
  const [messages, setMessages] = useState<ChatMessage[]>(initial);
  const [draft, setDraft] = useState("");

  const send = () => {
    const text = draft.trim();
    if (!text) return;
    setMessages((previous) => [...previous, { from: "you", text }]);
    setDraft("");
  };

  const width = compact ? "px-4" : "mx-auto w-full max-w-3xl px-8";

  return (
    <div className="flex h-full flex-col">
      <div className="flex-1 overflow-y-auto">
        <div
          className={`flex flex-col leading-relaxed ${width} ${compact ? "gap-4 py-5" : "gap-6 py-10 text-base"}`}
        >
          {messages.map((message, index) =>
            message.from === "you" ? (
              <p key={index} className="ml-auto max-w-[85%] animate-rise rounded-2xl bg-hover px-4 py-2.5">
                {message.text}
              </p>
            ) : (
              <p key={index} className="animate-rise">
                {message.text}
              </p>
            ),
          )}
        </div>
      </div>
      <div className={`${width} ${compact ? "pb-4" : "pb-8"}`}>
        <div className="rounded-2xl border border-line bg-raised transition-colors focus-within:border-line-strong">
          <textarea
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
                event.preventDefault();
                send();
              }
            }}
            placeholder={placeholder}
            className={`block w-full resize-none bg-transparent px-4 pt-3.5 outline-none placeholder:text-faint ${
              compact ? "min-h-16" : "min-h-20 text-base"
            }`}
          />
          <div className="flex justify-between gap-3 px-4 pb-3 text-xs text-faint">
            <span className="truncate">{CHAT_MODEL}</span>
            {!compact && (
              <span className="shrink-0">
                <kbd>Ctrl</kbd> <kbd>Enter</kbd> to send
              </span>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

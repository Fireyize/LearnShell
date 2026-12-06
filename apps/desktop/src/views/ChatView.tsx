import { useState } from "react";
import { CHAT, CHAT_MODEL, type ChatMessage } from "../data/sample";

/** The general chat: one agent that can reach every project and change the app. */
export function ChatView() {
  const [messages, setMessages] = useState<ChatMessage[]>(CHAT);
  const [draft, setDraft] = useState("");

  const send = () => {
    const text = draft.trim();
    if (!text) return;
    setMessages((previous) => [...previous, { from: "you", text }]);
    setDraft("");
  };

  return (
    <div className="flex h-full flex-col">
      <div className="flex-1 overflow-y-auto">
        <div className="mx-auto flex max-w-3xl flex-col gap-6 px-8 py-10 text-base leading-relaxed">
          {messages.map((message, index) =>
            message.from === "you" ? (
              <p key={index} className="ml-auto max-w-[80%] rounded-2xl bg-hover px-4 py-2.5">
                {message.text}
              </p>
            ) : (
              <p key={index}>{message.text}</p>
            ),
          )}
        </div>
      </div>
      <div className="mx-auto w-full max-w-3xl px-8 pb-8">
        <div className="rounded-2xl border border-line bg-raised focus-within:border-line-strong">
          <textarea
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
                event.preventDefault();
                send();
              }
            }}
            placeholder="Ask anything, or tell it what to set up"
            className="block min-h-20 w-full resize-none bg-transparent px-4 pt-3.5 text-base outline-none placeholder:text-faint"
          />
          <div className="flex justify-between px-4 pb-3 text-xs text-faint">
            <span>{CHAT_MODEL}</span>
            <span>
              <kbd>Ctrl</kbd> <kbd>Enter</kbd> to send
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}

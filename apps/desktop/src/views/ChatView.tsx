import { useState } from "react";
import { CHAT, type ChatMessage } from "../data/sample";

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
        <div className="mx-auto flex max-w-[640px] flex-col gap-5 px-8 py-8">
          {messages.map((message, index) =>
            message.from === "you" ? (
              <p key={index} className="ml-auto max-w-[85%] rounded-lg bg-hover px-3.5 py-2.5">
                {message.text}
              </p>
            ) : (
              <p key={index} className="leading-relaxed text-muted">
                {message.text}
              </p>
            ),
          )}
        </div>
      </div>
      <div className="mx-auto w-full max-w-[640px] px-8 pb-6">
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
          className="min-h-20 w-full resize-none rounded-lg border border-line bg-raised px-3.5 py-3 outline-none placeholder:text-faint focus:border-line-strong"
        />
      </div>
    </div>
  );
}

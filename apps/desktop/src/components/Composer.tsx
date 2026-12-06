import { useState } from "react";

/** Where the learner names a topic. Starting a session arrives with the teaching engine. */
export function Composer() {
  const [topic, setTopic] = useState("");

  return (
    <div className="rounded-2xl border border-border bg-surface p-3 shadow-sm transition focus-within:border-accent">
      <textarea
        value={topic}
        onChange={(event) => setTopic(event.target.value)}
        placeholder="For example: how Rust lifetimes work"
        rows={3}
        className="w-full resize-none bg-transparent px-2 py-1.5 text-[15px] leading-relaxed outline-none placeholder:text-muted/70"
      />
      <div className="flex items-center justify-between gap-4 px-2 pt-1">
        <span className="text-xs text-muted">Teaching sessions are coming in the next step.</span>
        <button
          type="button"
          disabled
          className="rounded-lg bg-accent px-4 py-2 text-sm font-medium text-accent-fg disabled:cursor-not-allowed disabled:opacity-40"
        >
          Start learning
        </button>
      </div>
    </div>
  );
}

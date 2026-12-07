import { useEffect, useRef, useState } from "react";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { Icon } from "../icons/Icon";
import { sourceRead, type SourceText } from "../lib/commands";
import { removeSource } from "../lib/sources";
import { SOURCE_ICON, SOURCE_KIND } from "../lib/sourceKinds";

/** Above this length the text shows plain, because rendering Markdown that long stalls the screen. */
const MARKDOWN_MAX = 200_000;

interface SourceViewProps {
  project: string;
  id: string;
  /** Words to mark and scroll to. */
  find?: string;
  /** The idea it was opened from, which going back returns to; otherwise it returns to the graph. */
  back?: string;
  /** Back to the idea or the graph. */
  onClose: () => void;
  /** After the source was deleted. */
  onDeleted: () => void;
}

/** One source of the knowledge base, read in full where the idea graph usually is. */
export function SourceView({ project, id, find, back: backTo, onClose, onDeleted }: SourceViewProps) {
  const [source, setSource] = useState<SourceText | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);
  const body = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let current = true;
    sourceRead(project, id).then(
      (read) => current && setSource(read),
      (error) => current && setProblem(String(error).includes("not found") ? "This source is gone." : String(error)),
    );
    return () => {
      current = false;
    };
  }, [project, id]);

  useFindMarks(body, source?.text, find);

  // While Delete asks to confirm, Escape doesn't leave the source.
  useEffect(() => {
    if (!confirming) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") event.stopPropagation();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [confirming]);

  const remove = async () => {
    const failed = await removeSource(project, id);
    if (failed) {
      setProblem(failed);
      setConfirming(false);
    } else {
      onDeleted();
    }
  };

  const back = (
    <button
      onClick={onClose}
      className="mb-3 -ml-2 rounded-md px-2 py-1 text-sm text-muted transition-colors hover:bg-raised hover:text-text"
    >
      ← Back to {backTo ?? "the graph"}
    </button>
  );

  if (!source) {
    return (
      <div className="px-8 py-4">
        {back}
        <p className={`text-faint ${problem ? "" : "animate-pulse"}`}>{problem ?? "Opening…"}</p>
      </div>
    );
  }

  return (
    <div className="flex h-full flex-col">
      <div className="px-8 pt-4">{back}</div>
      <header className="flex items-start gap-3 border-b border-line px-8 pb-4">
        <Icon name={SOURCE_ICON[source.kind]} className="mt-0.5 size-5 shrink-0" color="var(--muted)" />
        <div className="min-w-0 flex-1">
          <h2 className="truncate text-base font-medium">{source.title}</h2>
          <p className="truncate text-sm text-faint">
            {[SOURCE_KIND[source.kind], source.origin, `${source.text.length.toLocaleString()} characters`]
              .filter(Boolean)
              .join(" · ")}
          </p>
        </div>
        {confirming ? (
          <div className="flex shrink-0 animate-fade items-center gap-2 text-sm">
            <span className="text-muted">Delete this source?</span>
            <button onClick={() => void remove()} className="rounded-md bg-text px-2.5 py-1 text-black">
              Delete
            </button>
            <button onClick={() => setConfirming(false)} className="rounded-md px-2.5 py-1 text-muted hover:text-text">
              Keep
            </button>
          </div>
        ) : (
          <button
            onClick={() => setConfirming(true)}
            className="shrink-0 rounded-md px-2.5 py-1 text-sm text-faint transition-colors hover:text-text"
          >
            Delete
          </button>
        )}
      </header>
      {problem && <p className="px-8 pt-3 text-sm text-faint">{problem}</p>}
      <div ref={body} className="min-h-0 flex-1 overflow-y-auto px-8 py-5">
        {!source.text.trim() ? (
          <p className="text-faint">No text in this source yet.</p>
        ) : source.text.length > MARKDOWN_MAX ? (
          <p className="max-w-3xl whitespace-pre-wrap">{source.text}</p>
        ) : (
          <div className="markdown max-w-3xl">
            <Markdown remarkPlugins={[remarkGfm]}>{source.text}</Markdown>
          </div>
        )}
      </div>
    </div>
  );
}

/**
 * Marks every place `find` starts a word in the shown text, and scrolls to the first. Uses the
 * browser's highlight API, so the text itself isn't touched.
 */
function useFindMarks(body: React.RefObject<HTMLDivElement | null>, text: string | undefined, find?: string) {
  useEffect(() => {
    const root = body.current;
    const needle = find?.trim().toLowerCase();
    if (!root || !text || !needle || !("highlights" in CSS)) return;
    const ranges: Range[] = [];
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const haystack = (node.textContent ?? "").toLowerCase();
      for (let at = haystack.indexOf(needle); at !== -1; at = haystack.indexOf(needle, at + needle.length)) {
        if (/[\p{L}\p{N}]/u.test(haystack.charAt(at - 1))) continue;
        const range = new Range();
        range.setStart(node, at);
        range.setEnd(node, at + needle.length);
        ranges.push(range);
      }
    }
    const [first] = ranges;
    if (!first) return;
    CSS.highlights.set("find", new Highlight(...ranges));
    const at = first.getBoundingClientRect();
    const box = root.getBoundingClientRect();
    root.scrollTop += at.top - box.top - box.height / 3;
    return () => {
      CSS.highlights.delete("find");
    };
  }, [body, text, find]);
}

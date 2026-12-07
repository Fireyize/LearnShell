import { createContext, useContext, useMemo } from "react";
import Markdown, { type Components } from "react-markdown";
import rehypeKatex from "rehype-katex";
import remarkGfm from "remark-gfm";
import remarkMath from "remark-math";
import { PALETTE, type Palette, visualLanguage, withoutOpenVisual } from "../lib/visuals";
import { Diagram } from "./Diagram";
import { HtmlVisual } from "./HtmlVisual";
import { VisualPlaceholder } from "./VisualPlaceholder";

/** The project's colour, for the visuals in the messages inside; the text colour without a project. */
export const VisualAccent = createContext<string | undefined>(undefined);

interface AgentMarkdownProps {
  text: string;
  /** LaTeX between `$…$` or `$$…$$`, as lessons write it. */
  math?: boolean;
  /** The message is still arriving: a visual shows only once its block is complete. */
  streaming?: boolean;
  className?: string;
}

/** An agent's message in Markdown, with its tables, diagrams and HTML visuals. */
export function AgentMarkdown({ text, math = false, streaming = false, className = "" }: AgentMarkdownProps) {
  const accent = useContext(VisualAccent);
  const components = useMemo(() => visuals(palette(accent)), [accent]);
  const shown = streaming ? withoutOpenVisual(text) : { text, pending: false };
  return (
    <div className={`markdown ${className}`}>
      <Markdown
        remarkPlugins={math ? [remarkGfm, remarkMath] : [remarkGfm]}
        rehypePlugins={math ? [rehypeKatex] : []}
        components={components}
      >
        {shown.text}
      </Markdown>
      {shown.pending && (
        <div className="visual">
          <VisualPlaceholder />
        </div>
      )}
    </div>
  );
}

/** The app's colours from `styles.css`, plus the accent. */
function palette(accent: string | undefined): Palette {
  const style = getComputedStyle(document.documentElement);
  const colors = Object.fromEntries(PALETTE.map((name) => [name, style.getPropertyValue(`--${name}`).trim()]));
  return { ...colors, accent: accent ?? colors.text } as Palette;
}

/** Code blocks in `mermaid` or `html` become visuals; every other block stays code. */
function visuals(palette: Palette): Components {
  return {
    pre({ node, children, ...props }) {
      const code = node?.children[0];
      const language =
        code?.type === "element" && code.tagName === "code" ? visualLanguage(code.properties.className) : null;
      if (!code || code.type !== "element" || !language) return <pre {...props}>{children}</pre>;
      const source = code.children
        .map((child) => (child.type === "text" ? child.value : ""))
        .join("")
        .trimEnd();
      return (
        <div className="visual">
          {language === "mermaid" ? (
            <Diagram source={source} palette={palette} />
          ) : (
            <HtmlVisual key={`${palette.accent}\n${source}`} html={source} palette={palette} />
          )}
        </div>
      );
    },
  };
}

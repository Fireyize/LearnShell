import type { Mermaid } from "mermaid";
import { useEffect, useState } from "react";
import { diagramTheme, type Palette } from "../lib/visuals";
import { VisualPlaceholder } from "./VisualPlaceholder";

let engine: Promise<Mermaid> | undefined;
/** Mermaid, loaded as its own chunk the first time a diagram shows. */
const mermaid = () => (engine ??= import("mermaid").then((module) => module.default));

const drawing = new Map<string, Promise<string>>();
const drawn = new Map<string, string>();
let count = 0;

/** A diagram's SVG, drawn once per source and colour, so a message that shows again doesn't redraw. */
function draw(source: string, palette: Palette): Promise<string> {
  const key = `${palette.accent}\n${source}`;
  let svg = drawing.get(key);
  if (!svg) {
    svg = mermaid().then(async (engine) => {
      engine.initialize({
        startOnLoad: false,
        securityLevel: "strict",
        suppressErrorRendering: true,
        ...diagramTheme(palette),
      });
      const { svg } = await engine.render(`diagram-${++count}`, source);
      drawn.set(key, svg);
      return svg;
    });
    drawing.set(key, svg);
  }
  return svg;
}

/** A Mermaid diagram from an agent's message, in the app's look; its source when it doesn't parse. */
export function Diagram({ source, palette }: { source: string; palette: Palette }) {
  const [svg, setSvg] = useState<string | null | undefined>(() => drawn.get(`${palette.accent}\n${source}`));

  useEffect(() => {
    let current = true;
    draw(source, palette).then(
      (result) => current && setSvg(result),
      () => current && setSvg(null),
    );
    return () => {
      current = false;
    };
  }, [source, palette]);

  if (svg === undefined) return <VisualPlaceholder />;
  if (svg === null) {
    return (
      <pre>
        <code>{source}</code>
      </pre>
    );
  }
  return <div className="flex justify-center" dangerouslySetInnerHTML={{ __html: svg }} />;
}

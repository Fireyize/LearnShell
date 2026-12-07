import { convertFileSrc } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import {
  FRAME_MAX_HEIGHT,
  FRAME_SANDBOX,
  FRAME_START_HEIGHT,
  frameDocument,
  type HeightMessage,
  type Palette,
} from "../lib/visuals";

/** The blank page of the `visual` protocol (`src-tauri/src/visual.rs`). */
const PAGE = convertFileSrc("", "visual");

let font: Promise<string> | undefined;
/** The app's font as a `data:` address, its own small chunk, loaded with the first visual. */
const appFont = () =>
  (font ??= import("@fontsource-variable/geist/files/geist-latin-wght-normal.woff2?inline").then(
    (module: { default: string }) => module.default,
  ));

/**
 * An agent's HTML, CSS, SVG and script, running in a sandboxed frame as wide as the message and
 * as tall as its content. The frame has no origin, so it can't reach the app or its data, and its
 * page's policy blocks every network request.
 */
export function HtmlVisual({ html, palette }: { html: string; palette: Palette }) {
  const frame = useRef<HTMLIFrameElement>(null);
  const sent = useRef(false);
  // Not 0: the browser may stop drawing a frame with no area, and then it never reports its height.
  const [height, setHeight] = useState(FRAME_START_HEIGHT);

  useEffect(() => {
    const onMessage = (event: MessageEvent<Partial<HeightMessage> | null>) => {
      if (event.source !== frame.current?.contentWindow) return;
      const reported = event.data?.visualHeight;
      if (typeof reported === "number") setHeight(Math.min(reported, FRAME_MAX_HEIGHT));
    };
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  }, []);

  // The page loads once, then again after it wrote the document in; only the first gets it.
  const onLoad = () => {
    if (sent.current) return;
    sent.current = true;
    void appFont().then((data) => frame.current?.contentWindow?.postMessage(frameDocument(html, palette, data), "*"));
  };

  return (
    <iframe
      ref={frame}
      src={PAGE}
      sandbox={FRAME_SANDBOX}
      title="Visual"
      onLoad={onLoad}
      style={{ height }}
      className="block w-full border-0"
    />
  );
}

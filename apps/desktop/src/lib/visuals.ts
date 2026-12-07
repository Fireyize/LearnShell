// Visuals in an agent's message: a ```mermaid block is drawn as a diagram, an ```html block runs in
// a sandboxed frame (`components/AgentMarkdown.tsx`). The agents learn about them in
// `src-tauri/prompts/app.md`.

const LANGUAGES = ["mermaid", "html"];

/** The app's colours a visual can use, as CSS variables of the same names. */
export const PALETTE = ["bg", "raised", "hover", "line", "line-strong", "text", "muted", "faint"] as const;
export type Palette = Record<(typeof PALETTE)[number] | "accent", string>;

/** The fence that opens a visual block, `null` for any other code block. */
export function visualLanguage(className: unknown): string | null {
  const language = /language-([^\s,]+)/.exec(String(className ?? ""))?.[1];
  return language && LANGUAGES.includes(language) ? language : null;
}

/**
 * While a message is still arriving: the text without a visual block whose closing fence hasn't
 * arrived yet (or the start of a fence that may turn into one), and whether such a block is on
 * its way, so a placeholder can show instead of its code.
 */
export function withoutOpenVisual(text: string): { text: string; pending: boolean } {
  const lines = text.split("\n");
  let open: { fence: string; start: number; cut: boolean; visual: boolean } | null = null;
  let offset = 0;
  for (const [index, line] of lines.entries()) {
    const [, marks = "", rest = ""] = /^\s*(`{3,}|~{3,})(.*)$/.exec(line) ?? [];
    if (open) {
      if (marks[0] === open.fence[0] && marks.length >= open.fence.length && !rest.trim()) open = null;
    } else if (marks) {
      const language = rest.trim().split(/\s/)[0]?.toLowerCase() ?? "";
      const visual = LANGUAGES.includes(language);
      const arriving = index === lines.length - 1 && LANGUAGES.some((name) => name.startsWith(language));
      open = { fence: marks, start: offset, cut: visual || arriving, visual };
    }
    offset += line.length + 1;
  }
  if (!open?.cut) return { text, pending: false };
  return { text: text.slice(0, open.start).trimEnd(), pending: open.visual };
}

/** Matches the `visual` protocol's own policy in `src-tauri/src/visual.rs`. */
export const FRAME_CSP =
  "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; font-src data:";
/** Scripts run, but the frame has no origin: it can't reach the app, its data or the disk. */
export const FRAME_SANDBOX = "allow-scripts";
/** A taller visual scrolls inside its frame. */
export const FRAME_MAX_HEIGHT = 720;
/** Until the visual reports its own height. */
export const FRAME_START_HEIGHT = 96;

/** What the frame's document says when its height changes. */
export interface HeightMessage {
  visualHeight: number;
}

/**
 * The whole document for an HTML visual: its policy first, then the base style and the height
 * report, then the agent's HTML. `font` is the app's font as a `data:` address.
 */
export function frameDocument(html: string, palette: Palette, font: string): string {
  const variables = Object.entries(palette)
    .map(([name, value]) => `--${name}:${cssValue(value)}`)
    .join(";");
  return `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="${FRAME_CSP}">
<style>:root{${variables}}${fontFace(font)}${BASE_STYLE}</style>
<script>${HEIGHT_REPORT}</script>
</head><body>${html}</body></html>`;
}

const cssValue = (value: string) => (/^[#\w(),.%\s-]*$/.test(value) ? value : "transparent");

const fontFace = (font: string) =>
  font.startsWith("data:font/") && !/["\\]/.test(font)
    ? `@font-face{font-family:Geist;font-weight:100 900;src:url("${font}") format("woff2")}`
    : "";

// A few lines of agent HTML should already look like the app: black, its text colours and font,
// quiet controls with the project's colour as the accent.
const BASE_STYLE = `
*,*::before,*::after{box-sizing:border-box}
html{color-scheme:dark;background:var(--bg);color:var(--text);font:15px/1.6 Geist,ui-sans-serif,system-ui,sans-serif;-webkit-font-smoothing:antialiased;accent-color:var(--accent)}
body{margin:0;padding:2px}
h1,h2,h3,h4{margin:0 0 .5em;font-size:1em;font-weight:600}
p{margin:0 0 .75em}
code,pre{font-family:ui-monospace,monospace;font-size:.9em}
svg{display:block;max-width:100%;height:auto;overflow:visible;fill:var(--text);font-family:inherit;font-size:13px}
button,input,select,textarea{font:inherit;color:inherit}
button{background:var(--hover);border:1px solid var(--line-strong);border-radius:8px;padding:4px 12px;cursor:pointer}
button:hover{background:var(--line)}
input:not([type=range]):not([type=checkbox]):not([type=radio]),select,textarea{background:var(--raised);border:1px solid var(--line-strong);border-radius:8px;padding:4px 8px}
input[type=range]{width:100%;margin:0}
:focus-visible{outline:1px solid var(--muted);outline-offset:2px}
table{border-collapse:collapse}
th,td{border:1px solid var(--line);padding:6px 10px;text-align:left}
th{font-weight:600}
.row{display:flex;flex-wrap:wrap;align-items:center;gap:12px}
.muted{color:var(--muted)}
`;

const HEIGHT_REPORT = `new ResizeObserver(() => parent.postMessage({ visualHeight: Math.ceil(document.documentElement.getBoundingClientRect().height) }, "*")).observe(document.documentElement);`;

/** The diagram look: the app's black, quiet lines, the project's colour where a diagram has one. */
export function diagramTheme(palette: Palette) {
  const { bg, raised, hover, line, text, muted, faint, accent } = palette;
  const strong = palette["line-strong"];
  return {
    theme: "base" as const,
    darkMode: true,
    fontFamily: "Geist Variable, ui-sans-serif, system-ui, sans-serif",
    themeVariables: {
      darkMode: true,
      background: bg,
      fontFamily: "Geist Variable, ui-sans-serif, system-ui, sans-serif",
      fontSize: "14px",
      primaryColor: raised,
      primaryTextColor: text,
      primaryBorderColor: strong,
      secondaryColor: hover,
      tertiaryColor: raised,
      lineColor: muted,
      textColor: text,
      mainBkg: raised,
      nodeBorder: strong,
      clusterBkg: bg,
      clusterBorder: line,
      titleColor: text,
      edgeLabelBackground: bg,
      noteBkgColor: hover,
      noteTextColor: text,
      noteBorderColor: strong,
      actorBkg: raised,
      actorBorder: strong,
      actorTextColor: text,
      actorLineColor: faint,
      signalColor: muted,
      signalTextColor: text,
      labelBoxBkgColor: raised,
      labelBoxBorderColor: strong,
      labelTextColor: text,
      loopTextColor: muted,
      activationBkgColor: hover,
      activationBorderColor: strong,
      sectionBkgColor: raised,
      altSectionBkgColor: bg,
      gridColor: line,
      taskBkgColor: mixWithBlack(accent, 45),
      taskBorderColor: accent,
      taskTextColor: text,
      taskTextOutsideColor: text,
      activeTaskBkgColor: accent,
      activeTaskBorderColor: accent,
      doneTaskBkgColor: hover,
      doneTaskBorderColor: strong,
      todayLineColor: accent,
      ...Object.fromEntries(
        [accent, muted, mixWithBlack(accent, 55), faint, mixWithBlack(accent, 30), strong].map((color, index) => [
          `pie${index + 1}`,
          color,
        ]),
      ),
      ...Object.fromEntries(
        Array.from({ length: 12 }, (_, index) => [
          [`cScale${index}`, index % 2 ? hover : raised],
          [`cScaleLabel${index}`, text],
        ]).flat(),
      ),
      pieStrokeColor: bg,
      pieOuterStrokeColor: line,
      pieTitleTextColor: text,
      pieSectionTextColor: text,
      pieLegendTextColor: text,
      git0: accent,
      quadrant1Fill: raised,
      quadrant2Fill: raised,
      quadrant3Fill: raised,
      quadrant4Fill: raised,
      quadrantPointFill: accent,
    },
  };
}

/** A `#rrggbb` colour mixed with black, as `#rrggbb`; anything else comes back unchanged. */
export function mixWithBlack(color: string, percent: number): string {
  if (!/^#[0-9a-f]{6}$/i.test(color)) return color;
  const channel = (start: number) =>
    Math.round((parseInt(color.slice(start, start + 2), 16) * percent) / 100)
      .toString(16)
      .padStart(2, "0");
  return `#${channel(1)}${channel(3)}${channel(5)}`;
}

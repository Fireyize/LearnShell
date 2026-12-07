import assert from "node:assert/strict";
import { test } from "node:test";
import {
  FRAME_CSP,
  FRAME_SANDBOX,
  frameDocument,
  mixWithBlack,
  type Palette,
  visualLanguage,
  withoutOpenVisual,
} from "./visuals.ts";

const palette: Palette = {
  bg: "#000",
  raised: "#0a0a0a",
  hover: "#141414",
  line: "#1f1f1f",
  "line-strong": "#2e2e2e",
  text: "#ededed",
  muted: "#8f8f8f",
  faint: "#5c5c5c",
  accent: "#60a5fa",
};

test("the frame runs scripts without an origin and its policy blocks the network", () => {
  assert.equal(FRAME_SANDBOX, "allow-scripts");
  const document = frameDocument("<p>Hi</p>", palette, "data:font/woff2;base64,AAAA");
  const head = document.indexOf("<head>") + "<head>".length;
  const policy = document.indexOf('<meta http-equiv="Content-Security-Policy"');
  assert.ok(policy > 0 && !/<(style|script|link|base)\b/.test(document.slice(head, policy)), "the policy comes first");
  assert.ok(document.includes(`content="${FRAME_CSP}"`));
  assert.match(FRAME_CSP, /^default-src 'none';/);
  assert.doesNotMatch(FRAME_CSP, /https?:|'self'|\*|connect-src|frame-src/);
  assert.ok(document.endsWith("<body><p>Hi</p></body></html>"));
  assert.ok(document.includes("--accent:#60a5fa") && document.includes("--line-strong:#2e2e2e"));
  assert.ok(document.includes("visualHeight"));
});

test("a colour or font that could break out of the style is left out", () => {
  const document = frameDocument("", { ...palette, accent: "red}</style><script>" }, 'data:font/woff2,"x');
  assert.equal(document.split("</style>").length, 2);
  assert.equal(document.split("<script>").length, 2);
  assert.ok(!document.includes("@font-face"));
});

test("a visual block still arriving is hidden behind a placeholder", () => {
  assert.deepEqual(withoutOpenVisual("Look:\n\n```mermaid\ngraph TD\n  A --> B"), { text: "Look:", pending: true });
  assert.deepEqual(withoutOpenVisual("Try it:\n```html\n<input type=range>"), { text: "Try it:", pending: true });
  assert.deepEqual(withoutOpenVisual("Look:\n\n```mer"), { text: "Look:", pending: false });
  assert.deepEqual(withoutOpenVisual("Look:\n\n```"), { text: "Look:", pending: false });
});

test("complete visuals and other code stay as they are", () => {
  const done = "Look:\n\n```mermaid\ngraph TD\n  A --> B\n```\n\nSo A leads to B.";
  assert.deepEqual(withoutOpenVisual(done), { text: done, pending: false });
  const code = "Run:\n\n```python\nprint(1)";
  assert.deepEqual(withoutOpenVisual(code), { text: code, pending: false });
  const closing = "```html\n<p>Hi</p>\n```";
  assert.deepEqual(withoutOpenVisual(closing), { text: closing, pending: false });
  const nested = "````md\n```html\n<p>shown as code</p>\n```\n````\nAfter.";
  assert.deepEqual(withoutOpenVisual(nested), { text: nested, pending: false });
});

test("only mermaid and html blocks are visuals", () => {
  assert.equal(visualLanguage(["language-mermaid"]), "mermaid");
  assert.equal(visualLanguage("language-html"), "html");
  assert.equal(visualLanguage(["language-python"]), null);
  assert.equal(visualLanguage(undefined), null);
});

test("a colour mixed with black keeps its hue", () => {
  assert.equal(mixWithBlack("#ffffff", 50), "#808080");
  assert.equal(mixWithBlack("#60a5fa", 100), "#60a5fa");
  assert.equal(mixWithBlack("red", 50), "red");
});

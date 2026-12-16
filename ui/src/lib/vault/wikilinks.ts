// A vault note as HTML: Markdown plus Obsidian's [[wikilinks]], resolved by the backend.
import DOMPurify from "dompurify";
import { Marked, type TokenizerAndRendererExtension } from "marked";

interface WikiToken {
  type: "wikilink";
  raw: string;
  inner: string;
}

const escape = (s: string) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

function wikilink(links: Record<string, string | null>): TokenizerAndRendererExtension {
  return {
    name: "wikilink",
    level: "inline",
    start: (src) => src.match(/!?\[\[/)?.index,
    tokenizer(src) {
      const m = /^!?\[\[([^\]\n]+?)\]\]/.exec(src);
      return m ? { type: "wikilink", raw: m[0], inner: m[1] } : undefined;
    },
    renderer(token) {
      const inner = (token as unknown as WikiToken).inner;
      const bar = inner.indexOf("|");
      const shown = bar < 0 ? inner : inner.slice(0, bar).replace(/\\$/, "");
      // The same key the backend uses: the text before `|` (or `\|`), `#` and `^`, trimmed.
      const target = shown.split(/[#^]/)[0].trim();
      const label = escape((bar < 0 ? shown : inner.slice(bar + 1)).trim());
      const to = links[target];
      return to ? `<a href="#" data-note="${escape(to)}">${label}</a>` : `<span class="unresolved">${label}</span>`;
    },
  };
}

/** The HTML before sanitizing; exported for the tests, which run without a DOM. */
export function noteHtml(body: string, links: Record<string, string | null>): string {
  const md = new Marked({ gfm: true, breaks: false, extensions: [wikilink(links)] });
  return md.parse(body, { async: false }) as string;
}

export function renderNote(body: string, links: Record<string, string | null>): string {
  return DOMPurify.sanitize(noteHtml(body, links));
}

// A vault note as HTML: Markdown plus Obsidian's [[wikilinks]], resolved by the backend.
import DOMPurify from "dompurify";
import { Marked, type TokenizerAndRendererExtension } from "marked";
import { t } from "../i18n";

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
      // `[[#Heading]]` points inside this same note: nothing to open, and nothing missing.
      if (!target) return label;
      const to = Object.hasOwn(links, target) ? links[target] : null;
      return to ? `<a href="#" data-note="${escape(to)}">${label}</a>` : `<span class="unresolved">${label}</span>`;
    },
  };
}

/** The HTML before sanitizing; exported for the tests, which run without a DOM. */
export function noteHtml(body: string, links: Record<string, string | null>): string {
  const md = new Marked({
    gfm: true,
    breaks: false,
    extensions: [wikilink(links)],
    // The window cannot load the vault's images (CSP), so their description stands in for them.
    renderer: { image: ({ href, text }) => escape(t("vault.image", { name: text || href })) },
  });
  return md.parse(body, { async: false }) as string;
}

export function renderNote(body: string, links: Record<string, string | null>): string {
  // `<img>` written as raw HTML would show as a broken picture too.
  return DOMPurify.sanitize(noteHtml(body, links), { FORBID_TAGS: ["img"] });
}

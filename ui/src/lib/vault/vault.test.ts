import { describe, expect, it } from "vitest";
import { fold, matches } from "./search";
import { noteHtml as renderNote } from "./wikilinks";

describe("renderNote", () => {
  const links = { Alpha: "projetos/Alpha.md", Beta: "Beta.md", Gone: null };

  it("turns a resolved wikilink into a note link with its alias", () => {
    const html = renderNote("See [[Alpha|the alpha]].", links);
    expect(html).toContain('<a href="#" data-note="projetos/Alpha.md">the alpha</a>');
  });

  it("keeps the heading out of the target and shows the raw text without an alias", () => {
    expect(renderNote("[[Beta#Part]]", links)).toContain('data-note="Beta.md">Beta#Part</a>');
  });

  it("marks an unresolved link and does not make it clickable", () => {
    const html = renderNote("[[Gone]] and ![[Missing]]", links);
    expect(html).toContain('<span class="unresolved">Gone</span>');
    expect(html).toContain('<span class="unresolved">Missing</span>');
    expect(html).not.toContain("<a");
  });

  // Obsidian escapes the alias bar inside tables; the backend keys the link without the backslash.
  it("resolves an alias written with an escaped bar, in a table or not", () => {
    expect(renderNote("[[Alpha\\|the alpha]]", links)).toContain('data-note="projetos/Alpha.md">the alpha</a>');
    const table = renderNote("| a |\n| - |\n| [[Alpha\\|the alpha]] |\n", links);
    expect(table).toContain('data-note="projetos/Alpha.md">the alpha</a>');
  });

  it("treats a target named like an Object member as any other missing note", () => {
    expect(renderNote("[[constructor]]", {})).toContain('<span class="unresolved">constructor</span>');
  });

  it("shows a link to a heading of the same note as text, not as a missing note", () => {
    expect(renderNote("veja [[#Decisões]] e [[#Prazos|os prazos]]", links)).toContain("<p>veja #Decisões e os prazos</p>");
  });

  // The window cannot load a vault's images, so the description stands in for the picture.
  it("names an image instead of showing a broken one", () => {
    const html = renderNote("![a <b>](anexos/x.png) ![](anexos/y.png)", links);
    expect(html).not.toContain("<img");
    expect(html).toContain("[imagem: a &#60;b&#62;]");
    expect(html).toContain("[imagem: anexos/y.png]");
  });

  it("leaves code alone", () => {
    const html = renderNote("`[[Alpha]]`\n\n```\n[[Beta]]\n```\n", links);
    expect(html).not.toContain("data-note");
    expect(html).toContain("[[Alpha]]");
  });

  // DOMPurify needs a DOM, so sanitizing is checked in ui/e2e/vault.mjs; here, the link text is escaped.
  it("escapes the text it writes into a link", () => {
    const html = renderNote('[[Alpha|<img src=x onerror="alert(1)">]]', links);
    expect(html).not.toContain("<img");
    expect(html).toContain("&#60;img");
  });
});

describe("search", () => {
  it("folds accents and case", () => {
    expect(fold("Ação Conteúdo")).toBe("acao conteudo");
  });

  it("finds titles by any part, those that start with the text first", () => {
    const notes = [{ title: "Ideias de mecânicas" }, { title: "Calendário editorial" }, { title: "Mecânica base" }];
    expect(matches(notes, "MECANICA")).toEqual([2, 0]);
    expect(matches(notes, "  ")).toEqual([]);
  });
});

import type { Board, VaultIndex } from "../api";
import { folderColor, folderList, graphData } from "./graph";

describe("graphData", () => {
  const index: VaultIndex = {
    notes: [
      { path: "Home.md", title: "Home", folder: "", boards: [] },
      { path: "projetos/A.md", title: "A", folder: "projetos", boards: ["crisol", "ghost"] },
      { path: "projetos/B.md", title: "B", folder: "projetos", boards: ["crisol"] },
      { path: "decisoes/D.md", title: "D", folder: "decisoes", boards: [] },
    ],
    links: [[0, 1], [1, 3]],
    truncated: false,
  };
  const boards = [{ id: "crisol", name: "Crisol", color: "#123456" }, { id: "idle", name: "Idle", color: null }] as Board[];

  it("adds a node for each existing board a note names, linked to those notes", () => {
    const g = graphData(index, boards);
    expect(g.nodes.map((n) => n.id)).toEqual(["n:Home.md", "n:projetos/A.md", "n:projetos/B.md", "n:decisoes/D.md", "b:crisol"]);
    const crisol = g.nodes.find((n) => n.id === "b:crisol")!;
    expect(crisol).toMatchObject({ kind: "board", label: "Crisol", board: "crisol", color: "#123456", degree: 2 });
    expect(g.links).toContainEqual({ source: "n:projetos/A.md", target: "b:crisol" });
    expect(g.links).toHaveLength(4);
    expect(g.nodes.find((n) => n.id === "n:projetos/A.md")!.degree).toBe(3);
  });

  it("colors notes by folder, in alphabetical order, the root neutral", () => {
    const folders = folderList(index);
    expect(folders).toEqual(["decisoes", "projetos"]);
    expect(folderColor("decisoes", folders)).toBe("--graph-1");
    expect(folderColor("projetos", folders)).toBe("--graph-2");
    expect(folderColor("", folders)).toBe("--graph-root");
    expect(folderColor("z", [..."abcdefghiz"])).toBe("--graph-2");
  });
});

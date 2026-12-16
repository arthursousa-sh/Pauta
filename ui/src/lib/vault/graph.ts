// What the vault graph draws: the notes, the Pauta boards they name in `pauta_quadro`, and the lines.
import type { Board, VaultIndex } from "../api";

export interface GraphNode {
  /** `n:<path>` for a note, `b:<board id>` for a board. */
  id: string;
  label: string;
  kind: "note" | "board";
  path: string | null;
  board: string | null;
  /** A CSS custom property (`--graph-1`) or a color. */
  color: string;
  degree: number;
}

export interface GraphData {
  nodes: GraphNode[];
  links: { source: string; target: string }[];
}

/** The folders that get a color, in the order the colors are handed out. */
export function folderList(index: VaultIndex): string[] {
  return [...new Set(index.notes.map((n) => n.folder).filter(Boolean))].sort();
}

export function folderColor(folder: string, folders: string[]): string {
  const i = folders.indexOf(folder);
  return i < 0 ? "--graph-root" : `--graph-${(i % 8) + 1}`;
}

export function graphData(index: VaultIndex, boards: Board[]): GraphData {
  const folders = folderList(index);
  const nodes: GraphNode[] = index.notes.map((n) => ({
    id: `n:${n.path}`,
    label: n.title,
    kind: "note",
    path: n.path,
    board: null,
    color: folderColor(n.folder, folders),
    degree: 0,
  }));
  const links = index.links.map(([a, b]) => ({ source: nodes[a].id, target: nodes[b].id }));
  const known = new Map(boards.map((b) => [b.id, b]));
  const boardNodes = new Map<string, GraphNode>();
  index.notes.forEach((n, i) => {
    for (const id of new Set(n.boards)) {
      const board = known.get(id);
      if (!board) continue;
      if (!boardNodes.has(id)) {
        boardNodes.set(id, { id: `b:${id}`, label: board.name, kind: "board", path: null, board: id, color: board.color ?? "--accent", degree: 0 });
      }
      links.push({ source: nodes[i].id, target: `b:${id}` });
    }
  });
  const all = [...nodes, ...boardNodes.values()];
  const byId = new Map(all.map((n) => [n.id, n]));
  for (const l of links) {
    byId.get(l.source)!.degree++;
    byId.get(l.target)!.degree++;
  }
  return { nodes: all, links };
}

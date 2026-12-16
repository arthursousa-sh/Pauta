// What Pauta knows about a board, shown beside a vault note that names it in `pauta_quadro`.
// Pure: the index and the day come in as arguments (like lib/home).
import type { Card, Index, PubStatus, When } from "../api";
import { projectSummary, type ProjectSummary } from "../home/projects";

export const LIMITS = { deadlines: 5, active: 6, posts: 5, published: 3 };

export interface InfoItem {
  kind: "card" | "event";
  id: string;
  title: string;
  date: string | null;
  time: string | null;
  /** A deadline already past. */
  late: boolean;
  /** Active cards: the column's name. */
  column: string | null;
  network: string | null;
  status: PubStatus | null;
}

export interface Capped {
  items: InfoItem[];
  /** How many were left out. */
  more: number;
}

export interface PautaInfo {
  board: { id: string; name: string; color: string | null };
  columns: { id: string; name: string; count: number }[];
  /** "Updated …" and the last action, as on Início. */
  summary: ProjectSummary;
  deadlines: Capped;
  active: Capped;
  posts: Capped;
}

const cap = (items: InfoItem[], n: number): Capped => ({ items: items.slice(0, n), more: Math.max(0, items.length - n) });

const item = (card: Card, o: Partial<InfoItem> = {}): InfoItem => ({
  kind: "card",
  id: card.id,
  title: card.title,
  date: null,
  time: null,
  late: false,
  column: null,
  network: card.network,
  status: card.publication?.status ?? null,
  ...o,
});

/** Earlier first; an all-day item before a timed one on the same day; no date last. */
function byWhen(a: { date: string | null; time: string | null }, b: { date: string | null; time: string | null }): number {
  if (a.date !== b.date) return a.date === null ? 1 : b.date === null ? -1 : a.date < b.date ? -1 : 1;
  return (a.time ?? "") < (b.time ?? "") ? -1 : (a.time ?? "") > (b.time ?? "") ? 1 : 0;
}

const at = (w: When | null | undefined) => ({ date: w?.date ?? null, time: w?.time ?? null });

export function pautaInfo(index: Index, boardId: string, date: string): PautaInfo | null {
  const board = index.boards.find((b) => b.id === boardId);
  if (!board) return null;
  const cards = index.cards.filter((c) => c.board === boardId);
  const done = new Set(board.columns.filter((c) => c.role === "done").map((c) => c.id));
  const order = new Map(board.columns.map((c, i) => [c.id, i]));

  const deadlines: InfoItem[] = [
    ...cards.filter((c) => c.due && !done.has(c.column)).map((c) => item(c, { ...at(c.due), late: c.due!.date < date })),
    ...index.events
      .filter((e) => e.links.board === boardId && (e.end?.date ?? e.when.date) >= date)
      .map((e): InfoItem => ({ kind: "event", id: e.id, title: e.title, ...at(e.when), late: false, column: null, network: null, status: null })),
  ].sort((a, b) => Number(b.late) - Number(a.late) || byWhen(a, b));

  const active = cards
    .filter((c) => {
      const role = board.columns.find((col) => col.id === c.column)?.role;
      return role !== "inbox" && role !== "done";
    })
    .sort((a, b) => (order.get(a.column) ?? 0) - (order.get(b.column) ?? 0) || (a.rank < b.rank ? -1 : a.rank > b.rank ? 1 : 0))
    .map((c) => item(c, { column: board.columns.find((col) => col.id === c.column)?.name ?? c.column }));

  const posts = index.cards.filter((c) => c.publication && (c.board === boardId || c.links.board === boardId));
  const upcoming = posts
    .filter((c) => c.publication!.status === "planned" || c.publication!.status === "scheduled")
    .map((c) => item(c, at(c.publication!.at)))
    .sort(byWhen);
  const published = posts
    .filter((c) => c.publication!.status === "published")
    .map((c) => item(c, at(c.publication!.at)))
    .sort((a, b) => byWhen(b, a))
    .slice(0, LIMITS.published);

  return {
    board: { id: board.id, name: board.name, color: board.color },
    columns: board.columns.map((c) => ({ id: c.id, name: c.name, count: cards.filter((k) => k.column === c.id).length })),
    summary: projectSummary(board, index, date),
    deadlines: cap(deadlines, LIMITS.deadlines),
    active: cap(active, LIMITS.active),
    posts: cap([...upcoming, ...published], LIMITS.posts),
  };
}

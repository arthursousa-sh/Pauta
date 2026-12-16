import { describe, expect, it } from "vitest";
import type { Board, Card, Column, Index, PautaEvent, PubStatus, When } from "../api";
import { pautaInfo } from "./pauta-info";

const TODAY = "2026-11-03";
const columns: Column[] = [
  { id: "inbox", name: "A fazer", role: "inbox", limit: null },
  { id: "doing", name: "Fazendo", role: null, limit: null },
  { id: "review", name: "Revisão", role: null, limit: null },
  { id: "done", name: "Pronto", role: "done", limit: null },
];
const board = (id: string): Board => ({ id, name: `Quadro ${id}`, kind: "project", color: "#123456", columns, dir: "", hash: "" });
const when = (date: string, time: string | null = null): When => ({ date, time: time && `${time}:00`, at: null });
const card = (id: string, o: Partial<Card>): Card =>
  ({
    id, board: "p", title: id, kind: "task", column: "inbox", rank: "m", tags: [], network: null, publication: null, due: null,
    reminders: null, links: { board: null, siblings: [], article: null }, created: null, updated: null, metrics: null, art: null,
    assets: [], column_since: null, body: "", checklist: { done: 0, total: 0 }, path: "", hash: "", ...o,
  }) as Card;
const post = (id: string, status: PubStatus, date: string | null, o: Partial<Card> = {}) =>
  card(id, { kind: "post", network: "linkedin", publication: { at: date ? when(date, "09:00") : null, status, url: null, published_at: null }, ...o });
const event = (id: string, date: string, o: Partial<PautaEvent> = {}): PautaEvent =>
  ({ id, title: id, kind: "event", when: when(date), end: null, reminders: null, links: { board: "p", siblings: [], article: null }, tags: [], body: "", path: "", hash: "", ...o }) as PautaEvent;
const index = (cards: Card[], events: PautaEvent[] = []): Index =>
  ({ config: { timezone: "America/Recife" }, boards: [board("p"), board("q")], cards, events, invalid: [], readiness: {} }) as unknown as Index;
const ids = (xs: { id: string }[]) => xs.map((x) => x.id);

describe("pautaInfo", () => {
  it("is null for a board Pauta does not have", () => {
    expect(pautaInfo(index([]), "ghost", TODAY)).toBeNull();
  });

  it("names the board and counts the cards in each column", () => {
    const info = pautaInfo(index([card("a", {}), card("b", { column: "doing" }), card("c", { column: "doing" }), card("x", { board: "q" })]), "p", TODAY)!;
    expect(info.board).toEqual({ id: "p", name: "Quadro p", color: "#123456" });
    expect(info.columns.map((c) => [c.name, c.count])).toEqual([["A fazer", 1], ["Fazendo", 2], ["Revisão", 0], ["Pronto", 0]]);
  });

  it("lists late deadlines first, leaves done cards out, and takes linked events that have not ended", () => {
    const cards = [
      card("soon", { due: when("2026-11-10") }),
      card("late", { due: when("2026-11-01") }),
      card("finished", { column: "done", due: when("2026-11-02") }),
      card("other", { board: "q", due: when("2026-11-04") }),
    ];
    const events = [event("ev", "2026-11-05"), event("past", "2026-10-01"), event("elsewhere", "2026-11-04", { links: { board: "q", siblings: [], article: null } })];
    const d = pautaInfo(index(cards, events), "p", TODAY)!.deadlines;
    expect(ids(d.items)).toEqual(["late", "ev", "soon"]);
    expect(d.items.map((i) => i.late)).toEqual([true, false, false]);
    expect(d.items[1].kind).toBe("event");
    expect(d.more).toBe(0);
  });

  it("caps deadlines at 5 and says how many more", () => {
    const cards = Array.from({ length: 7 }, (_, i) => card(`c${i}`, { due: when(`2026-11-1${i}`) }));
    const d = pautaInfo(index(cards), "p", TODAY)!.deadlines;
    expect(ids(d.items)).toEqual(["c0", "c1", "c2", "c3", "c4"]);
    expect(d.more).toBe(2);
  });

  it("lists active cards between the inbox and done, by column then rank, capped at 6", () => {
    const cards = [
      card("in", {}),
      card("r1", { column: "review", rank: "a" }),
      card("d2", { column: "doing", rank: "b" }),
      card("d1", { column: "doing", rank: "a" }),
      card("ok", { column: "done" }),
      ...Array.from({ length: 5 }, (_, i) => card(`z${i}`, { column: "review", rank: `z${i}` })),
    ];
    const a = pautaInfo(index(cards), "p", TODAY)!.active;
    expect(ids(a.items)).toEqual(["d1", "d2", "r1", "z0", "z1", "z2"]);
    expect(a.items[0].column).toBe("Fazendo");
    expect(a.more).toBe(2);
  });

  it("lists upcoming posts first, then the 3 latest published, from this board or linked to it", () => {
    const cards = [
      post("pub1", "published", "2026-10-01"),
      post("pub3", "published", "2026-10-20"),
      post("pub2", "published", "2026-10-10"),
      post("pub0", "published", "2026-09-01"),
      post("next", "scheduled", "2026-11-05", { board: "q", links: { board: "p", siblings: [], article: null } }),
      post("later", "planned", null),
      post("skip", "skipped", "2026-11-01"),
      post("foreign", "scheduled", "2026-11-04", { board: "q" }),
    ];
    const p = pautaInfo(index(cards), "p", TODAY)!.posts;
    expect(ids(p.items)).toEqual(["next", "later", "pub3", "pub2", "pub1"]);
    expect(p.items[0]).toMatchObject({ network: "linkedin", status: "scheduled", date: "2026-11-05" });
    expect(p.more).toBe(0);
  });
});

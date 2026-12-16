// Finding notes by title, the keyboard's way into the graph.

/** Without accents or case, so "acao" finds "Ação". */
export function fold(s: string): string {
  return s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

/** Indexes of the notes whose title contains the query: titles that start with it first, then shorter ones. */
export function matches(notes: { title: string }[], query: string): number[] {
  const q = fold(query.trim());
  if (!q) return [];
  return notes
    .map((n, i) => ({ i, t: fold(n.title) }))
    .filter((n) => n.t.includes(q))
    .sort((a, b) => Number(!a.t.startsWith(q)) - Number(!b.t.startsWith(q)) || a.t.length - b.t.length)
    .map((n) => n.i);
}

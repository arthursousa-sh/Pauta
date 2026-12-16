// The Vault tab: the graph, search, the note pane with its links, "No Pauta", and the empty state.
import { audit, finish, newPage, problems } from "./harness.mjs";

const record = () => {
  window.__calls = [];
  window.__override = (cmd, args) => {
    if (["open_url", "open_in_obsidian"].includes(cmd)) {
      window.__calls.push([cmd, args]);
      return null;
    }
    return undefined;
  };
};

const title = (page) => page.locator("#vault-note-title").textContent();

for (const scheme of ["light", "dark"]) {
  const page = await newPage(scheme, { init: record });
  await page.click("nav >> text=Vault");
  const label = await page.locator('.graph[role="img"]').getAttribute("aria-label");
  if (!label?.includes("8 notas") || !label.includes("12 ligações")) problems.push(`[${scheme}] graph label: ${label}`);
  const legend = await page.locator(".legend").textContent();
  for (const f of ["decisoes", "ideias", "journal", "projetos", "raiz", "quadro do Pauta"]) {
    if (!legend.includes(f)) problems.push(`[${scheme}] legend misses ${f}: ${legend}`);
  }

  // Search is the keyboard's way in: accents and case do not matter, Enter opens the best match.
  await page.fill('input[type="search"]', "MECANICAS");
  const results = await page.locator("#vault-results button").allTextContents();
  if (results.length !== 1 || !results[0].includes("Ideias de mecânicas")) problems.push(`[${scheme}] search results: ${results}`);
  await page.keyboard.press("Enter");
  await page.waitForSelector("#vault-note-title");
  if ((await title(page)) !== "Ideias de mecânicas") problems.push(`[${scheme}] Enter opened ${await title(page)}`);
  if ((await page.locator(".note .unresolved").textContent()) !== "Nota que não existe") problems.push(`[${scheme}] unresolved link not marked`);
  if (await page.locator(".note .info").count()) problems.push(`[${scheme}] a note without pauta_quadro shows No Pauta`);

  // A wikilink opens the other note in the same pane.
  await page.click('.note a[data-note="projetos/Dungeon Meister.md"]');
  await page.waitForFunction(() => document.querySelector("#vault-note-title")?.textContent === "Dungeon Meister");
  const info = await page.locator(".note .info").textContent();
  for (const s of ["No Pauta", "Dungeon Meister", "Prazos", "Em andamento", "Posts", "Abrir quadro"]) {
    if (!info.includes(s)) problems.push(`[${scheme}] No Pauta misses "${s}"`);
  }
  await audit(page, "vault-note", scheme);

  // Links never navigate the window: external ones go to the browser, editing goes to Obsidian.
  const before = page.url();
  await page.click('.note a[href^="https://"]');
  await page.click("text=Abrir no Obsidian");
  const calls = await page.evaluate(() => window.__calls);
  if (page.url() !== before) problems.push(`[${scheme}] an external link navigated the app to ${page.url()}`);
  if (JSON.stringify(calls) !== JSON.stringify([["open_url", { url: "https://example.com/dungeon-meister" }], ["open_in_obsidian", { path: "projetos/Dungeon Meister.md" }]])) {
    problems.push(`[${scheme}] link and Obsidian calls: ${JSON.stringify(calls)}`);
  }

  // A card in "No Pauta" opens in the card editor.
  await page.locator(".note .info .line").first().click();
  if (!(await page.locator("aside.editor").count())) {
    problems.push(`[${scheme}] clicking a card in No Pauta did not open the editor`);
  }
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  if (await page.locator("#vault-note-title").count()) problems.push(`[${scheme}] Esc did not close the note`);
  await page.close();
}

// What a note says is untrusted: it is sanitized before it is shown.
const hostile = await newPage("light", {
  init: () => {
    window.__override = (cmd) =>
      cmd === "vault_note"
        ? { path: "x.md", title: "x", boards: [], links: {}, body: '<img src=x onerror="window.__xss=1"> <script>window.__xss=2</script> [a](javascript:window.__xss=3)\n\n<style>.note { display: none }</style>' }
        : undefined;
  },
});
await hostile.click("nav >> text=Vault");
await hostile.fill('input[type="search"]', "Início");
await hostile.keyboard.press("Enter");
await hostile.waitForSelector("#vault-note-title");
await hostile.click(".note .body a").catch(() => {});
await hostile.waitForTimeout(300);
if (await hostile.evaluate(() => window.__xss)) problems.push("a script in a note ran");
if (await hostile.locator(".note .body img[onerror], .note .body script").count()) problems.push("a note kept an event handler or script");
// CSS written for Obsidian must not restyle Pauta.
if (await hostile.locator("style", { hasText: ".note { display: none }" }).count()) problems.push("a note's <style> reached the page");

// A gesture the system cancels is not a click: the node under it stays closed.
const touch = await newPage("light");
await touch.emulateMedia({ reducedMotion: "reduce" }); // a settled graph, so nodes stay put
await touch.click("nav >> text=Vault");
await touch.waitForSelector('.graph[role="img"]');
const spot = await touch.evaluate(() => {
  const c = document.querySelector(".graph canvas");
  const box = c.getBoundingClientRect();
  for (let y = box.top + 10; y < box.bottom; y += 6) {
    for (let x = box.left + 10; x < box.right; x += 6) {
      c.dispatchEvent(new PointerEvent("pointermove", { clientX: x, clientY: y, bubbles: true }));
      if (c.style.cursor === "pointer") return { x, y };
    }
  }
  return null;
});
if (!spot) problems.push("no node found on the canvas");
else {
  await touch.mouse.move(spot.x, spot.y);
  await touch.mouse.down();
  await touch.evaluate(() => document.querySelector(".graph canvas").dispatchEvent(new PointerEvent("pointercancel", { pointerId: 1, bubbles: true })));
  await touch.mouse.up();
  await touch.waitForTimeout(300);
  // A note node opens the pane; a board node leaves the tab.
  const opened = async () => (await touch.locator("#vault-note-title").count()) > 0 || !(await touch.locator(".graph").count());
  if (await opened()) problems.push("a cancelled pointer opened what was under it");
  await touch.mouse.click(spot.x, spot.y);
  await touch.waitForTimeout(300);
  if (!(await opened())) problems.push("a click on the node found did nothing, so the cancel check proves nothing");
}

// Scans can finish out of order; the graph keeps the newest one.
const race = await newPage("light", {
  init: () => {
    let calls = 0;
    window.__override = (cmd) => {
      if (cmd !== "vault_index") return undefined;
      const ix = window.__fixtures.vault.index;
      // The second scan is old and slow: three notes, arriving after the third.
      if (++calls === 2) return new Promise((r) => setTimeout(() => r({ ...ix, notes: ix.notes.slice(0, 3), links: [] }), 400));
      return ix;
    };
  },
});
await race.click("nav >> text=Vault");
await race.waitForSelector('.graph[role="img"]');
await race.evaluate(() => {
  window.__emit("pauta://vault-changed");
  setTimeout(() => window.__emit("pauta://vault-changed"), 50);
});
await race.waitForTimeout(800);
const raced = await race.locator('.graph[role="img"]').getAttribute("aria-label");
if (!raced?.includes("8 notas")) problems.push(`an older scan replaced a newer one: ${raced}`);

// Without a vault, the tab says so and points to Settings.
const none = await newPage("light", {
  init: () => {
    window.__override = (cmd) => (cmd === "vault_index" ? Promise.reject({ kind: "no_vault", message: "nenhum vault" }) : undefined);
  },
});
await none.click("nav >> text=Vault");
await none.click("text=Abrir Configurações");
if (!(await none.locator("text=Vault do Obsidian").count())) problems.push("the empty state did not lead to the vault setting");

await finish("ok: the Vault tab shows the graph, searches, opens notes and links, and shows what Pauta knows");

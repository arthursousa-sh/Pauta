// Moving a card to another board: dropped on the board's tab, or chosen in the editor's "Quadro" field.
import { finish, newPage, problems } from "./harness.mjs";

const init = () => {
  window.__moves = [];
  window.__override = (cmd, args) => {
    if (cmd !== "move_card_to_board") return undefined;
    window.__moves.push(args);
    const card = window.__fixtures.index.cards.find((c) => c.id === args.id);
    return { ...card, board: args.board, column: "backlog", hash: "moved" };
  };
};

const page = await newPage("light", { init });
await page.click("nav >> text=Quadros");
await page.click("#tab-conteudo");
await page.dragAndDrop('[data-id="01JBX3K9Q2AB"]', "#tab-dungeon-meister");
await page.waitForFunction(() => window.__moves.length === 1, null, { timeout: 4000 }).catch(() => {});
const dropped = await page.evaluate(() => window.__moves);
if (dropped.length !== 1 || dropped[0].id !== "01JBX3K9Q2AB" || dropped[0].board !== "dungeon-meister") {
  problems.push(`dropping a card on another board's tab did not move it there: ${JSON.stringify(dropped)}`);
}
const toast = await page.locator('[role="status"]').textContent();
if (!toast?.includes("Dungeon Meister")) problems.push(`no confirmation names the target board: ${toast}`);
// The current board's own tab is not a drop target.
await page.dragAndDrop('[data-id="01JBX3K9Q3CD"]', "#tab-conteudo");
await page.waitForTimeout(300);
if ((await page.evaluate(() => window.__moves.length)) !== 1) problems.push("dropping on the current board's tab moved the card");

const editor = await newPage("light", { init });
await editor.click("nav >> text=Quadros");
await editor.click('[data-id="01JBX9CRLF01"]');
await editor.locator('aside label:has-text("Quadro") select').selectOption("dungeon-meister");
await editor.waitForFunction(() => window.__moves.length === 1, null, { timeout: 4000 }).catch(() => {});
const chosen = await editor.evaluate(() => window.__moves);
if (chosen.length !== 1 || chosen[0].id !== "01JBX9CRLF01" || chosen[0].board !== "dungeon-meister") {
  problems.push(`the editor's board field did not move the card: ${JSON.stringify(chosen)}`);
}

await finish("ok: a card moves to another board by dropping it on the tab or from the editor");

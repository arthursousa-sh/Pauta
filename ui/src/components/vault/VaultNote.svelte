<script lang="ts">
  // One vault note beside the graph: read-only, its wikilinks navigate, editing happens in Obsidian.
  import { api, type VaultNote } from "../../lib/api";
  import { t } from "../../lib/i18n";
  import { app, fail } from "../../lib/store.svelte";
  import { pautaInfo } from "../../lib/vault/pauta-info";
  import { renderNote } from "../../lib/vault/wikilinks";
  import Icon from "../Icon.svelte";
  import PautaInfo from "./PautaInfo.svelte";

  let { note, onopen, onclose }: { note: VaultNote; onopen: (path: string) => void; onclose: () => void } = $props();

  const folder = $derived(note.path.includes("/") ? note.path.slice(0, note.path.lastIndexOf("/")) : "");
  const html = $derived(renderNote(note.body, note.links));
  /** Only the boards Pauta has; a name it does not know is skipped. */
  const infos = $derived(
    app.index && app.today ? note.boards.flatMap((id) => pautaInfo(app.index!, id, app.today!.date) ?? []) : [],
  );

  /** No click inside the note may navigate the window away from the app. */
  function click(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest("a");
    if (!a) return;
    e.preventDefault();
    if (a.dataset.note) onopen(a.dataset.note);
    else if (/^https?:\/\//.test(a.getAttribute("href") ?? "")) api.openUrl(a.href).catch(fail);
  }
</script>

<aside class="note" aria-labelledby="vault-note-title">
  <header>
    <div class="titles">
      <h2 id="vault-note-title">{note.title}</h2>
      {#if folder}<p class="small muted">{folder}/</p>{/if}
    </div>
    <button class="with-icon" onclick={() => api.openInObsidian(note.path).catch(fail)}>
      <Icon name="external-link" />{t("vault.open_in_obsidian")}
    </button>
    <button class="ghost" aria-label={t("common.close")} title={`${t("common.close")} (Esc)`} onclick={onclose}><Icon name="x" /></button>
  </header>

  <div class="scroll">
  {#each infos as info (info.board.id)}
    <PautaInfo {info} date={app.today!.date} />
  {/each}

  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <!-- The links inside are real anchors and keep their keyboard behavior; this only routes the click. -->
  <div class="markdown body" onclick={click}>{@html html}</div>
  </div>
</aside>

<style>
  .note {
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-left: 1px solid var(--border);
    background: var(--surface);
  }

  header {
    display: flex;
    align-items: flex-start;
    gap: var(--sp-2);
    padding: var(--sp-4) var(--sp-4) var(--sp-3);
    border-bottom: 1px solid var(--border);
  }

  .titles {
    flex: 1;
    min-width: 0;
  }

  h2 {
    font-size: var(--fs-xl);
    overflow-wrap: anywhere;
  }

  .titles p {
    margin: 2px 0 0;
    overflow-wrap: anywhere;
  }

  .scroll {
    flex: 1;
    overflow: auto;
  }

  .body {
    padding: var(--sp-3) var(--sp-4) var(--sp-5);
  }

  .body :global(h1) {
    font-size: var(--fs-lg);
    margin: var(--sp-3) 0 var(--sp-2);
  }

  .body :global(h3) {
    font-size: var(--fs-md);
    margin: var(--sp-3) 0 var(--sp-1);
  }

  .body :global(.unresolved) {
    color: var(--text-muted);
    text-decoration: underline dotted;
  }
</style>

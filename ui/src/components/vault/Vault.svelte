<script lang="ts">
  // The Vault tab: the Obsidian vault as a graph, a note beside it, and what Pauta knows about it.
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { api, errorMessage, isCmdError, type VaultIndex, type VaultNote as Note } from "../../lib/api";
  import { t } from "../../lib/i18n";
  import { app, fail } from "../../lib/store.svelte";
  import { folderColor, folderList, graphData } from "../../lib/vault/graph";
  import { matches } from "../../lib/vault/search";
  import VaultGraph from "./VaultGraph.svelte";
  import VaultNote from "./VaultNote.svelte";

  const MAX_RESULTS = 8;

  let index = $state<VaultIndex | null>(null);
  /** "none": no vault on this machine; otherwise the backend's message. */
  let problem = $state<"none" | string | null>(null);
  let note = $state<Note | null>(null);
  let query = $state("");

  const data = $derived(index && app.index ? graphData(index, app.index.boards) : null);
  const folders = $derived(index ? folderList(index) : []);
  const hasRoot = $derived(index?.notes.some((n) => n.folder === "") ?? false);
  const found = $derived(index ? matches(index.notes, query) : []);
  const highlight = $derived(query.trim() && index ? new Set(found.map((i) => `n:${index!.notes[i].path}`)) : null);
  const counts = $derived({ notes: index?.notes.length ?? 0, links: data?.links.length ?? 0 });

  /** Guards against an older scan arriving after a newer one. */
  let scans = 0;

  async function loadIndex() {
    const ticket = ++scans;
    try {
      const ix = await api.vaultIndex();
      if (ticket !== scans) return;
      index = ix;
      problem = null;
    } catch (e) {
      if (ticket !== scans) return;
      index = null;
      problem = isCmdError(e) && e.kind === "no_vault" ? "none" : errorMessage(e);
    }
  }

  /** Guards against an older note arriving after a newer click. */
  let wanted = 0;

  async function loadNote(path: string | null) {
    const ticket = ++wanted;
    if (!path) {
      note = null;
      return;
    }
    try {
      const n = await api.vaultNote(path);
      if (ticket === wanted) note = n;
    } catch (e) {
      if (ticket !== wanted) return;
      // The note was renamed or deleted in Obsidian while open.
      if (isCmdError(e) && e.kind === "not_found") app.vaultNote = null;
      else fail(e);
    }
  }

  function open(path: string) {
    app.vaultNote = path;
  }

  function openBoard(id: string) {
    app.boardId = id;
    app.view = "boards";
  }

  function onSearchKey(e: KeyboardEvent) {
    if (e.key === "Enter" && found.length && index) {
      e.preventDefault();
      open(index.notes[found[0]].path);
      query = "";
    } else if (e.key === "Escape" && query) {
      e.stopPropagation();
      query = "";
    }
  }

  function onKey(e: KeyboardEvent) {
    // Esc closes the note unless something above it (an editor, a dialog) is open.
    const busy = app.openCard || app.openEvent || app.paletteOpen || document.querySelector("dialog[open]");
    if (e.key === "Escape" && app.vaultNote && !busy && !e.defaultPrevented) app.vaultNote = null;
  }

  $effect(() => {
    void loadNote(app.vaultNote);
  });

  onMount(() => {
    loadIndex();
    const off = listen("pauta://vault-changed", async () => {
      await loadIndex();
      await loadNote(app.vaultNote);
    });
    return () => void off.then((f) => f());
  });
</script>

<svelte:window onkeydown={onKey} />

<div class="vault" class:with-note={note !== null}>
  <header>
    <h1 class="display">{t("vault.title")}</h1>
    {#if index}
      <p class="muted small">{t("vault.count", counts)}</p>
      <div class="search">
        <input
          type="search"
          bind:value={query}
          onkeydown={onSearchKey}
          placeholder={t("vault.search")}
          aria-label={t("vault.search")}
          aria-controls={query.trim() ? "vault-results" : undefined}
        />
        {#if query.trim()}
          <ul id="vault-results" class="results" aria-label={t("vault.results")}>
            {#each found.slice(0, MAX_RESULTS) as i (i)}
              <li>
                <button
                  onclick={() => {
                    open(index!.notes[i].path);
                    query = "";
                  }}
                >
                  <span class="dot" style:background={`var(${folderColor(index.notes[i].folder, folders)})`}></span>
                  {index.notes[i].title}
                  {#if index.notes[i].folder}<span class="muted small">{index.notes[i].folder}</span>{/if}
                </button>
              </li>
            {:else}
              <li class="muted small none">{t("vault.no_results")}</li>
            {/each}
          </ul>
        {/if}
      </div>
    {/if}
  </header>

  {#if problem === "none"}
    <div class="empty">
      <h2>{t("vault.none_title")}</h2>
      <p class="muted">{t("vault.none_text")}</p>
      <button onclick={() => (app.view = "settings")}>{t("vault.go_settings")}</button>
    </div>
  {:else if problem}
    <div class="empty" role="alert">
      <h2>{t("vault.error")}</h2>
      <p class="muted"><code>{problem}</code></p>
    </div>
  {:else if index && data}
    {#if index.truncated}<p class="warn small" role="status">{t("vault.truncated")}</p>{/if}
    <div class="stage">
      {#if index.notes.length}
        <VaultGraph
          {data}
          {highlight}
          selected={app.vaultNote}
          label={t("vault.graph_label", counts)}
          onopen={open}
          onboard={openBoard}
        />
        <ul class="legend" aria-label={t("vault.legend")}>
          {#each folders as f (f)}
            <li><span class="dot" style:background={`var(${folderColor(f, folders)})`}></span>{f}</li>
          {/each}
          {#if hasRoot}<li><span class="dot" style:background="var(--graph-root)"></span>{t("vault.root")}</li>{/if}
          {#if data.nodes.some((n) => n.kind === "board")}<li><span class="diamond"></span>{t("vault.board_legend")}</li>{/if}
        </ul>
      {:else}
        <p class="empty muted">{t("vault.empty")}</p>
      {/if}
    </div>
    {#if note}
      <VaultNote {note} onopen={open} onclose={() => (app.vaultNote = null)} />
    {/if}
  {:else}
    <p class="muted empty">{t("app.loading")}</p>
  {/if}
</div>

<style>
  .vault {
    display: grid;
    grid-template-columns: 1fr;
    grid-template-rows: auto auto 1fr;
    height: 100%;
    min-height: 0;
  }

  .vault.with-note {
    grid-template-columns: 1fr minmax(320px, 440px);
  }

  header {
    grid-column: 1 / -1;
    display: flex;
    align-items: baseline;
    gap: var(--sp-3);
    flex-wrap: wrap;
    padding: var(--sp-4) var(--sp-5) var(--sp-3);
    border-bottom: 1px solid var(--border);
  }

  header p {
    margin: 0;
  }

  .search {
    position: relative;
    margin-left: auto;
    width: min(320px, 100%);
  }

  .search input {
    width: 100%;
  }

  .results {
    position: absolute;
    z-index: 5;
    top: calc(100% + 4px);
    left: 0;
    right: 0;
    margin: 0;
    padding: var(--sp-1);
    list-style: none;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-2);
  }

  .results button {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    width: 100%;
    border: none;
    background: transparent;
    text-align: left;
    padding: var(--sp-1) var(--sp-2);
  }

  .results button:hover,
  .results button:focus-visible {
    background: var(--surface-3);
  }

  .results .small {
    margin-left: auto;
  }

  .results .none {
    padding: var(--sp-1) var(--sp-2);
  }

  .warn {
    grid-column: 1 / -1;
    margin: 0;
    padding: var(--sp-2) var(--sp-5);
    background: var(--warning-soft);
    color: var(--warning);
  }

  .stage {
    grid-row: 3;
    position: relative;
    min-height: 0;
    min-width: 0;
    background: var(--bg);
  }

  .vault :global(.note) {
    grid-row: 3;
  }

  .legend {
    position: absolute;
    left: var(--sp-4);
    bottom: var(--sp-3);
    display: flex;
    flex-wrap: wrap;
    gap: var(--sp-1) var(--sp-3);
    max-width: calc(100% - 2 * var(--sp-4));
    margin: 0;
    padding: var(--sp-1) var(--sp-2);
    list-style: none;
    font-size: var(--fs-xs);
    color: var(--text-muted);
    background: color-mix(in srgb, var(--bg) 85%, transparent);
    border-radius: var(--radius-sm);
    pointer-events: none;
  }

  .legend li {
    display: flex;
    align-items: center;
    gap: 5px;
  }

  .dot {
    flex: none;
    width: 9px;
    height: 9px;
    border-radius: 50%;
  }

  .diamond {
    flex: none;
    width: 8px;
    height: 8px;
    background: var(--accent);
    transform: rotate(45deg);
  }

  .empty {
    grid-column: 1 / -1;
    padding: var(--sp-5);
    max-width: 60ch;
  }

  .empty h2 {
    margin-bottom: var(--sp-2);
  }
</style>

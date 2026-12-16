<script lang="ts">
  // "No Pauta": the board a vault note names, with its deadlines, active cards and posts.
  import { relativeDay } from "../../lib/dates";
  import { updatedLabel } from "../../lib/home/projects";
  import { t } from "../../lib/i18n";
  import { app, networkLabel, openItem } from "../../lib/store.svelte";
  import type { Capped, InfoItem, PautaInfo } from "../../lib/vault/pauta-info";
  import Icon from "../Icon.svelte";

  let { info, date }: { info: PautaInfo; date: string } = $props();

  const day = (i: InfoItem) => (i.date ? relativeDay(i.date, date) : t("vault.no_date"));

  function openBoard() {
    app.boardId = info.board.id;
    app.view = "boards";
  }
</script>

{#snippet list(title: string, group: Capped, meta: (i: InfoItem) => string)}
  {#if group.items.length}
    <h4>{title}</h4>
    <ul>
      {#each group.items as i (i.kind + i.id)}
        <li>
          <button class="line" class:late={i.late} onclick={() => openItem(i.kind, i.id)}>
            <span class="title">{i.title}</span>
            <span class="meta">{meta(i)}</span>
          </button>
        </li>
      {/each}
      {#if group.more}<li class="more small muted">{t("vault.more", { n: group.more })}</li>{/if}
    </ul>
  {/if}
{/snippet}

<section class="info" aria-label={t("vault.pauta_board", { name: info.board.name })}>
  <header>
    <span class="kicker">{t("vault.pauta")}</span>
    <h3><span class="diamond" style:background={info.board.color ?? "var(--accent)"}></span>{info.board.name}</h3>
    <button class="with-icon small-btn" onclick={openBoard}><Icon name="columns-3" />{t("vault.open_board")}</button>
  </header>
  {#if info.summary.updated || info.summary.last}
    <p class="small muted">
      {[info.summary.updated && updatedLabel(info.summary.updated, date), info.summary.last?.text].filter(Boolean).join(" · ")}
    </p>
  {/if}
  <p class="columns small">
    {#each info.columns as c (c.id)}<span>{c.name} <strong>{c.count}</strong></span>{/each}
  </p>
  {@render list(t("vault.deadlines"), info.deadlines, (i) => (i.late ? `${day(i)} · ${t("vault.late")}` : day(i)))}
  {@render list(t("vault.active"), info.active, (i) => i.column ?? "")}
  {@render list(t("vault.posts"), info.posts, (i) => [day(i), networkLabel(i.network), i.status ? t(`status.${i.status}`) : ""].filter(Boolean).join(" · "))}
</section>

<style>
  .info {
    padding: var(--sp-3) var(--sp-4);
    border-bottom: 1px solid var(--border);
    background: var(--surface-2);
  }

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px var(--sp-2);
  }

  .kicker {
    flex-basis: 100%;
  }

  h3 {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    flex: 1;
    min-width: 0;
    font-size: var(--fs-lg);
  }

  .diamond {
    flex: none;
    width: 9px;
    height: 9px;
    transform: rotate(45deg);
  }

  .small-btn {
    font-size: var(--fs-sm);
    padding: 2px var(--sp-2);
  }

  p {
    margin: var(--sp-1) 0 0;
  }

  .columns {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--sp-3);
  }

  .columns strong {
    font-weight: 600;
  }

  h4 {
    margin: var(--sp-3) 0 var(--sp-1);
    font-size: var(--fs-xs);
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--text-muted);
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .line {
    display: flex;
    flex-direction: column;
    width: 100%;
    border: none;
    background: transparent;
    text-align: left;
    padding: 3px var(--sp-1);
    border-radius: var(--radius-sm);
  }

  .line:hover {
    background: var(--surface-3);
  }

  .meta {
    font-size: var(--fs-sm);
    color: var(--text-muted);
  }

  .late .meta {
    color: var(--danger);
    font-weight: 600;
  }

  .title {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .more {
    padding: 2px var(--sp-1);
  }
</style>

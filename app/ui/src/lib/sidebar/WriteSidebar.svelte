<script lang="ts">
  import { WRITE_KEYS, type WriteAction } from "./keys";
  // WRITE's sidebar, neo-tree style, with six sources: Files (the
  // Space's tree), Buffers (Pages opened in this window), Git (the
  // uncommitted Pages), Pins (the Space's Harpoon pins, SPC h 1–4),
  // Backlinks (the Pages linking to the open one, each its title and line,
  // then the unlinked mentions of its title, read while the source shows,
  // each with "link it") and
  // Similar (the Pages most like the open one, by semantic search, each at
  // its closest paragraph; read while the source shows). While it has focus: j/k move between rows, Enter
  // opens, `/` filters, and on the focused row `a` adds a Page, `A` a
  // folder, `r` renames, `m` moves and `d` deletes (after y), all through
  // slate-core (`ctx.files`); `f` files a plan (a plan.md, its folder, or
  // an Inbox Page) to a project. The keys are `WRITE_KEYS`. The shell
  // (Sidebar.svelte) switches sources.
  import { tick } from "svelte";
  import FileTree from "../FileTree.svelte";
  import KindIcon, { kindOf } from "../KindIcon.svelte";
  import { type KeyHandlers, dispatchKey } from "../keymap";
  import { rowNav } from "./rowNav";
  import { editingMap } from "../agent/agents.svelte";
  import type { SidebarProps } from "./types";
  import { api, type Mention, type SearchHit, type UnlinkedMentions } from "../api";
  import { latest } from "../latest";
  import { message } from "../pageSession.svelte";

  let { ctx, source }: SidebarProps = $props();

  let host = $state<HTMLElement>();
  let filter = $state("");
  let filtering = $state(false);
  let filterInput = $state<HTMLInputElement>();

  interface Prompt {
    kind: "page" | "folder" | "rename" | "move";
    label: string;
    value: string;
    /** The row it was asked from (the Page renamed or moved). */
    target: string | null;
  }
  let prompt = $state<Prompt | null>(null);
  let promptInput = $state<HTMLInputElement>();
  /** The Page waiting for y/n before it is deleted. */
  let confirming = $state<string | null>(null);
  let confirmButton = $state<HTMLButtonElement>();

  const matches = (path: string) => !filter || path.toLowerCase().includes(filter.toLowerCase());
  const pages = $derived((ctx.space?.pages ?? []).filter(matches));
  // While filtering, only folders holding a match show.
  const folders = $derived(filter ? [] : (ctx.space?.folders ?? []));
  const buffers = $derived(ctx.buffers.filter(matches));
  const gitPages = $derived((ctx.git?.pages ?? []).filter((p) => matches(p.path)));
  const marks = $derived(Object.fromEntries((ctx.git?.pages ?? []).map((p) => [p.path, p.status])));
  /** Pages an agent session is writing now: "Claude", "OpenCode". */
  const editing = $derived(editingMap(ctx.agents?.presence ?? [], ctx.space?.name ?? null));

  /** Similar: the open Page's closest Pages, or why there are none. */
  let similar = $state<{ page: string; hits: SearchHit[] } | null>(null);
  let similarProblem = $state<string | null>(null);
  const similarReads = latest();
  $effect(() => {
    if (source !== "similar") return;
    const name = ctx.space?.name;
    const page = ctx.current;
    // Read again as the Space changes.
    void ctx.space?.pages;
    const newest = similarReads.start();
    if (!name || !page) {
      similar = null;
      return;
    }
    api.similarPages(name, page).then(
      (r) => {
        if (!newest()) return;
        similar = { page, hits: r.hits };
        similarProblem = null;
      },
      (e) => {
        if (!newest()) return;
        similar = null;
        similarProblem = message(e);
      },
    );
  });
  const semanticOff = $derived(similarProblem?.startsWith("semantic search is off") ?? false);

  /** Backlinks: the open Page's unlinked mentions, read again when its
   *  backlinks or the Space's Pages change (not on each save of its own). */
  let mentions = $state<(UnlinkedMentions & { page: string }) | null>(null);
  const mentionReads = latest();
  const mentionsKey = $derived(
    JSON.stringify([ctx.backlinks.map((b) => `${b.path}:${b.line}`), ctx.space?.pages ?? []]),
  );
  $effect(() => {
    if (source !== "links") return;
    const name = ctx.space?.name;
    const page = ctx.current;
    void mentionsKey;
    const newest = mentionReads.start();
    if (!name || !page) {
      mentions = null;
      return;
    }
    api.unlinkedMentions(name, page).then(
      (m) => {
        if (newest()) mentions = { ...m, page };
      },
      (e) => {
        if (!newest()) return;
        mentions = null;
        ctx.report(message(e));
      },
    );
  });

  /** "link it": that mention becomes a link to the open Page, and so a backlink. */
  async function linkIt(m: Mention) {
    const name = ctx.space?.name;
    const page = ctx.current;
    if (!name || !page) return;
    try {
      await ctx.coreEdit([m.path], () => api.linkMention(name, m, page));
      ctx.refreshBacklinks();
    } catch (e) {
      ctx.report(message(e));
    }
  }

  const STATUS_LETTER = { modified: "M", new: "N", deleted: "D", renamed: "R" } as const;

  const nav = rowNav(() => host, "[data-path]");
  const rows = nav.rows;
  const focusedRow = nav.focused;

  function focusRow(path: string | null): boolean {
    return nav.focusWhere((r) => r.dataset.path === path);
  }

  export function focus() {
    if (!focusRow(ctx.current)) (rows()[0] ?? host)?.focus();
  }

  /** The folder (with a trailing `/`, or "" at the top) a row is in, or is. */
  function folderOf(row: HTMLElement | null): string {
    const path = row?.dataset.path ?? "";
    if (row?.dataset.kind === "folder") return `${path}/`;
    const slash = path.lastIndexOf("/");
    return slash < 0 ? "" : path.slice(0, slash + 1);
  }

  const withMd = (path: string) => (path.endsWith(".md") ? path : `${path}.md`);

  async function ask(next: Prompt) {
    prompt = next;
    await tick();
    promptInput?.focus();
    promptInput?.setSelectionRange(next.value.length, next.value.length);
  }

  /** The focused row's Page, or says why there is none. */
  function focusedPage(): string | null {
    const row = focusedRow();
    const page = row?.dataset.kind === "page" ? row.dataset.path! : null;
    if (!page) ctx.report("r, m and d work on a Page: move to one first");
    return page;
  }

  const handlers: KeyHandlers<WriteAction> = {
    move: (e) => nav.step(e.key === "j" ? 1 : -1),
    filter: () => {
      filtering = true;
      void tick().then(() => filterInput?.focus());
    },
    clear: () => {
      if (!filter) return false;
      clearFilter();
    },
    add: () => {
      const row = focusedRow();
      void ask({ kind: "page", label: "New Page", value: folderOf(row), target: row?.dataset.path ?? null });
    },
    dir: () => {
      const row = focusedRow();
      void ask({ kind: "folder", label: "New folder", value: folderOf(row), target: row?.dataset.path ?? null });
    },
    rename: () => {
      const page = focusedPage();
      if (page) void ask({ kind: "rename", label: "Rename", value: page.slice(page.lastIndexOf("/") + 1), target: page });
    },
    relocate: () => {
      const page = focusedPage();
      if (page) void ask({ kind: "move", label: "Move to", value: page, target: page });
    },
    file: () => {
      const row = focusedRow();
      const path = row?.dataset.path ?? "";
      ctx.fileToProject(row?.dataset.kind === "folder" ? `${path}/plan.md` : path);
    },
    delete: () => {
      const page = focusedPage();
      if (!page) return;
      confirming = page;
      void tick().then(() => confirmButton?.focus());
    },
  };

  /** Handles a key while the sidebar has focus; true if taken. */
  export function key(e: KeyboardEvent): boolean {
    if (e.metaKey || e.ctrlKey || e.altKey) return false;
    if (confirming) {
      if (e.key === "y") void remove();
      else if (e.key === "n" || e.key === "Escape") void cancelConfirm();
      else return false;
      return true;
    }
    if (prompt) return false;
    return dispatchKey(WRITE_KEYS, handlers, e);
  }

  async function submit() {
    const asked = prompt;
    if (!asked) return;
    const value = asked.value.trim();
    prompt = null;
    let landed: string | null = asked.target;
    // A name left empty (or just its folder) makes nothing.
    const empty = !value || (asked.kind !== "folder" && value.endsWith("/"));
    if (!empty) {
      switch (asked.kind) {
        case "page": {
          const path = withMd(value);
          if (await ctx.files.createPage(path)) {
            await ctx.open(path);
            landed = path;
          }
          break;
        }
        case "folder": {
          const path = value.replace(/\/+$/, "");
          if (await ctx.files.createFolder(path)) landed = path;
          break;
        }
        case "rename": {
          const from = asked.target!;
          const to = folderOf(rows().find((r) => r.dataset.path === from) ?? null) + withMd(value);
          if (to !== from && (await ctx.files.movePage(from, to))) landed = to;
          break;
        }
        case "move": {
          const to = withMd(value);
          if (to !== asked.target && (await ctx.files.movePage(asked.target!, to))) landed = to;
          break;
        }
      }
    }
    await tick();
    if (!focusRow(landed)) focus();
  }

  async function cancelPrompt() {
    const target = prompt?.target ?? null;
    prompt = null;
    await tick();
    if (!focusRow(target)) focus();
  }

  async function remove() {
    const path = confirming;
    if (!path) return;
    const next = rows()[rows().findIndex((r) => r.dataset.path === path) + 1]?.dataset.path ?? null;
    confirming = null;
    await ctx.files.deletePage(path);
    await tick();
    if (!focusRow(next) && !focusRow(path)) focus();
  }

  async function cancelConfirm() {
    const path = confirming;
    confirming = null;
    await tick();
    if (!focusRow(path)) focus();
  }

  function clearFilter() {
    filter = "";
    filtering = false;
    void tick().then(focus);
  }

  function filterKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      clearFilter();
    } else if (e.key === "Enter") {
      e.preventDefault();
      rows()[0]?.focus();
    }
  }

  function promptKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      void cancelPrompt();
    } else if (e.key === "Enter") {
      e.preventDefault();
      void submit();
    }
  }

  const rowClass = "row";
</script>

<!-- Holds focus (and so the sidebar's keys) when its source has no rows. -->
<div class="flex min-h-0 flex-1 flex-col focus:outline-none" tabindex="-1" bind:this={host}>
  {#if filtering || filter}
    <label class="mx-2 mb-1 flex items-center gap-1 text-sm">
      <span class="text-chrome-accent">/</span>
      <input
        class="field min-w-0 flex-1"
        aria-label="Filter"
        bind:this={filterInput}
        bind:value={filter}
        onkeydown={filterKey}
      />
    </label>
  {/if}

  <div class="min-h-0 flex-1 overflow-y-auto px-1 pb-2">
    {#if source === "files"}
      {#if ctx.space}
        <FileTree
          {pages}
          {folders}
          locked={ctx.space.private}
          selected={ctx.current}
          {marks}
          {editing}
          expandAll={!!filter}
          onopen={(path) => void ctx.open(path)}
        />
      {/if}
    {:else if source === "buffers"}
      <ul class="text-sm" aria-label="Buffers">
        {#each buffers as path (path)}
          <li>
            <button
              class="{rowClass} {path === ctx.current ? 'selected' : ''}"
              data-path={path}
              data-kind="page"
              onclick={() => void ctx.open(path)}
            >
              <KindIcon kind={kindOf(path)} />
              <span class="truncate">{path}</span>
              {#if path === ctx.current}<span class="row-meta" aria-hidden="true">%</span>{/if}
            </button>
          </li>
        {:else}
          <li class="empty-state m-2">No Pages opened in this window yet.</li>
        {/each}
      </ul>
    {:else if source === "pins"}
      <ol class="text-sm" aria-label="Pins">
        {#each ctx.harpoon.pins as path, i (path)}
          <li>
            <button class={rowClass} data-path={path} data-kind="pin" onclick={() => void ctx.open(path)}>
              <span class="w-3 font-mono text-[11px] text-chrome-muted">{i + 1}</span>
              <KindIcon kind={kindOf(path)} />
              <span class="truncate">{path}</span>
              <span class="row-meta font-mono">SPC h{i + 1}</span>
            </button>
          </li>
        {:else}
          <li class="empty-state m-2">No pins yet: SPC h a pins the open Page, SPC h h reorders.</li>
        {/each}
      </ol>
    {:else if source === "links"}
      <ul class="text-sm" aria-label="Backlinks">
        {#if !ctx.current}
          <li class="empty-state m-2">Open a Page to see what links to it.</li>
        {:else}
          {#each ctx.backlinks as link (`${link.path}:${link.line}`)}
            <li>
              <button
                class="{rowClass} h-auto flex-col items-start gap-0 py-1"
                data-path={link.path}
                data-kind="backlink"
                onclick={() => void ctx.open(link.path, link.line)}
              >
                <span class="w-full truncate">{link.title} <span class="text-chrome-muted">{link.path}:{link.line}</span></span>
                <span class="w-full truncate text-xs text-chrome-muted">{link.text}</span>
              </button>
            </li>
          {:else}
            <li class="empty-state m-2">Nothing links to {ctx.current} yet.</li>
          {/each}
        {/if}
      </ul>
      {#if ctx.current}
        <h3 class="section-label mx-2 mt-3">Unlinked mentions</h3>
        <ul class="text-sm" aria-label="Unlinked mentions">
          {#if mentions && mentions.page === ctx.current}
            {#each mentions.mentions as m (`${m.path}:${m.line}:${m.column}`)}
              <li class="flex items-start gap-1 pr-2">
                <button
                  class="{rowClass} h-auto min-w-0 flex-1 flex-col items-start gap-0 py-1"
                  data-path={m.path}
                  data-kind="mention"
                  onclick={() => void ctx.open(m.path, m.line)}
                >
                  <span class="w-full truncate">{m.title} <span class="text-chrome-muted">{m.path}:{m.line}</span></span>
                  <span class="w-full truncate text-xs text-chrome-muted">{m.text}</span>
                </button>
                <button class="btn btn-secondary btn-sm mt-1 shrink-0" title="Make “{m.found}” a link to {ctx.current}" onclick={() => void linkIt(m)}
                  >link it</button
                >
              </li>
            {:else}
              <li class="empty-state m-2">
                {#if mentions.title}No unlinked mentions of {mentions.title}.{:else}{ctx.current} has no title (a <code># </code>heading), so nothing names it.{/if}
              </li>
            {/each}
          {/if}
        </ul>
      {/if}
    {:else if source === "similar"}
      <ul class="text-sm" aria-label="Similar pages">
        {#if !ctx.current}
          <li class="empty-state m-2">Open a Page to see the Pages most like it.</li>
        {:else if semanticOff}
          <li class="empty-state m-2 flex flex-col items-start gap-2">
            <span>Semantic search is off. Turned on, this lists the Pages closest in meaning to the open one.</span>
            <button class="btn btn-secondary btn-sm" onclick={() => ctx.openSettings?.("search")}>Turn it on in Settings</button>
          </li>
        {:else if similarProblem}
          <li class="empty-state m-2">{similarProblem}</li>
        {:else if similar}
          {#each similar.hits as hit (hit.path)}
            <li>
              <button
                class="{rowClass} h-auto flex-col items-start gap-0 py-1"
                data-path={hit.path}
                data-kind="page"
                onclick={() => void ctx.open(hit.path, hit.line)}
              >
                <span class="w-full truncate">{hit.path}<span class="text-chrome-muted">:{hit.line}</span></span>
                <span class="w-full truncate text-xs text-chrome-muted">{hit.snippet}</span>
              </button>
            </li>
          {:else}
            <li class="empty-state m-2">Nothing like {similar.page} yet.</li>
          {/each}
        {/if}
      </ul>
    {:else if source === "git"}
      <ul class="text-sm" aria-label="Uncommitted Pages">
        {#if !ctx.git}
          <li class="empty-state m-2">This Space isn't a git repository.</li>
        {:else}
          {#each gitPages as page (page.path)}
            <li>
              <button
                class="{rowClass} {page.status === 'deleted' ? 'text-chrome-muted line-through' : ''}"
                data-path={page.path}
                data-kind="page"
                onclick={() => void ctx.open(page.path)}
              >
                <span class="w-3 font-mono text-[11px]" style:color="var(--git-{page.status})" title={page.status}>{STATUS_LETTER[page.status]}</span>
                <KindIcon kind={kindOf(page.path)} />
                <span class="truncate">{page.path}</span>
              </button>
            </li>
          {:else}
            <li class="empty-state m-2">Nothing uncommitted on {ctx.git.branch}.</li>
          {/each}
        {/if}
      </ul>
    {/if}
  </div>

  {#if prompt}
    <label class="mx-2 mb-1 flex flex-col gap-0.5 text-xs text-chrome-muted">
      {prompt.label}
      <input class="field text-sm" aria-label={prompt.label} bind:this={promptInput} bind:value={prompt.value} onkeydown={promptKey} />
    </label>
  {/if}
  {#if confirming}
    <div role="alertdialog" aria-label="Delete Page" class="mx-2 mb-1 rounded-md border border-chrome-danger p-3 text-sm">
      <p>Delete {confirming}? <span class="text-chrome-muted">y / n</span></p>
      <div class="mt-1 flex gap-2">
        <button class="btn btn-danger btn-sm" bind:this={confirmButton} onclick={() => void remove()}>
          Delete
        </button>
        <button class="btn btn-quiet btn-sm" onclick={() => void cancelConfirm()}>Cancel</button>
      </div>
    </div>
  {/if}
</div>

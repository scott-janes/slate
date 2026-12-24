<script lang="ts">
  // WRITE's sidebar, neo-tree style, with three sources: Files (the
  // Space's tree), Buffers (Pages opened in this window) and Git (the
  // uncommitted Pages). While it has focus: j/k move between rows, Enter
  // opens, `/` filters, and on the focused row `a` adds a Page, `A` a
  // folder, `r` renames, `m` moves and `d` deletes (after y), all through
  // slate-core (`ctx.files`). The shell (Sidebar.svelte) switches sources.
  import { tick } from "svelte";
  import FileTree from "../FileTree.svelte";
  import type { SidebarProps } from "./types";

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

  const STATUS_LETTER = { modified: "M", new: "N", deleted: "D", renamed: "R" } as const;

  const rows = () => Array.from(host?.querySelectorAll<HTMLElement>("[data-path]") ?? []);

  /** The row with focus, if it is one of ours. */
  function focusedRow(): HTMLElement | null {
    const row = (document.activeElement as HTMLElement | null)?.closest?.<HTMLElement>("[data-path]");
    return row && host?.contains(row) ? row : null;
  }

  function focusRow(path: string | null): boolean {
    const row = rows().find((r) => r.dataset.path === path);
    row?.focus();
    return !!row;
  }

  export function focus() {
    if (!focusRow(ctx.current)) (rows()[0] ?? host)?.focus();
  }

  function step(by: 1 | -1) {
    const all = rows();
    const at = all.indexOf(focusedRow() as HTMLElement);
    all[Math.max(0, Math.min(all.length - 1, at + by))]?.focus();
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
    const row = focusedRow();
    const page = row?.dataset.kind === "page" ? row.dataset.path! : null;
    switch (e.key) {
      case "j":
      case "k":
        step(e.key === "j" ? 1 : -1);
        return true;
      case "/":
        filtering = true;
        void tick().then(() => filterInput?.focus());
        return true;
      case "Escape":
        if (!filter) return false;
        clearFilter();
        return true;
      case "a":
        void ask({ kind: "page", label: "New Page", value: folderOf(row), target: row?.dataset.path ?? null });
        return true;
      case "A":
        void ask({ kind: "folder", label: "New folder", value: folderOf(row), target: row?.dataset.path ?? null });
        return true;
      case "r":
      case "m":
      case "d":
        if (!page) {
          ctx.report("r, m and d work on a Page: move to one first");
          return true;
        }
        if (e.key === "d") {
          confirming = page;
          void tick().then(() => confirmButton?.focus());
        } else if (e.key === "r") {
          void ask({ kind: "rename", label: "Rename", value: page.slice(page.lastIndexOf("/") + 1), target: page });
        } else {
          void ask({ kind: "move", label: "Move to", value: page, target: page });
        }
        return true;
    }
    return false;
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

  const rowClass =
    "flex w-full items-center gap-2 truncate rounded px-2 py-0.5 text-left hover:bg-chrome-hover focus:bg-chrome-hover focus:outline-none";
</script>

<div class="flex min-h-0 flex-1 flex-col" bind:this={host}>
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
          selected={ctx.current}
          {marks}
          expandAll={!!filter}
          onopen={(path) => void ctx.open(path)}
        />
      {/if}
    {:else if source === "buffers"}
      <ul class="text-sm" aria-label="Buffers">
        {#each buffers as path (path)}
          <li>
            <button
              class="{rowClass} {path === ctx.current ? 'bg-chrome-selected' : ''}"
              data-path={path}
              data-kind="page"
              onclick={() => void ctx.open(path)}
            >
              <span class="truncate">{path}</span>
              {#if path === ctx.current}<span class="ml-auto text-xs text-chrome-muted" aria-hidden="true">%</span>{/if}
            </button>
          </li>
        {:else}
          <li class="px-3 py-2 text-chrome-muted">No Pages opened in this window yet.</li>
        {/each}
      </ul>
    {:else if source === "git"}
      <ul class="text-sm" aria-label="Uncommitted Pages">
        {#if !ctx.git}
          <li class="px-3 py-2 text-chrome-muted">This Space isn't a git repository.</li>
        {:else}
          {#each gitPages as page (page.path)}
            <li>
              <button
                class="{rowClass} {page.status === 'deleted' ? 'text-chrome-muted line-through' : ''}"
                data-path={page.path}
                data-kind="page"
                onclick={() => void ctx.open(page.path)}
              >
                <span class="w-3 text-xs text-chrome-accent" title={page.status}>{STATUS_LETTER[page.status]}</span>
                <span class="truncate">{page.path}</span>
              </button>
            </li>
          {:else}
            <li class="px-3 py-2 text-chrome-muted">Nothing uncommitted on {ctx.git.branch}.</li>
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
    <div role="alertdialog" aria-label="Delete Page" class="mx-2 mb-1 rounded border border-chrome-danger p-2 text-sm">
      <p>Delete {confirming}? <span class="text-chrome-muted">y / n</span></p>
      <div class="mt-1 flex gap-2">
        <button class="rounded px-2 text-chrome-danger hover:bg-chrome-hover" bind:this={confirmButton} onclick={() => void remove()}>
          Delete
        </button>
        <button class="rounded px-2 text-chrome-muted hover:bg-chrome-hover" onclick={() => void cancelConfirm()}>Cancel</button>
      </div>
    </div>
  {/if}
</div>

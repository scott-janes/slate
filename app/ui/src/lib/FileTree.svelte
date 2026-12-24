<script lang="ts">
  // The Space's Pages as a folder tree (the sidebar's Files source).
  // Folders start closed, except the ones holding the open Page, or all of
  // them while the sidebar filters. Each row is a button carrying
  // `data-path` and `data-kind` (page or folder), which the sidebar's keys
  // act on; uncommitted Pages carry their git status letter.
  import { SvelteSet } from "svelte/reactivity";
  import type { GitPage } from "./api";
  import { buildTree, type Node } from "./tree";

  interface Props {
    pages: string[];
    /** Folders to show even while empty. */
    folders?: string[];
    selected: string | null;
    /** Uncommitted Pages' git status, by path. */
    marks?: Record<string, GitPage["status"]>;
    /** Every folder open (while filtering). */
    expandAll?: boolean;
    onopen: (path: string) => void;
  }

  let { pages, folders = [], selected, marks = {}, expandAll = false, onopen }: Props = $props();

  const tree = $derived(buildTree(pages, folders));
  const open = new SvelteSet<string>();
  const isOpen = (path: string) => expandAll || open.has(path);

  $effect(() => {
    if (!selected) return;
    const parts = selected.split("/");
    for (let i = 1; i < parts.length; i++) open.add(parts.slice(0, i).join("/"));
  });

  function toggle(path: string) {
    if (open.has(path)) open.delete(path);
    else open.add(path);
  }
</script>

{#snippet nodes(list: Node[], depth: number)}
  <ul role={depth === 0 ? "tree" : "group"} aria-label={depth === 0 ? "Pages" : undefined}>
    {#each list as node (node.path)}
      <li role="treeitem" aria-selected={node.path === selected} aria-expanded={node.kind === "folder" ? isOpen(node.path) : undefined}>
        {#if node.kind === "folder"}
          <button
            class="flex w-full items-center gap-1 truncate rounded-md px-2 py-1 text-left text-chrome-muted hover:bg-chrome-hover focus:bg-chrome-hover focus:outline-none"
            style:padding-left="{depth * 12 + 8}px"
            data-path={node.path}
            data-kind="folder"
            onclick={() => toggle(node.path)}
          >
            <span class="w-3 text-xs">{isOpen(node.path) ? "▾" : "▸"}</span>{node.name}
          </button>
          {#if isOpen(node.path)}
            {@render nodes(node.children, depth + 1)}
          {/if}
        {:else}
          <button
            class="flex w-full items-center truncate rounded-md px-2 py-1 text-left hover:bg-chrome-hover focus:bg-chrome-hover focus:outline-none {node.path === selected ? 'bg-chrome-selected' : ''}"
            style:padding-left="{depth * 12 + 24}px"
            title={node.path}
            data-path={node.path}
            data-kind="page"
            onclick={() => onopen(node.path)}
          >
            <span class="truncate">{node.name}</span>
            {#if marks[node.path]}
              <span class="ml-auto pl-2 text-xs text-chrome-accent" aria-hidden="true">{marks[node.path][0].toUpperCase()}</span>
            {/if}
          </button>
        {/if}
      </li>
    {/each}
  </ul>
{/snippet}

<nav class="text-sm">
  {#if pages.length === 0 && folders.length === 0}
    <p class="px-3 py-2 text-chrome-muted">No Pages in this Space yet.</p>
  {:else}
    {@render nodes(tree, 0)}
  {/if}
</nav>

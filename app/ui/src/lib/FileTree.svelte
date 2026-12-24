<script lang="ts">
  // The Space's Pages as a folder tree. Folders start closed, except the
  // ones holding the open Page.
  import { SvelteSet } from "svelte/reactivity";
  import { buildTree, type Node } from "./tree";

  interface Props {
    pages: string[];
    selected: string | null;
    onopen: (path: string) => void;
  }

  let { pages, selected, onopen }: Props = $props();

  const tree = $derived(buildTree(pages));
  const open = new SvelteSet<string>();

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
      <li role="treeitem" aria-selected={node.path === selected} aria-expanded={node.kind === "folder" ? open.has(node.path) : undefined}>
        {#if node.kind === "folder"}
          <button
            class="flex w-full items-center gap-1 truncate rounded px-2 py-0.5 text-left text-chrome-muted hover:bg-chrome-hover"
            style:padding-left="{depth * 12 + 8}px"
            onclick={() => toggle(node.path)}
          >
            <span class="w-3 text-xs">{open.has(node.path) ? "▾" : "▸"}</span>{node.name}
          </button>
          {#if open.has(node.path)}
            {@render nodes(node.children, depth + 1)}
          {/if}
        {:else}
          <button
            class="w-full truncate rounded px-2 py-0.5 text-left hover:bg-chrome-hover {node.path === selected ? 'bg-chrome-selected' : ''}"
            style:padding-left="{depth * 12 + 24}px"
            title={node.path}
            onclick={() => onopen(node.path)}
          >
            {node.name}
          </button>
        {/if}
      </li>
    {/each}
  </ul>
{/snippet}

<nav class="text-sm">
  {#if pages.length === 0}
    <p class="px-3 py-2 text-chrome-muted">No Pages in this Space yet.</p>
  {:else}
    {@render nodes(tree, 0)}
  {/if}
</nav>

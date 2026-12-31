<script lang="ts">
  // The Space's Pages as a folder tree (the sidebar's Files source).
  // Folders start closed, except the ones holding the open Page, or all of
  // them while the sidebar filters. Each row is a button carrying
  // `data-path` and `data-kind` (page or folder), which the sidebar's keys
  // act on; uncommitted Pages carry their git status letter and colour.
  // Rows are 24px, 14px a level with a 1px guide, each with its kind's icon.
  import { SvelteSet } from "svelte/reactivity";
  import type { GitPage } from "./api";
  import { buildTree, type Node } from "./tree";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Lock from "@lucide/svelte/icons/lock";
  import KindIcon, { kindOf } from "./KindIcon.svelte";

  interface Props {
    pages: string[];
    /** Folders to show even while empty. */
    folders?: string[];
    /** Private projects' folders, shown with a lock. */
    locked?: string[];
    selected: string | null;
    /** Uncommitted Pages' git status, by path. */
    marks?: Record<string, GitPage["status"]>;
    /** Every folder open (while filtering). */
    expandAll?: boolean;
    /** Pages an agent session wrote lately (presence), with who. */
    editing?: Record<string, string>;
    onopen: (path: string) => void;
  }

  let { pages, folders = [], locked = [], selected, marks = {}, expandAll = false, editing = {}, onopen }: Props = $props();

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

{#snippet guides(depth: number)}
  {#if depth}<span class="guides" aria-hidden="true">{#each { length: depth }, i (i)}<i></i>{/each}</span>{/if}
{/snippet}

{#snippet nodes(list: Node[], depth: number)}
  <ul role={depth === 0 ? "tree" : "group"} aria-label={depth === 0 ? "Pages" : undefined}>
    {#each list as node (node.path)}
      <li role="treeitem" aria-selected={node.path === selected} aria-expanded={node.kind === "folder" ? isOpen(node.path) : undefined}>
        {#if node.kind === "folder"}
          <button class="row tree-row" data-path={node.path} data-kind="folder" onclick={() => toggle(node.path)}>
            {@render guides(depth)}
            <span class="tree-chevron" aria-hidden="true">
              {#if isOpen(node.path)}<ChevronDown size={12} strokeWidth={1.5} />{:else}<ChevronRight size={12} strokeWidth={1.5} />{/if}
            </span>
            <KindIcon kind={isOpen(node.path) ? "folder-open" : "folder"} />
            <span class="truncate">{node.name}</span>
            {#if locked.includes(node.path)}
              <span class="row-meta" role="img" aria-label="private" title="Private: only on this computer"><Lock size={12} strokeWidth={1.5} /></span>
            {/if}
          </button>
          {#if isOpen(node.path)}
            {@render nodes(node.children, depth + 1)}
          {/if}
        {:else}
          <button
            class={["row tree-row", node.path === selected && "selected"]}
            title={node.path}
            data-path={node.path}
            data-kind="page"
            data-git={marks[node.path]}
            onclick={() => onopen(node.path)}
          >
            {@render guides(depth)}
            <span class="tree-chevron" aria-hidden="true"></span>
            <KindIcon kind={kindOf(node.path)} />
            <span class="tree-name truncate">{node.name}</span>
            {#if editing[node.path]}
              <span class="presence ml-auto" data-presence={node.path} title="{editing[node.path]} wrote to this Page lately">{editing[node.path]}</span>
            {/if}
            {#if marks[node.path]}
              <span class="row-meta tree-git font-mono" aria-hidden="true">{marks[node.path][0].toUpperCase()}</span>
            {/if}
          </button>
        {/if}
      </li>
    {/each}
  </ul>
{/snippet}

<nav>
  {#if pages.length === 0 && folders.length === 0}
    <p class="empty-state m-2">No Pages in this Space yet.</p>
  {:else}
    {@render nodes(tree, 0)}
  {/if}
</nav>

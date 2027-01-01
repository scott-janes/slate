<script lang="ts">
  // The changed files of a code review: what happened to each, its changed
  // lines, its open comments (in the accent when one holds up Approve) and its
  // viewed tick. A click goes to the file.
  import type { CodeStore } from "./codeStore.svelte";
  import { dirOf, nameOf, statusOf } from "./files";
  import Viewed from "./Viewed.svelte";

  let { code }: { code: CodeStore } = $props();
  const files = $derived(code.files);
  const viewed = $derived(files.filter((f) => code.isViewed(f)).length);

  /** "3 open comments, 1 a nit" */
  const countTitle = (open: number, nits: number) =>
    `${open} open ${open === 1 ? "comment" : "comments"}${nits ? `, ${nits} ${nits === 1 ? "a nit" : "nits"}` : ""}`;

  let list = $state<HTMLElement>();
  /** The view scrolls it to the file in hand. */
  export function follow() {
    list?.querySelector<HTMLElement>("[aria-current=true]")?.scrollIntoView?.({ block: "nearest" });
  }
</script>

<nav class="code-list" aria-label="Changed files" bind:this={list}>
  <p class="section-label px-2 pt-3 pb-1">
    {files.length}
    {files.length === 1 ? "file" : "files"}{viewed ? `, ${viewed} viewed` : ""}
  </p>
  {#each files as file, at (file.path)}
    {const { open, blocking } = $derived(code.openOn(at))}
    <div class="flex items-center gap-1">
      <Viewed {code} {file} {at} />
      <button
        class={["row min-w-0 flex-1 text-xs", at === code.file && "selected", code.isViewed(file) && "seen"]}
        aria-current={at === code.file}
        title={file.old_path ? `${file.old_path} → ${file.path}` : file.path}
        onclick={() => code.goTo(at)}
      >
        <span class="code-status" style:color={statusOf(file).color} title={statusOf(file).label}>{statusOf(file).letter}</span>
        <span class="code-name">{nameOf(file.path)}</span>
        <span class="code-dir">{dirOf(file.path).slice(0, -1)}</span>
        {#if open}
          <span class={["count flex-none text-center", blocking && "blocking"]} title={countTitle(open, open - blocking)}>{open}</span>
        {/if}
        {#if file.added || file.removed}
          <span class="code-count"><span class="text-[var(--diff-add)]">+{file.added}</span> <span class="text-[var(--diff-del)]">-{file.removed}</span></span>
        {/if}
      </button>
    </div>
  {/each}
</nav>

<style>
  .code-list {
    width: 280px;
    flex: none;
    overflow-y: auto;
    padding: 0 6px 8px;
    border-right: var(--line);
  }
  .seen .code-name {
    color: var(--chrome-muted);
  }
  .count.blocking {
    background: color-mix(in srgb, var(--chrome-accent) 18%, transparent);
    color: var(--chrome-fg);
  }
  .code-status {
    width: 12px;
    flex: none;
    text-align: center;
    font: 600 11px/16px var(--font-mono);
  }
  .code-name {
    flex: none;
    max-width: 65%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .code-dir {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--chrome-muted);
    font-size: 11px;
  }
  .code-count {
    flex: none;
    font: 11px/16px var(--font-mono);
  }
  /* Narrow (an open panel, a small window): above the diffs. */
  @container (max-width: 760px) {
    .code-list {
      width: auto;
      max-height: 168px;
      border-right: none;
      border-bottom: var(--line);
    }
  }
</style>

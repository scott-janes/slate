<script lang="ts">
  // The changed files of a code review: what happened to each, its changed
  // lines, its open comments (in the accent when one holds up Approve) and its
  // viewed tick. A click goes to the file. Read by commit: the commits, each
  // with its files once it is open. Under them check's report on the code, when
  // there is one: what it counted, and how many of its findings wait.
  import type { CodeFile } from "../../api";
  import type { CodeStore } from "./codeStore.svelte";
  import { dirOf, nameOf, openTitle, statusOf } from "./files";
  import Viewed from "./Viewed.svelte";

  interface Props {
    code: CodeStore;
    openPage: (path: string) => void;
  }
  let { code, openPage }: Props = $props();
  const files = $derived(code.files);
  const byCommit = $derived(code.commits.on);
  const parts = $derived(code.commits.parts ?? []);
  const viewed = $derived(files.filter((f) => code.isViewed(f)).length);

  const report = $derived(code.review?.check);
  const waiting = $derived(code.findings.open.length);

  let list = $state<HTMLElement>();
  /** The view scrolls it to the file in hand. */
  export function follow() {
    list?.querySelector<HTMLElement>("[aria-current=true]")?.scrollIntoView?.({ block: "nearest" });
  }
</script>

{#snippet row(file: CodeFile, at: number)}
  {const said = $derived(code.openOn(at))}
  <div class="flex items-center gap-1">
    {#if !byCommit}<Viewed {code} {file} {at} />{/if}
    <button
      class={["row min-w-0 flex-1 text-xs", at === code.file && "selected", code.isViewed(file) && "seen"]}
      aria-current={at === code.file}
      title={file.old_path ? `${file.old_path} → ${file.path}` : file.path}
      onclick={() => code.goTo(at)}
    >
      <span class="code-status" style:color={statusOf(file).color} title={statusOf(file).label}>{statusOf(file).letter}</span>
      <span class="code-name">{nameOf(file.path)}</span>
      <span class="code-dir">{dirOf(file.path).slice(0, -1)}</span>
      {#if said.open}
        <span class={["count flex-none text-center", said.blocking && "blocking"]} title={openTitle(said)}>{said.open}</span>
      {/if}
      {#if file.added || file.removed}
        <span class="code-count"><span class="text-[var(--diff-add)]">+{file.added}</span> <span class="text-[var(--diff-del)]">-{file.removed}</span></span>
      {/if}
    </button>
  </div>
{/snippet}

<div class="code-list">
  <nav class="code-listed" aria-label={byCommit ? "Commits" : "Changed files"} bind:this={list}>
    {#if byCommit}
      <p class="section-label px-2 pt-3 pb-1">{parts.length} {parts.length === 1 ? "commit" : "commits"}</p>
      {#each parts as { commit, diff, from } (commit.sha)}
        <button class="row w-full text-xs" title={commit.subject} disabled={commit.merge} onclick={() => void code.commits.goTo(commit.sha)}>
          <span class="code-sha">{commit.sha.slice(0, 7)}</span>
          <span class="truncate">{commit.subject}</span>
        </button>
        {#if diff?.files.length}
          <div class="pl-3">
            {#each diff.files as file, i (file.path)}{@render row(file, from + i)}{/each}
          </div>
        {/if}
      {/each}
    {:else}
      <p class="section-label px-2 pt-3 pb-1">
        {files.length}
        {files.length === 1 ? "file" : "files"}{viewed ? `, ${viewed} viewed` : ""}
      </p>
      {#each files as file, at (file.path)}{@render row(file, at)}{/each}
    {/if}
  </nav>
  {#if report}
    <footer class="code-check">
      <button class="btn btn-quiet btn-sm" title="Open check's report" onclick={() => openPage(report.path)}
        >{report.findings ? `check: ${report.findings.hard} hard, ${report.findings.soft} soft` : "check's report"}</button
      >
      {#if waiting}
        <button class="btn btn-quiet btn-sm" title="Go to the first finding to keep or dismiss" onclick={() => code.findings.show()}>{waiting} to decide</button>
      {/if}
    </footer>
  {/if}
</div>

<style>
  .code-list {
    display: flex;
    width: 280px;
    flex: none;
    flex-direction: column;
    border-right: var(--line);
  }
  .code-listed {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 6px 8px;
  }
  .code-check {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    justify-content: space-between;
    padding: 4px 6px;
    border-top: var(--line);
  }
  .seen .code-name {
    color: var(--chrome-muted);
  }
  .count.blocking {
    background: color-mix(in srgb, var(--chrome-accent) 18%, transparent);
    color: var(--chrome-fg);
  }
  .code-sha {
    flex: none;
    color: var(--chrome-muted);
    font: 11px/16px var(--font-mono);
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

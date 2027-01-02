<script lang="ts">
  // The changes of one file that Hunks (one) or a step of the Tour (some)
  // shows: the file's header, each change with a few lines around it, drawn as
  // in Diff (`CodeRows.svelte`), and under them what is said elsewhere on the
  // file, so that the change comes first.
  import CodeRows from "./CodeRows.svelte";
  import type { CodeStore } from "./codeStore.svelte";
  import FilePath from "./FilePath.svelte";
  import { noteOf, statusOf } from "./files";
  import type { Highlights } from "./highlight.svelte";
  import type { Group } from "./hunks.svelte";
  import Threads from "./Threads.svelte";
  import Viewed from "./Viewed.svelte";

  interface Props {
    code: CodeStore;
    highlights: Highlights;
    group: Group;
  }
  let { code, highlights, group }: Props = $props();
  const id = $props.id();

  const at = $derived(group.file);
  const file = $derived(code.files[at]);
  const only = $derived(group.hunks.length === 1 ? group.hunks[0] : null);
  const diffs = $derived(group.hunks.flatMap((h) => (h.hunk === null ? [] : [file.hunks[h.hunk]])));
  const count = (side: "old" | "new") => diffs.reduce((n, h) => n + h[side].length, 0);
  const commit = $derived(code.commits.partOf(at)?.commit ?? null);
  const box = $derived(code.boxOn(at));
  const note = $derived(noteOf(file));
</script>

<section aria-label={only?.where ?? file.path} data-hunk={group.hunks[0].key}>
  <header class="hunk-head">
    <FilePath {file} />
    {#if !only || only.line}<span class="shrink-0 font-mono text-xs text-chrome-muted">{only ? only.line : `${group.hunks.length} hunks`}</span>{/if}
    {#if file.status !== "modified"}<span class="badge">{statusOf(file).label}</span>{/if}
    {#if diffs.length}
      <span class="shrink-0 font-mono text-2xs"
        ><span class="text-[var(--diff-add)]">+{count("new")}</span> <span class="text-[var(--diff-del)]">-{count("old")}</span></span
      >
    {/if}
    {#if commit}<span class="hunk-commit truncate text-xs text-chrome-muted" title={commit.subject}><span class="font-mono">{commit.sha.slice(0, 7)}</span> {commit.subject}</span>{/if}
    <span class="flex-1"></span>
    <button class="btn btn-quiet btn-sm" title="Comment on the whole file (C)" data-action="code-review.comment-file" onclick={() => code.commentFile(at)}>Comment on the file</button>
    {#if !commit}<Viewed {code} {file} {at} label />{/if}
  </header>
  {#if box}<div class="hunk-box"><Threads {code} threads={[]} {box} /></div>{/if}
  {#if note}
    <p class="p-4 text-xs text-chrome-muted">{note}</p>
  {:else}
    {#each group.blocks as block (block.hunk)}
      <div class="hunk-block"><CodeRows {code} {file} {at} {highlights} around={block} /></div>
    {/each}
  {/if}
  {#if group.aside.length}
    <div class="hunk-aside" role="group" aria-labelledby={id}>
      <h3 class="section-label" {id}>Also on this file</h3>
      <Threads {code} threads={group.aside} box={null} />
    </div>
  {/if}
</section>

<style>
  .hunk-head {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 36px;
    padding: 0 18px;
    border-bottom: var(--line);
    background: var(--chrome-sidebar);
  }
  /* In a narrow window the commit's subject goes before the file's name. */
  .hunk-commit {
    min-width: 0;
    flex-shrink: 1000;
  }
  .hunk-box {
    border-bottom: var(--line);
  }
  .hunk-block + .hunk-block {
    margin-top: 10px;
    border-top: var(--line);
  }
  .hunk-aside {
    margin-top: 16px;
    padding: 10px 6px;
    border-top: var(--line);
  }
  .hunk-aside > h3 {
    padding: 0 12px;
  }
</style>

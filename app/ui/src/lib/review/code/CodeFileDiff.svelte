<script lang="ts">
  // One changed file in a code review: its header (sticky: the fold, the
  // path, what happened to it, the lines changed, Comment and the viewed
  // tick), what is said on the file as a whole or on lines no longer in it,
  // and its diff. A file with no text to show, or with no changed line, says
  // why instead (`noteOf`).
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import ChevronRightIcon from "@lucide/svelte/icons/chevron-right";
  import type { CodeFile } from "../../api";
  import type { CodeStore } from "./codeStore.svelte";
  import type { Highlights } from "./highlight.svelte";
  import { isLarge } from "./codeStore.svelte";
  import CodeRows from "./CodeRows.svelte";
  import FilePath from "./FilePath.svelte";
  import { noteOf, statusOf } from "./files";
  import Threads from "./Threads.svelte";
  import Viewed from "./Viewed.svelte";

  interface Props {
    code: CodeStore;
    file: CodeFile;
    /** Its place in the change. */
    at: number;
    highlights: Highlights;
  }
  let { code, file, at, highlights }: Props = $props();

  const folded = $derived(code.isFolded(file));
  const inHand = $derived(code.file === at);
  const whole = $derived(code.openedOf(file).whole);
  const said = $derived(code.saidOn(at).head);
  const box = $derived(code.boxOn(at));

  const note = $derived(noteOf(file));
</script>

<section class={["code-file", inHand && "current"]} aria-label={file.path} data-code-file={at}>
  <div class="code-file-head">
    <button class="titlebar-icon" aria-expanded={!folded} aria-label="{folded ? 'Show' : 'Fold'} {file.path}" onclick={() => code.fold(file, !folded)}>
      {#if folded}<ChevronRightIcon size={14} strokeWidth={1.5} />{:else}<ChevronDownIcon size={14} strokeWidth={1.5} />{/if}
    </button>
    <FilePath {file} />
    {#if file.status !== "modified"}<span class="badge">{statusOf(file).label}</span>{/if}
    <span class="flex-1"></span>
    {#if file.hunks.length && !folded}
      <button class="btn btn-quiet btn-sm" aria-pressed={whole} onclick={() => code.showMore(file, { whole: !whole })}>{whole ? "Only the changes" : "Whole file"}</button>
    {/if}
    {#if file.added || file.removed}
      <span class="shrink-0 font-mono text-2xs"><span class="text-[var(--diff-add)]">+{file.added}</span> <span class="text-[var(--diff-del)]">-{file.removed}</span></span>
    {/if}
    <button class="btn btn-quiet btn-sm" title="Comment on the whole file (C)" data-action="code-review.comment-file" onclick={() => code.commentFile(at)}>Comment</button>
    {#if !code.commits.on}<Viewed {code} {file} {at} label />{/if}
  </div>
  {#if said.length || box}
    <div class="code-file-said"><Threads {code} threads={said} {box} /></div>
  {/if}
  {#if note}
    <p class="code-file-note">{note}</p>
  {:else if folded}
    <p class="code-file-note">
      {code.isViewed(file) ? "Viewed" : file.status === "deleted" ? "A deleted file" : isLarge(file) ? "A large diff" : "Folded"}: {file.added + file.removed} changed lines.
      <button class="btn btn-quiet btn-sm" onclick={() => code.fold(file, false)}>Show</button>
    </p>
  {:else}
    <CodeRows {code} {file} {at} {highlights} />
  {/if}
</section>

<style>
  .code-file {
    border: var(--line);
    border-radius: 8px;
    background: var(--chrome-bg);
  }
  .code-file-head {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    padding: 0 12px 0 6px;
    border-bottom: var(--line);
    border-radius: 8px 8px 0 0;
    background: var(--chrome-sidebar);
  }
  .code-file.current .code-file-head {
    box-shadow: inset 2px 0 0 var(--modes-review);
  }
  .code-file-said {
    border-bottom: var(--line);
  }
  .code-file-note {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 40px;
    padding: 4px 14px;
    color: var(--chrome-muted);
    font-size: var(--text-xs);
  }
</style>

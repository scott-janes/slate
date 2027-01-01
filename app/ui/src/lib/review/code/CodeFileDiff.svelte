<script lang="ts">
  // One changed file in a code review: its header (sticky: the fold, the
  // path, what happened to it, the lines changed, Comment and the viewed
  // tick), what is said on the file as a whole or on lines no longer in it,
  // and its diff. A file with no text to show, or with no changed line, says
  // why instead.
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import ChevronRightIcon from "@lucide/svelte/icons/chevron-right";
  import type { CodeFile } from "../../api";
  import type { CodeStore } from "./codeStore.svelte";
  import type { Highlights } from "./highlight.svelte";
  import { isLarge } from "./codeStore.svelte";
  import CodeRows from "./CodeRows.svelte";
  import { dirOf, nameOf, statusOf } from "./files";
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

  const NO_TEXT = {
    binary: "A binary file: slate doesn't show it.",
    symlink: "A symlink: slate doesn't follow it.",
    submodule: "A submodule now at another commit.",
    "too-big": "Too big to show here.",
  } as const;

  const folded = $derived(code.isFolded(file));
  const inHand = $derived(code.file === at);
  const whole = $derived(code.openedOf(file).whole);
  const said = $derived(code.saidOn(at).head);
  const box = $derived(code.boxOn(at));

  /** Instead of a diff, when there is none. */
  const note = $derived.by(() => {
    if (file.no_text) return NO_TEXT[file.no_text];
    if (file.hunks.length) return null;
    if (file.status === "renamed") return "Renamed, with nothing in it changed.";
    if (file.status !== "modified") return "An empty file.";
    return "No line changed: only its mode or line endings.";
  });
</script>

<section class={["code-file", inHand && "current"]} aria-label={file.path} data-code-file={at}>
  <div class="code-file-head">
    <button class="titlebar-icon" aria-expanded={!folded} aria-label="{folded ? 'Show' : 'Fold'} {file.path}" onclick={() => code.fold(file, !folded)}>
      {#if folded}<ChevronRightIcon size={14} strokeWidth={1.5} />{:else}<ChevronDownIcon size={14} strokeWidth={1.5} />{/if}
    </button>
    <span class="code-file-path" title={file.path}>
      {#if file.old_path}<span class="text-chrome-muted">{`${file.old_path} → `}</span>{/if}<span class="text-chrome-muted">{dirOf(file.path)}</span
      >{nameOf(file.path)}
    </span>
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
  .code-file-path {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: 12px/16px var(--font-mono);
    color: var(--chrome-fg);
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

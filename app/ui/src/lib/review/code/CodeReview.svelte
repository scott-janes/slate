<script lang="ts">
  // A code review, in REVIEW: what a ticket's (or plan's) build changed in
  // its project's repository, from the commit before its first to its last.
  // The files on the left, their inline diffs on the right; `]c` `[c` walk
  // the hunks over every file, `]f` `[f` the files, <esc> goes back to
  // REVIEW's Pages. The state is the window's `CodeStore` (`ctx.code`).
  import { tick } from "svelte";
  import ChevronUpIcon from "@lucide/svelte/icons/chevron-up";
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import CodeIcon from "@lucide/svelte/icons/code-xml";
  import type { ModeViewProps } from "../../modes";
  import { pressFrom } from "../../press";
  import { reviewKeys } from "../keys";
  import CodeFileDiff from "./CodeFileDiff.svelte";
  import { dirOf, nameOf, statusOf } from "./files";
  import { CODE_KEYS } from "./keys";

  let { ctx }: ModeViewProps = $props();
  const code = $derived(ctx.code);
  const review = $derived(code.review);
  const files = $derived(code.files);
  const counts = $derived(files.reduce((c, f) => ({ added: c.added + f.added, removed: c.removed + f.removed }), { added: 0, removed: 0 }));
  const short = (sha: string) => sha.slice(0, 7);

  let scroller = $state<HTMLElement>();
  let list = $state<HTMLElement>();

  // Another change starts at its top; a move brings the hunk (or file) in hand into view.
  $effect(() => {
    void review;
    if (scroller) scroller.scrollTop = 0;
  });
  $effect(() => {
    const move = code.move;
    if (!move) return;
    void tick().then(() => {
      const section = scroller?.querySelector<HTMLElement>(`[data-code-file="${code.file}"]`);
      const hunk = move.to === "hunk" ? section?.querySelector<HTMLElement>("[data-current-hunk]") : null;
      if (hunk) hunk.scrollIntoView?.({ block: "center" });
      else section?.scrollIntoView?.({ block: "start" });
      list?.querySelector<HTMLElement>("[aria-current=true]")?.scrollIntoView?.({ block: "nearest" });
    });
  });

  const handle = reviewKeys(
    () => CODE_KEYS,
    (action) => {
      switch (action) {
        case "next-hunk":
          return code.moveHunk(1);
        case "prev-hunk":
          return code.moveHunk(-1);
        case "next-file":
          return code.moveFile(1);
        case "prev-file":
          return code.moveFile(-1);
        case "back":
          return code.close();
      }
    },
  );

  export function key(e: KeyboardEvent): boolean {
    return handle(e);
  }

  /** A header button: presses its key on the view, as typed. */
  const pressing = (keys: string) => (e: MouseEvent) => pressFrom(e.currentTarget as HTMLElement, keys);
</script>

<div class="code-review" role="region" aria-label="Code review">
  <header class="flex h-11 shrink-0 items-center gap-2.5 border-b border-chrome-border px-[18px] text-[13px]">
    <CodeIcon size={16} strokeWidth={1.5} class="shrink-0 text-[var(--modes-review)]" aria-hidden="true" />
    {#if review}
      <span class="truncate font-semibold text-chrome-fg" title={review.entry.path}>{review.entry.title}</span>
      <span class="shrink-0 font-mono text-xs text-chrome-muted" data-testid="code-range" title="{review.diff.base} to {review.diff.head}"
        >{short(review.diff.base)}..{short(review.diff.head)}</span
      >
      <span class="flex-1"></span>
      <span class="shrink-0 font-mono text-2xs" data-testid="code-counts"
        ><span class="text-[var(--diff-add)]">+{counts.added}</span> <span class="text-[var(--diff-del)]">-{counts.removed}</span></span
      >
      <span class="flex items-center gap-1" role="group" aria-label="Move">
        <button class="titlebar-icon" aria-label="Previous file" title="Previous file ([f)" data-action="code-review.prev-file" onclick={pressing("[f")}>‹</button>
        <button class="titlebar-icon" aria-label="Next file" title="Next file (]f)" data-action="code-review.next-file" onclick={pressing("]f")}>›</button>
        <button class="titlebar-icon" aria-label="Previous hunk" title="Previous hunk ([c)" data-action="code-review.prev-hunk" onclick={pressing("[c")}>
          <ChevronUpIcon size={14} strokeWidth={1.5} />
        </button>
        <button class="titlebar-icon" aria-label="Next hunk" title="Next hunk (]c)" data-action="code-review.next-hunk" onclick={pressing("]c")}>
          <ChevronDownIcon size={14} strokeWidth={1.5} />
        </button>
      </span>
      <button class="btn btn-secondary btn-sm" onclick={() => void ctx.openPage(review.entry.path)}>Open {review.entry.kind}</button>
    {:else}
      <span class="truncate text-chrome-muted">{code.failed ? "Code review" : "Reading the change…"}</span>
      <span class="flex-1"></span>
    {/if}
    <button class="btn btn-quiet btn-sm" data-action="code-review.back" title="Back to the changed Pages" onclick={pressing("<esc>")}>Back <kbd>&lt;esc&gt;</kbd></button>
  </header>

  {#if code.failed}
    <div class="m-auto max-w-md space-y-3 text-center">
      <p>This code review didn't open.</p>
      <button class="btn btn-secondary" onclick={() => code.selected && void code.open(code.selected)}>Try again</button>
    </div>
  {:else if review && !files.length}
    <p class="m-auto text-chrome-muted">Nothing changed between these commits.</p>
  {:else if review}
    <div class="code-panes">
      <nav class="code-list" aria-label="Changed files" bind:this={list}>
        <p class="section-label px-2 pt-3 pb-1">{files.length} {files.length === 1 ? "file" : "files"}</p>
        {#each files as file, at (file.path)}
          <button
            class={["row text-xs", at === code.file && "selected"]}
            aria-current={at === code.file}
            title={file.old_path ? `${file.old_path} → ${file.path}` : file.path}
            onclick={() => code.goTo(at)}
          >
            <span class="code-status" style:color={statusOf(file).color} title={statusOf(file).label}>{statusOf(file).letter}</span>
            <span class="code-name">{nameOf(file.path)}</span>
            <span class="code-dir">{dirOf(file.path).slice(0, -1)}</span>
            {#if file.added || file.removed}
              <span class="code-count"><span class="text-[var(--diff-add)]">+{file.added}</span> <span class="text-[var(--diff-del)]">-{file.removed}</span></span>
            {/if}
          </button>
        {/each}
      </nav>
      <div class="code-files" data-testid="code-files" bind:this={scroller}>
        {#each files as file, at (`${review.diff.base}..${review.diff.head}:${file.path}`)}
          <CodeFileDiff {code} {file} {at} />
        {/each}
      </div>
    </div>
  {/if}
</div>

<style>
  .code-review {
    container-type: inline-size;
    display: flex;
    flex: 1;
    min-height: 0;
    flex-direction: column;
  }
  .code-panes {
    display: flex;
    flex: 1;
    min-height: 0;
  }
  .code-list {
    width: 260px;
    flex: none;
    overflow-y: auto;
    padding: 0 6px 8px;
    border-right: var(--line);
  }
  .code-files {
    position: relative;
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    padding: 0 14px 14px;
  }
  .code-files > :global(*) {
    margin-top: 14px;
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
  /* Narrow (an open panel, a small window): the files above their diffs. */
  @container (max-width: 760px) {
    .code-panes {
      flex-direction: column;
    }
    .code-list {
      width: auto;
      max-height: 168px;
      border-right: none;
      border-bottom: var(--line);
    }
  }
</style>

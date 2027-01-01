<script lang="ts">
  // A code review, in REVIEW: what a ticket's (or plan's) build changed in
  // its project's repository, from the commit before its first to its last, or
  // after a round only what is new since (`gw` goes from one to the other).
  // The files on the left, their diffs on the right (inline, or side by side
  // with `SPC g d`), with what has
  // been said about them: under a line, in a file's header, or above the
  // files. `]c` `[c` walk the hunks over every file, `]f` `[f` the files, `j`
  // `k` the lines; `c` comments on the line in hand, `C` on its file, `v`
  // ticks it as viewed; `gA` approves it all (`Approve.svelte` asks first when
  // comments are open), `gR` sends it back to its agent; <esc> goes back to REVIEW's Pages. The state is the
  // window's `CodeStore` (`ctx.code`).
  import { tick, untrack } from "svelte";
  import ChevronUpIcon from "@lucide/svelte/icons/chevron-up";
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import Columns2Icon from "@lucide/svelte/icons/columns-2";
  import CodeIcon from "@lucide/svelte/icons/code-xml";
  import type { ModeViewProps } from "../../modes";
  import { pressFrom } from "../../press";
  import { reviewKeys } from "../keys";
  import Approve from "./Approve.svelte";
  import CodeFileDiff from "./CodeFileDiff.svelte";
  import FileList from "./FileList.svelte";
  import RequestChanges from "./RequestChanges.svelte";
  import { Highlights } from "./highlight.svelte";
  import { CODE_KEYS, LINE_ARROWS } from "./keys";
  import Threads from "./Threads.svelte";

  let { ctx }: ModeViewProps = $props();
  const code = $derived(ctx.code);
  const review = $derived(code.review);
  const files = $derived(code.files);
  const counts = $derived(files.reduce((c, f) => ({ added: c.added + f.added, removed: c.removed + f.removed }), { added: 0, removed: 0 }));
  const asking = $derived(code.approval.asking);
  /** The height (px) of a file's header, which stays over its lines. */
  const HEAD = 36;
  const short = (sha: string) => sha.slice(0, 7);

  let host = $state<HTMLElement>();
  let scroller = $state<HTMLElement>();
  let list = $state<FileList>();

  /** On the whole change, or on a file that isn't in it. */
  const said = $derived(code.saidOn(null).head);
  const box = $derived(code.boxOn(null));

  /** The colours of its code, while it is open. */
  const highlights = $derived.by(() => {
    void code.selected;
    return new Highlights();
  });
  $effect(() => {
    const open = highlights;
    return () => open.stop();
  });

  /** `gw`: the other range, staying at the file in hand, or at the one on screen once that was scrolled away. */
  function otherRange() {
    const view = scroller?.getBoundingClientRect();
    const sections = [...(scroller?.querySelectorAll<HTMLElement>("[data-code-file]") ?? [])];
    const onScreen = (section: HTMLElement) => {
      const { top, bottom } = section.getBoundingClientRect();
      return !view || (bottom >= view.top && top <= view.bottom);
    };
    const seen = sections.filter(onScreen).map((s) => Number(s.dataset.codeFile));
    code.round.toggle(seen.includes(code.file) ? code.file : seen[0]);
  }

  // Another change starts at its top; a move brings the hunk, line or file in hand into view.
  $effect(() => {
    void review;
    if (scroller) scroller.scrollTop = 0;
  });
  $effect(() => {
    const move = code.move;
    if (!move) return;
    void tick().then(() => {
      if (move.to === "top") return void scroller?.scrollTo?.({ top: 0 });
      const section = scroller?.querySelector<HTMLElement>(`[data-code-file="${code.file}"]`);
      const row = move.to === "file" ? null : section?.querySelector<HTMLElement>("[data-in-hand]");
      if (row) row.scrollIntoView?.({ block: move.to === "hunk" ? "center" : "nearest" });
      else section?.scrollIntoView?.({ block: "start" });
      list?.follow();
    });
  });

  // The layouts differ in height: the line in hand, or the first one on screen when that was scrolled away, stays where it is.
  let stays: { file: number; row: number; top: number } | null = null;
  $effect.pre(() => {
    void code.split;
    untrack(() => {
      stays = onScreenLine();
      code.kept = stays;
    });
  });
  $effect(() => {
    void code.split;
    if (!stays || !scroller) return;
    const line = scroller.querySelector<HTMLElement>(`[data-code-file="${stays.file}"] [data-row="${stays.row}"]`);
    if (line) scroller.scrollTop += line.getBoundingClientRect().top - stays.top;
  });
  function onScreenLine(): typeof stays {
    const view = scroller?.getBoundingClientRect();
    if (!scroller || !view) return null;
    const top = (line: HTMLElement) => line.getBoundingClientRect().top;
    const shows = (line: HTMLElement) => top(line) >= view.top + HEAD && top(line) < view.bottom;
    const inHand = scroller.querySelector<HTMLElement>("[data-in-hand]");
    const line = inHand && shows(inHand) ? inHand : [...scroller.querySelectorAll<HTMLElement>("[data-row]")].find(shows);
    const file = line?.closest<HTMLElement>("[data-code-file]")?.dataset.codeFile;
    return line ? { file: Number(file), row: Number(line.dataset.row), top: top(line) } : null;
  }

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
        case "next-line":
          return code.moveLine(1);
        case "prev-line":
          return code.moveLine(-1);
        case "comment":
          return code.comment();
        case "comment-file":
          return code.commentFile();
        case "viewed":
          return void code.toggleViewed();
        case "range":
          return otherRange();
        case "approve":
          return void code.approval.start();
        case "request-changes":
          return code.changes.start();
        case "back":
          return code.close();
      }
    },
  );

  export function key(e: KeyboardEvent): boolean {
    const by = LINE_ARROWS[e.key];
    if (!by || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return handle(e);
    code.moveLine(by);
    return true;
  }

  const toPane = () => host?.closest<HTMLElement>("[data-pane]")?.focus({ preventScroll: true });

  /** A header button: presses its key on the view, as typed. */
  const pressing = (keys: string) => (e: MouseEvent) => pressFrom(e.currentTarget as HTMLElement, keys);
</script>

<div class="code-review" role="region" aria-label="Code review" bind:this={host}>
  <header class="flex h-11 shrink-0 items-center gap-2.5 border-b border-chrome-border px-[18px] text-[13px]">
    <CodeIcon size={16} strokeWidth={1.5} class="shrink-0 text-[var(--modes-review)]" aria-hidden="true" />
    {#if review}
      <span class="truncate font-semibold text-chrome-fg" title={review.entry.path}>{review.entry.title}</span>
      {#if code.round.passed}
        {const onlyNew = $derived(code.round.onlyNew)}
        <span class="segmented shrink-0" role="group" aria-label="What is shown">
          <button
            aria-pressed={onlyNew}
            data-action="code-review.range"
            title="Only what changed since you last sent this back (gw)"
            onclick={onlyNew ? undefined : pressing("gw")}>Since my last review</button
          >
          <button aria-pressed={!onlyNew} data-action="code-review.range" title="Everything this {review.entry.kind} changed (gw)" onclick={onlyNew ? pressing("gw") : undefined}>Whole</button>
        </span>
      {/if}
      <span class={["shrink-0 font-mono text-xs text-chrome-muted", code.round.passed && "code-range"]} data-testid="code-range" title="{review.diff.base} to {review.diff.head}"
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
      <button
        class="titlebar-icon"
        aria-label="Side by side"
        aria-pressed={code.split}
        title="{code.split ? 'Inline' : 'Side by side'} (SPC g d)"
        data-action="diff-inline"
        onclick={() => ctx.run?.("diff-inline")}><Columns2Icon size={14} strokeWidth={1.5} /></button
      >
      <button class="btn btn-secondary btn-sm" title="Comment on the whole change" onclick={() => code.commentChange()}>Comment</button>
      <button class="btn btn-secondary btn-sm" onclick={() => void ctx.openPage(review.entry.path)}>Open {review.entry.kind}</button>
      <button
        class="btn btn-secondary btn-sm"
        data-action="code-review.request-changes"
        title="Send your open comments to the agent that built this (gR)"
        disabled={!!code.leaving}
        onclick={pressing("gR")}>Request changes{code.forAgent.length ? ` (${code.forAgent.length})` : ""} <kbd>gR</kbd></button
      >
      <button
        class="btn btn-primary btn-sm"
        data-action="code-review.approve"
        title="Move this {review.entry.kind} to Done (gA)"
        disabled={!!code.leaving}
        onclick={pressing("gA")}>Approve <kbd>gA</kbd></button
      >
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
  {:else if review}
    <div class="code-panes">
      {#if files.length}<FileList {code} bind:this={list} />{/if}
      <div class="code-files" data-testid="code-files" bind:this={scroller}>
        {#if code.round.lost}
          <p class="text-chrome-muted">
            The commit you last reviewed (<span class="font-mono">{short(code.round.lost)}</span>) isn't in the repo on this computer, so this is the whole change.
          </p>
        {/if}
        {#if said.length || box}
          <section class="code-change" aria-label="On the whole change"><Threads {code} threads={said} {box} /></section>
        {/if}
        {#each files as file, at (`${review.diff.base}..${review.diff.head}:${file.path}`)}
          <CodeFileDiff {code} {file} {at} {highlights} />
        {:else}
          <div class="space-y-3 py-8 text-center text-chrome-muted">
            {#if code.round.onlyNew}
              <p>Nothing in the files has changed since your last review.</p>
              <button class="btn btn-secondary" onclick={pressing("gw")}>Show the whole change</button>
            {:else}
              <p>Nothing changed between these commits.</p>
            {/if}
          </div>
        {/each}
      </div>
    </div>
  {/if}
</div>
{#if asking}
  <Approve {code} comments={asking} onclose={toPane} />
{:else if code.changes.asking}
  <RequestChanges {code} onclose={toPane} />
{/if}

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
  /* With the toggle beside it the header is full: its title has the room. */
  @container (max-width: 1240px) {
    .code-range {
      display: none;
    }
  }
  /* Narrow (an open panel, a small window): the files above their diffs. */
  @container (max-width: 760px) {
    .code-panes {
      flex-direction: column;
    }
  }
</style>

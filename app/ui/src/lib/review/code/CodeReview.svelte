<script lang="ts">
  // A code review, in REVIEW: what a ticket's (or plan's) build changed in
  // its project's repository, from the commit before its first to its last, or
  // after a round only what is new since (`gw` goes from one to the other).
  // The files on the left, their diffs on the right (inline, or side by side
  // with `SPC g d`), or the commits, each with its files (`gc`,
  // `CommitList.svelte`), with what has been said about them: under a line, in
  // a file's header, or above the files. `]c` `[c` walk the hunks over every
  // file, `]f` `[f` the files, `j` `k` the lines; `c` comments on the line in
  // hand, `C` on its file, `v` ticks it as viewed, `gk` `gx` keep and dismiss a
  // finding of check's; `gd` (or a cmd-click) opens the file the symbol in hand
  // is defined in, over all this (`FileView.svelte`), where <esc> comes back;
  // `gA` approves it all (`Approve.svelte` asks first when comments are open),
  // `gR` sends it back to its agent; <esc> goes back to REVIEW's Pages. All that
  // is its Diff style; `SPC g v`, `1`, `2` and `3` go to Hunks
  // (`HunksView.svelte`) and Tour (`TourView.svelte`) and back, at the same
  // hunk. The state is the window's `CodeStore` (`ctx.code`).
  import { tick, untrack } from "svelte";
  import ChevronUpIcon from "@lucide/svelte/icons/chevron-up";
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import Columns2Icon from "@lucide/svelte/icons/columns-2";
  import CodeIcon from "@lucide/svelte/icons/code-xml";
  import type { ModeViewProps } from "../../modes";
  import { pressing } from "../../press";
  import { reviewKeys } from "../keys";
  import Approve from "./Approve.svelte";
  import CodeFileDiff from "./CodeFileDiff.svelte";
  import CommitList from "./CommitList.svelte";
  import FileList from "./FileList.svelte";
  import FileView from "./FileView.svelte";
  import HoverTip from "./HoverTip.svelte";
  import EndButtons from "./EndButtons.svelte";
  import HunksView from "./HunksView.svelte";
  import RequestChanges from "./RequestChanges.svelte";
  import { Highlights } from "./highlight.svelte";
  import { CODE_KEYS, FILE_KEYS, FILE_SCROLL, HUNKS_KEYS, IN_TOUR, LINE_ARROWS } from "./keys";
  import { STYLES } from "./styles.svelte";
  import Threads from "./Threads.svelte";
  import TourView from "./TourView.svelte";

  let { ctx }: ModeViewProps = $props();
  const code = $derived(ctx.code);
  const review = $derived(code.review);
  const files = $derived(code.files);
  const counts = $derived((review?.diff.files ?? []).reduce((c, f) => ({ added: c.added + f.added, removed: c.removed + f.removed }), { added: 0, removed: 0 }));
  /** The files gone to from a symbol, over the review. */
  const opened = $derived(code.definitions.views);
  const under = $derived(opened.length ? "hidden" : undefined);
  const asking = $derived(code.approval.asking);
  /** The height (px) of a file's header, which stays over its lines. */
  const HEAD = 36;
  const short = (sha: string) => sha.slice(0, 7);

  let host = $state<HTMLElement>();
  let scroller = $state<HTMLElement>();
  let list = $state<FileList>();
  let views = $state<(FileView | undefined)[]>([]);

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
    return () => {
      open.stop();
      code.hovers.hide();
    };
  });

  /** The file in hand, or the one on screen once that was scrolled away: where `gw` and `gc` stay. */
  function fileOnScreen(): number | undefined {
    const view = scroller?.getBoundingClientRect();
    const sections = [...(scroller?.querySelectorAll<HTMLElement>("[data-code-file]") ?? [])];
    const onScreen = (section: HTMLElement) => {
      const { top, bottom } = section.getBoundingClientRect();
      return !view || (bottom >= view.top && top <= view.bottom);
    };
    const seen = sections.filter(onScreen).map((s) => Number(s.dataset.codeFile));
    return seen.includes(code.file) ? code.file : seen[0];
  }

  const diff = $derived(review?.diff);
  // Another change starts at its top; a move brings the hunk, line or file in hand into view.
  $effect(() => {
    void diff;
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
    () => (opened.length ? FILE_KEYS : code.styles.tour ? IN_TOUR : code.styles.hunks ? [...CODE_KEYS, ...HUNKS_KEYS] : CODE_KEYS),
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
          return code.hunks.idle ? undefined : code.comment();
        case "comment-file":
          return code.hunks.idle ? undefined : code.commentFile();
        case "viewed":
          return code.hunks.idle ? undefined : void code.toggleViewed();
        case "keep":
          return code.findings.decideInHand(true);
        case "dismiss":
          return code.findings.decideInHand(false);
        case "range":
          return code.round.toggle(fileOnScreen());
        case "by-commit":
          return code.commits.toggle(fileOnScreen());
        case "definition":
          return void code.definitions.go();
        case "approve":
          return void code.approval.start();
        case "request-changes":
          return code.changes.start();
        case "style-diff":
          return code.styles.choose("diff");
        case "style-hunks":
          return code.styles.choose("hunks");
        case "style-tour":
          return code.styles.choose("tour");
        case "next-step":
          return code.tour.step(1);
        case "prev-step":
          return code.tour.step(-1);
        case "fine":
          return code.hunks.judge("fine");
        case "skip":
          return code.hunks.judge("skipped");
        case "nit":
          return code.hunks.idle ? undefined : code.comment(true);
        case "undo":
          return code.hunks.undo();
        case "more-context":
          return code.hunks.expand();
        case "in-diff":
          return code.hunks.done ? undefined : code.styles.show("diff");
        case "back":
          return opened.length ? code.definitions.back() : code.close();
      }
    },
  );

  export function key(e: KeyboardEvent): boolean {
    if (e.key === "Escape" && code.hovers.tip) {
      code.hovers.hide();
      return true;
    }
    if (e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return handle(e);
    const by = LINE_ARROWS[e.key];
    const file = opened.length ? views[opened.length - 1] : null;
    if (file && (by || e.key in FILE_SCROLL)) file.scroll(by ?? FILE_SCROLL[e.key]);
    else if (by) code.moveLine(by);
    else return handle(e);
    return true;
  }

  const toPane = () => host?.closest<HTMLElement>("[data-pane]")?.focus({ preventScroll: true });

  // A file opened or closed over the review, and what had the focus is unseen or gone: the keys go on working.
  $effect(() => {
    void opened;
    const on = document.activeElement;
    if (!on || on === document.body || host?.contains(on)) toPane();
  });
</script>

<div class="code-review" role="region" aria-label="Code review" bind:this={host}>
  <!-- Under an opened file the review stays as it is, only unseen: where it is scrolled to, what is typed. -->
  <header class="code-head" style:visibility={under}>
    <div class="code-bar">
      <CodeIcon size={16} strokeWidth={1.5} class="shrink-0 text-[var(--modes-review)]" aria-hidden="true" />
      {#if review}
        <span class="code-title" title={review.entry.path}>{review.entry.title}</span>
        <span class="code-range" data-testid="code-range" title="{review.diff.base} to {review.diff.head}">{short(review.diff.base)}..{short(review.diff.head)}</span>
        <span class="shrink-0 font-mono text-2xs" data-testid="code-counts"
          ><span class="text-[var(--diff-add)]">+{counts.added}</span> <span class="text-[var(--diff-del)]">-{counts.removed}</span></span
        >
        <span class="flex-1"></span>
        <button class="btn btn-secondary btn-sm" onclick={() => void ctx.openPage(review.entry.path)}>Open {review.entry.kind}</button>
        <EndButtons {code} />
      {:else}
        <span class="truncate text-chrome-muted">{code.failed ? "Code review" : "Reading the change…"}</span>
        <span class="flex-1"></span>
      {/if}
      <button class="btn btn-quiet btn-sm" data-action="code-review.back" title="Back to the changed Pages (<esc>)" onclick={pressing("<esc>")}>Back <kbd>&lt;esc&gt;</kbd></button>
    </div>
    {#if review}
      <div class="code-bar code-tools" role="toolbar" aria-label="How it is shown">
        <span class="segmented" role="group" aria-label="Style">
          {#each STYLES as style, i (style.id)}
            {const on = $derived(style.id === code.styles.on)}
            <span title="{style.title} ({i + 1}, or SPC g v for the next)"
              ><button aria-pressed={on} data-action="review-style code-review.style-{style.id}" onclick={on ? undefined : pressing(`${i + 1}`)}>{style.label}</button></span
            >
          {/each}
        </span>
        {#if code.round.passed}
          {const onlyNew = $derived(code.round.onlyNew)}
          <span class="segmented" role="group" aria-label="What is shown">
            <button
              aria-pressed={onlyNew}
              data-action="code-review.range"
              title="Only what changed since you last sent this back (gw)"
              onclick={onlyNew ? undefined : pressing("gw")}>Since my last review</button
            >
            <button aria-pressed={!onlyNew} data-action="code-review.range" title="Everything this {review.entry.kind} changed (gw)" onclick={onlyNew ? pressing("gw") : undefined}>Whole</button>
          </span>
        {/if}
        {const byCommit = $derived(code.commits.on)}
        <span class="segmented" role="group" aria-label="Split by" title={code.styles.tour ? "The Tour is about the whole change. By commit is in Diff and Hunks" : undefined}>
          <button aria-pressed={!byCommit} data-action="code-review.by-commit" title="Each file, with all that changed in it (gc)" onclick={byCommit ? pressing("gc") : undefined}>By file</button>
          <button aria-pressed={byCommit} disabled={code.styles.tour} data-action="code-review.by-commit" title="Each commit, with the files it changed (gc)" onclick={byCommit ? undefined : pressing("gc")}>By commit</button>
        </span>
        {#if code.writer.writing && !code.styles.tour}<span class="text-2xs text-chrome-muted" role="status">The tour is being written</span>{/if}
        {#if code.hovers.noCheckout}
          <span class="text-2xs text-chrome-muted" title="Hover and go to definition ask a language server, which needs a checkout at the last commit of this change: the repo's folder, the ticket's worktree, or one slate makes"
            >No checkout at <span class="font-mono">{code.hovers.noCheckout}</span>: no hover</span
          >
        {/if}
        <span class="flex-1"></span>
        <button class="btn btn-quiet btn-sm" title="Comment on the whole change" onclick={() => code.commentChange()}>Comment</button>
        <button
          class="titlebar-icon"
          aria-label="Side by side"
          aria-pressed={code.split}
          title="{code.split ? 'Inline' : 'Side by side'} (SPC g d)"
          data-action="diff-inline"
          onclick={() => ctx.run?.("diff-inline")}><Columns2Icon size={14} strokeWidth={1.5} /></button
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
      </div>
    {/if}
  </header>

  {#if code.failed}
    <div class="m-auto max-w-md space-y-3 text-center">
      <p>This code review didn't open.</p>
      <button class="btn btn-secondary" onclick={() => code.selected && void code.open(code.selected)}>Try again</button>
    </div>
  {:else if review}
    {#snippet lost()}
      {#if code.round.lost}
        <p class="text-chrome-muted">
          The commit you last reviewed (<span class="font-mono">{short(code.round.lost)}</span>) isn't in the repo on this computer, so this is the whole change.
        </p>
      {/if}
    {/snippet}
    {#snippet onChange()}
      {#if said.length || box}
        <section class="code-change" aria-label={code.commits.on ? "On the whole change, or in no commit" : "On the whole change"}><Threads {code} threads={said} {box} /></section>
      {/if}
    {/snippet}
    {#snippet nothing()}
      <div class="space-y-3 py-8 text-center text-chrome-muted">
        {#if code.commits.on && code.commits.failed}
          <p class="text-chrome-fg">The commits couldn't be read.</p>
          <button class="btn btn-secondary" onclick={() => void code.commits.read()}>Try again</button>
        {:else if code.commits.on && (!code.commits.parts || code.commits.reads)}
          <p>Reading the commits…</p>
        {:else if code.commits.on}
          <p>No commits with changed files are open here. By file shows all that changed.</p>
        {:else if code.round.onlyNew}
          <p>Nothing in the files has changed since your last review.</p>
          <button class="btn btn-secondary" onclick={pressing("gw")}>Show the whole change</button>
        {:else}
          <p>Nothing changed between these commits.</p>
        {/if}
      </div>
    {/snippet}
    <div class={["code-panes", !code.styles.diff && "one"]} style:visibility={under}>
      {#if code.styles.hunks}
        <HunksView {code} {highlights} openPage={(path) => void ctx.openPage(path)} {lost} {onChange} {nothing} />
      {:else if code.styles.tour}
        <TourView {code} {highlights} openPage={(path) => void ctx.openPage(path)} {lost} {onChange} {nothing} />
      {:else}
        {#if files.length || (code.commits.on && code.commits.parts)}<FileList {code} openPage={(path) => void ctx.openPage(path)} bind:this={list} />{/if}
        <div class="code-files" data-testid="code-files" bind:this={scroller} onscrollcapture={() => code.hovers.hide()}>
          {@render lost()}
          {@render onChange()}
          {#if code.commits.on && code.commits.parts}
            <CommitList {code} {highlights} />
          {:else}
            {#each files as file, at (`${review.diff.base}..${review.diff.head}:${file.path}`)}
              <CodeFileDiff {code} {file} {at} {highlights} />
            {:else}
              {@render nothing()}
            {/each}
          {/if}
        </div>
      {/if}
    </div>
  {/if}
  {#if review}
    {#each opened as file, i (file)}
      {const top = $derived(i === opened.length - 1)}
      <FileView {code} {file} head={review.diff.head} {highlights} hidden={!top} bind:this={views[i]} />
    {/each}
  {/if}
</div>
{#if code.hovers.tip}
  <HoverTip hovers={code.hovers} tip={code.hovers.tip} {highlights} ondefinition={() => void code.definitions.go()} />
{/if}
{#if asking}
  <Approve {code} comments={asking} onclose={toPane} />
{:else if code.changes.asking}
  <RequestChanges {code} onclose={toPane} />
{/if}

<style>
  .code-review {
    container-type: inline-size;
    position: relative;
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
  .code-panes.one {
    flex-direction: column;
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
  .code-head {
    flex: none;
    border-bottom: var(--line);
  }
  /* What doesn't fit goes on to a line of its own, so nothing is cut off. */
  .code-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    min-height: 44px;
    padding: 6px 18px;
    font-size: 13px;
  }
  .code-bar > :global(*) {
    flex-shrink: 0;
  }
  .code-tools {
    min-height: 32px;
    padding-top: 0;
  }
  /* As wide as it is, or cut short before a button has to move. */
  .code-title {
    flex: 1000 1 160px;
    min-width: 0;
    max-width: max-content;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--chrome-fg);
    font-weight: 600;
  }
  .code-range {
    color: var(--chrome-muted);
    font: var(--text-xs) var(--font-mono);
  }
  /* Less room: the title has it, and the keys are in the buttons' tips. */
  @container (max-width: 1000px) {
    .code-range,
    .code-bar kbd {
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

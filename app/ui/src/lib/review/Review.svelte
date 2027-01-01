<script lang="ts">
  // REVIEW (SPC 3): what changed outside slate, hunk by hunk, gitsigns
  // style. The Page under review (chosen in the sidebar's Changed list, or
  // the newest pending one) diffed against what you last reviewed: side by
  // side by default (old left, new right, changed words highlighted),
  // inline with SPC g d. `]c` `[c` walk hunks (the one in hand carries a
  // small float of its keys), `ga` accepts it, `gr` reverts it (written
  // back through slate-core as your change), `gA` accepts the file, `]g`
  // `[g` the next or previous Page. The Page's git History is underneath:
  // a click shows that commit's change, `R` restores it as a new commit,
  // <esc> comes back. Conflict Compare (the banner's `gd`) shows the open
  // Page's disk text against your edits here, with Reload `gR` and Keep `gK`;
  // <esc> goes back to WRITE. A Space that isn't a git repository is offered
  // `git init`. The state is the window's `ReviewStore` (`ctx.review`),
  // read again whenever slate commits or a Page changes outside slate. A
  // code review (`ctx.code`) opened from the sidebar or a card takes the
  // Pages' place until <esc> (`code/CodeReview.svelte`).
  import KeyHints from "../KeyHints.svelte";
  import ContextMenu from "../ContextMenu.svelte";
  import { type MenuItem, scopedItem } from "../actions";
  import { pressFrom } from "../press";
  import ChevronUpIcon from "@lucide/svelte/icons/chevron-up";
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import FileDiffIcon from "@lucide/svelte/icons/file-diff";
  import HistoryIcon from "@lucide/svelte/icons/history";
  import { onMount, tick } from "svelte";
  import { api } from "../api";
  import type { ModeViewProps } from "../modes";
  import { loadCodeReview } from "../views";
  import { when } from "../time";
  import CopyPrompt from "./code/CopyPrompt.svelte";
  import { HUNK_KEYS, VIEW_KEYS, hintsOf, reviewKeys } from "./keys";
  import { inlineRows, sideBySide } from "./rows";

  let { ctx }: ModeViewProps = $props();
  const review = $derived(ctx.review);

  /** Line height of the diff rows (px), for placing the hunk float. */
  const LINE = 22;

  onMount(() => {
    void review.load();
    void ctx.code.load();
    const stops = [
      api.onHistory((space) => {
        if (space === ctx.space) void review.load();
      }),
      api.onPageChanges((batch) => {
        if (batch.space === ctx.space) void review.load();
      }),
      api.onSpaceChanges((batch) => {
        if (batch.space === ctx.space) void ctx.code.load();
      }),
    ];
    return () => {
      // The view is going away: nothing to do if stopping fails.
      for (const stop of stops) stop.then((s) => s()).catch(() => {});
    };
  });

  /** Conflict Compare, else a commit shown from History, else the review's diff. */
  const shown = $derived.by(() => {
    if (review.comparing) {
      const c = review.comparing;
      return { base: c.disk, current: c.mine, hunks: c.hunks, left: "disk", right: "your edits" };
    }
    if (review.showing) {
      const d = review.showing.diff;
      return { base: d.before, current: d.after, hunks: d.hunks, left: `${d.commit.short}^`, right: d.commit.short };
    }
    const d = review.diff;
    if (!d) return null;
    return { base: d.base, current: d.current, hunks: d.hunks, left: d.base_label, right: "working tree" };
  });
  /** A commit or Conflict Compare is shown: the review's hunk keys don't apply. */
  const aside = $derived(!!review.showing || !!review.comparing);
  /** A code review is open, with nothing over it. */
  const codeShown = $derived(!!ctx.code.selected && !aside);
  let codeView = $state<{ key(e: KeyboardEvent): boolean }>();
  const rows = $derived(shown ? sideBySide(shown.base, shown.current, shown.hunks) : []);
  const inline = $derived(shown ? inlineRows(shown.base, shown.current, shown.hunks) : []);
  const hunks = $derived(shown?.hunks.length ?? 0);
  const entry = $derived(review.diff?.entry ?? null);
  const counts = $derived(
    (shown?.hunks ?? []).reduce((c, h) => ({ added: c.added + h.new.length, removed: c.removed + h.old.length }), { added: 0, removed: 0 }),
  );
  const name = (path: string) => path.slice(path.lastIndexOf("/") + 1);
  /** `2m ago`, `3h ago`, else the day (`Tue`) or date. */
  const age = (t: number) => {
    const w = when(t);
    return /\d[mh]$/.test(w) ? `${w} ago` : w;
  };
  const byline = (by: string, who: string) => (by === "claude" ? "Claude via MCP" : by === "you" ? "you" : who);

  /** The last row (0-based) of the hunk in hand, for the float under it. */
  const floatRow = $derived.by(() => {
    const list = review.inline ? inline : rows;
    let last = -1;
    list.forEach((r, i) => {
      if (r.hunk === review.hunk) last = i;
    });
    return last;
  });

  let scroller = $state<HTMLElement>();

  // Keep the hunk in hand in view.
  $effect(() => {
    void review.hunk;
    void review.selected;
    void review.inline;
    void tick().then(() => {
      const el = scroller?.querySelector<HTMLElement>("[data-current-hunk]");
      if (el && typeof el.scrollIntoView === "function") el.scrollIntoView({ block: "center" });
    });
  });

  const handle = reviewKeys(
    () => VIEW_KEYS,
    (action) => {
      switch (action) {
        case "next-hunk":
          return review.moveHunk(1);
        case "prev-hunk":
          return review.moveHunk(-1);
        case "accept-hunk":
          if (aside) return false;
          void review.accept(review.hunk);
          return;
        case "revert-hunk":
          if (aside) return false;
          void review.revert(review.hunk);
          return;
        case "accept-file":
          if (aside) return false;
          void review.accept(null);
          return;
        case "next-file":
          void review.moveFile(1);
          return;
        case "prev-file":
          void review.moveFile(-1);
          return;
        case "restore":
          if (!review.showing) return false;
          void review.restore(review.showing.diff.commit.hash);
          return;
        case "back":
          return review.back();
        case "mark-done":
          if (aside || !review.ticketInReview) return false;
          void review.markTicket({ done: true }, "done");
          return;
        case "conflict-reload":
          if (!review.comparing) return false;
          review.chooseInConflict("reload");
          return;
        case "conflict-keep":
          if (!review.comparing) return false;
          review.chooseInConflict("keep");
          return;
      }
      return false;
    },
  );

  export function key(e: KeyboardEvent): boolean {
    return codeShown ? (codeView?.key(e) ?? false) : handle(e);
  }

  const marker = { same: " ", del: "-", add: "+" } as const;

  let region = $state<HTMLElement>();
  /** The hunk menu (a right-click on a changed line): that hunk is taken in hand first. */
  let menu = $state<{ x: number; y: number } | null>(null);

  function hunkMenu(e: MouseEvent) {
    const at = (e.target as HTMLElement | null)?.closest<HTMLElement>("[data-hunk]");
    if (!at || aside || !hunks) return;
    e.preventDefault();
    review.hunk = Number(at.dataset.hunk);
    menu = { x: e.clientX, y: e.clientY };
  }

  /** The hunk menu's items: REVIEW's keys, pressed on the view as typed. */
  const hunkItems = (): MenuItem[] =>
    ["review.accept-hunk", "review.revert-hunk", "review.accept-file", "review.next-hunk", "review.prev-hunk"].map((id, i) =>
      scopedItem(id, () => region ?? null, {
        label: { 0: "Accept hunk", 1: "Revert hunk", 2: "Accept file", 3: "Next hunk", 4: "Previous hunk" }[i],
        separator: i === 3,
      }),
    );

  /** A header button: presses its key on the view, as typed. */
  const pressing = (keys: string) => (e: MouseEvent) => pressFrom(e.currentTarget as HTMLElement, keys);
</script>

<div class="review flex min-h-0 flex-1 flex-col" role="region" aria-label="Review" bind:this={region}>
  {#if codeShown}
    {#await loadCodeReview() then CodeReview}
      <CodeReview bind:this={codeView} {ctx} />
    {:catch}
      <p class="m-auto text-chrome-muted">The code review didn't load: go back (<kbd>&lt;esc&gt;</kbd>) and open it again.</p>
    {/await}
  <!-- Conflict Compare needs no git: it shows in a Space that isn't a repository too. -->
  {:else if review.info && !review.info.repo && !review.comparing}
    <div role="region" aria-label="Not a git repository" class="m-auto max-w-md space-y-3 text-center">
      <p><strong>{ctx.space}</strong> isn't a git repository yet.</p>
      <p class="text-sm text-chrome-muted">slate keeps each Space's history in git: it commits your changes and Claude's, and REVIEW shows what changed outside slate.</p>
      <button class="btn btn-primary" onclick={() => void review.gitInit()}>Make it a repository (git init)</button>
    </div>
  {:else}
    <header class="flex h-11 shrink-0 items-center gap-2.5 border-b border-chrome-border px-[18px] text-[13px]">
      <FileDiffIcon size={16} strokeWidth={1.5} class="text-[var(--modes-review)]" aria-hidden="true" />
      {#if review.comparing}
        <span class="font-semibold text-chrome-fg" title={review.comparing.path}>{name(review.comparing.path)}</span>
        <span class="truncate text-chrome-muted" data-testid="review-byline">changed outside slate · the disk against your edits</span>
        <span class="flex-1"></span>
        <span class="review-badge font-mono" data-testid="review-counts">+{counts.added} -{counts.removed}</span>
        <button class="btn btn-secondary btn-sm" data-action="review.conflict-reload" onclick={pressing("gR")}>Reload from disk <kbd>gR</kbd></button>
        <button class="btn btn-secondary btn-sm" data-action="review.conflict-keep" onclick={pressing("gK")}>Keep my edits <kbd>gK</kbd></button>
        <button class="btn btn-quiet btn-sm" data-action="review.back" onclick={() => review.back()}>Back <kbd>&lt;esc&gt;</kbd></button>
      {:else if review.showing}
        <span class="font-semibold text-chrome-fg">{name(review.showing.path)}</span>
        <span class="truncate text-chrome-muted" data-testid="review-byline"
          >{review.showing.diff.commit.short} · {byline(review.showing.diff.commit.by, review.showing.diff.commit.author)} · {review.showing.diff.commit.subject}</span
        >
        <span class="flex-1"></span>
        <button class="btn btn-secondary btn-sm" onclick={() => review.showing && void review.restore(review.showing.diff.commit.hash)}>Restore <kbd>R</kbd></button>
        <button class="btn btn-quiet btn-sm" onclick={() => review.back()}>Back <kbd>&lt;esc&gt;</kbd></button>
      {:else if entry && review.selected}
        <span class="font-semibold text-chrome-fg" title={review.selected}>{name(review.selected)}</span>
        <span class="truncate text-chrome-muted" data-testid="review-byline"
          >{entry.time ? `${byline(entry.by, entry.who)} · ${age(entry.time)}` : "since the last commit"}</span
        >
        <span class="flex-1"></span>
        {#if hunks}
          <span class="review-badge font-mono" data-testid="review-counts">+{counts.added} -{counts.removed}</span>
          <span class="flex items-center gap-1" role="group" aria-label="Hunk actions">
            <button class="titlebar-icon" aria-label="Previous hunk" title="Previous hunk ([c)" data-action="review.prev-hunk" onclick={pressing("[c")}>
              <ChevronUpIcon size={14} strokeWidth={1.5} />
            </button>
            <button class="titlebar-icon" aria-label="Next hunk" title="Next hunk (]c)" data-action="review.next-hunk" onclick={pressing("]c")}>
              <ChevronDownIcon size={14} strokeWidth={1.5} />
            </button>
            <button class="btn btn-secondary btn-sm" data-action="review.accept-hunk" onclick={pressing("ga")}>Accept <kbd>ga</kbd></button>
            <button class="btn btn-quiet btn-sm" data-action="review.revert-hunk" onclick={pressing("gr")}>Revert <kbd>gr</kbd></button>
            <button class="btn btn-quiet btn-sm" data-action="review.accept-file" onclick={pressing("gA")}>Accept file <kbd>gA</kbd></button>
            <button class="btn btn-quiet btn-sm" data-action="review-changed.accept-all" title="Accept every pending Page (A in the sidebar)" onclick={() => void review.acceptAll()}>Accept all</button>
          </span>
        {/if}
        {#if review.ticketInReview}
          <span class="flex items-center gap-1" role="group" aria-label="Ticket in review">
            <button class="btn btn-secondary btn-sm" data-action="review.mark-done" title="Done (gm)" onclick={pressing("gm")}>Mark done <kbd>gm</kbd></button>
          </span>
        {/if}
        <span class="flex items-center gap-1">
          <button class="titlebar-icon" aria-label="Previous Page" title="Previous changed Page ([g)" data-action="review.prev-file" onclick={pressing("[g")}>‹</button>
          <button class="titlebar-icon" aria-label="Next Page" title="Next changed Page (]g)" data-action="review.next-file" onclick={pressing("]g")}>›</button>
        </span>
        <div class="segmented" role="group" aria-label="Diff layout" title="SPC g d">
          <button aria-pressed={!review.inline} data-action="diff-inline" onclick={() => review.inline && ctx.run?.("diff-inline")}>Side by side</button>
          <button aria-pressed={review.inline} data-action="diff-inline" onclick={() => !review.inline && ctx.run?.("diff-inline")}>Inline</button>
        </div>
      {:else}
        <span class="text-chrome-muted">{review.loaded ? "Nothing changed outside slate this week." : "Reading the history…"}</span>
      {/if}
    </header>

    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="relative min-h-0 flex-1 overflow-auto"
      bind:this={scroller}
      data-testid="diff"
      data-layout={review.inline ? "inline" : "side-by-side"}
      oncontextmenu={hunkMenu}
    >
      {#if shown && !review.inline}
        <div class="flex min-w-full font-mono text-[12.5px] leading-[22px]">
          {#each ["left", "right"] as const as side (side)}
            <div class={["min-w-0 flex-1", side === "left" && "border-r border-chrome-border"]} aria-label={side === "left" ? "Before" : "After"} role="group">
              <div class="sticky top-0 z-[1] flex h-7 items-center gap-2 border-b border-chrome-border bg-chrome-bg px-3 text-[11px] text-chrome-muted">
                {#if side === "left"}
                  <span class="text-chrome-fg">{shown.left.split(" ")[0]}</span> {shown.left.split(" ").slice(1).join(" ")}
                {:else}
                  <span class="text-chrome-fg">{shown.right}</span> {entry && !aside ? (entry.by === "claude" ? "Claude" : entry.who) : ""}
                {/if}
              </div>
              <div class="py-2">
                {#each rows as row, i (i)}
                  <div
                    class={["diff-row", row.hunk !== null && (row[side] ? (side === "left" ? "del" : "add") : "gap"), row.hunk === review.hunk && "current"]}
                    data-hunk={row.hunk ?? undefined}
                    data-current-hunk={row.hunk === review.hunk && (i === 0 || rows[i - 1].hunk !== row.hunk) ? "" : undefined}
                  >
                    <span class="diff-n">{row[side]?.n ?? ""}</span>
                    <span class="diff-mark">{row.hunk !== null && row[side] ? (side === "left" ? "-" : "+") : " "}</span>
                    <span class="diff-text"
                      >{#if row[side]?.pieces}{#each row[side].pieces as p, k (k)}<span class={p.changed ? "word" : undefined}>{p.text}</span>{/each}{:else}{row[side]?.text ?? ""}{/if}</span
                    >
                  </div>
                {/each}
              </div>
            </div>
          {/each}
        </div>
      {:else if shown}
        <div class="py-2 font-mono text-[12.5px] leading-[22px]" role="group" aria-label="Inline diff">
          {#each inline as row, i (i)}
            <div
              class={["diff-row", row.kind !== "same" && row.kind, row.hunk === review.hunk && "current"]}
              data-hunk={row.hunk ?? undefined}
              data-current-hunk={row.hunk === review.hunk && (i === 0 || inline[i - 1].hunk !== row.hunk) ? "" : undefined}
            >
              <span class="diff-n">{row.n}</span>
              <span class="diff-mark">{marker[row.kind]}</span>
              <span class="diff-text"
                >{#if row.pieces}{#each row.pieces as p, k (k)}<span class={p.changed ? "word" : undefined}>{p.text}</span>{/each}{:else}{row.text}{/if}</span
              >
            </div>
          {/each}
        </div>
      {/if}
      {#if shown && hunks && !aside && floatRow >= 0}
        <div
          class="hunk-float"
          role="note"
          aria-label="Hunk keys"
          style:top={`${(floatRow + 1) * LINE + (review.inline ? 8 : 36)}px`}
        >
          <b>hunk {review.hunk + 1}/{hunks}</b>
          <KeyHints hints={hintsOf(HUNK_KEYS)} />
        </div>
      {/if}
    </div>

    {#if menu}
      <ContextMenu label="Hunk menu: hunk {review.hunk + 1}" items={hunkItems()} x={menu.x} y={menu.y} onclose={() => (menu = null)} />
    {/if}
    {#if review.selected || review.showing}
      <section class="shrink-0 border-t border-chrome-border bg-chrome-sidebar px-[18px] py-2.5 font-mono text-xs" aria-label="History">
        <div class="mb-1 flex items-center gap-2.5 text-[11px] text-chrome-muted">
          <HistoryIcon size={13} strokeWidth={1.5} class="text-[var(--modes-review)]" aria-hidden="true" />
          <span class="text-chrome-fg">History · {name(review.showing?.path ?? review.selected ?? "")}</span>
          <span class="flex-1"></span>
          <span><kbd>SPC gg</kbd>&nbsp;full log&emsp;<kbd>&lt;cr&gt;</kbd>&nbsp;show commit</span>
        </div>
        <ul class="max-h-[132px] overflow-y-auto">
          {#if entry && entry.state === "pending" && review.diff && review.history[0]?.time !== entry.time}
            <li class="history-row" data-testid="history-working">
              <span class="hash">working</span> <span class={["who", entry.by]}>{entry.by === "claude" ? "Claude" : entry.who}</span>
              <span class="subject">not committed yet</span> <span class="age">{entry.time ? when(entry.time) : ""}</span>
            </li>
          {/if}
          {#each review.history as c (c.hash)}
            <li>
              <button
                class={["history-row w-full text-left", review.showing?.diff.commit.hash === c.hash && "selected"]}
                data-commit={c.hash}
                onclick={() => void review.showCommit(c.hash)}
              >
                <span class="hash">{c.short}</span> <span class={["who", c.by]}>{c.by === "claude" ? "Claude" : c.by === "you" ? "you" : c.author}</span>
                <span class="subject">{c.subject}</span> <span class="age">{when(c.time)}</span>
              </button>
            </li>
          {:else}
            <li class="text-chrome-muted">No commits of this Page yet.</li>
          {/each}
        </ul>
      </section>
    {/if}
  {/if}
</div>
{#if ctx.code.changes.held}
  <CopyPrompt changes={ctx.code.changes} held={ctx.code.changes.held} onclose={() => region?.closest<HTMLElement>("[data-pane]")?.focus({ preventScroll: true })} />
{/if}

<style>
  .diff-row {
    display: flex;
    white-space: pre;
    height: 22px;
  }
  .diff-n {
    width: 40px;
    flex: none;
    text-align: right;
    padding-right: 8px;
    color: var(--chrome-muted);
  }
  .diff-mark {
    width: 16px;
    flex: none;
  }
  .diff-text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--editor-fg);
  }
  .diff-row.del {
    background: color-mix(in srgb, var(--diff-del) 16%, transparent);
  }
  .diff-row.del .diff-mark {
    color: var(--diff-del);
  }
  .diff-row.add {
    background: color-mix(in srgb, var(--diff-add) 13%, transparent);
  }
  .diff-row.add .diff-mark {
    color: var(--diff-add);
  }
  .diff-row.gap {
    background: var(--chrome-sidebar);
  }
  .diff-row.current .diff-n {
    box-shadow: inset 3px 0 0 var(--diff-change);
  }
  .diff-row.del .word {
    background: color-mix(in srgb, var(--diff-del) 35%, transparent);
    border-radius: 2px;
  }
  .diff-row.add .word {
    background: color-mix(in srgb, var(--diff-add) 32%, transparent);
    border-radius: 2px;
  }
  .hunk-float {
    position: absolute;
    left: 52px;
    z-index: 2;
    display: flex;
    gap: 14px;
    align-items: center;
    white-space: nowrap;
    background: var(--chrome-sidebar);
    border: 1px solid var(--diff-change);
    border-radius: 8px;
    padding: 6px 12px;
    font: 11px/18px var(--font-mono);
    color: var(--chrome-muted);
    box-shadow: var(--shadow-float, 0 10px 30px rgba(0, 0, 0, 0.45));
  }
  .hunk-float b {
    background: var(--diff-change);
    color: var(--modes-fg);
    border-radius: 4px;
    padding: 0 6px;
  }
  .hunk-float :global(kbd),
  section kbd {
    color: var(--chrome-fg);
    background: none;
    border: none;
    padding: 0;
    font: inherit;
  }
  .review-badge {
    font-size: 11px;
    padding: 0 6px;
    border-radius: 8px;
    border: var(--line);
    color: var(--chrome-muted);
  }
  .history-row {
    display: flex;
    gap: 12px;
    height: 24px;
    align-items: center;
    white-space: nowrap;
    border-radius: 4px;
    padding: 0 4px;
  }
  button.history-row:hover,
  .history-row.selected {
    background: var(--chrome-hover);
  }
  .history-row .hash {
    color: var(--code-number);
    width: 56px;
    flex: none;
  }
  .history-row .who {
    width: 60px;
    flex: none;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--chrome-muted);
  }
  .history-row .who.claude {
    color: var(--syntax-link);
  }
  .history-row .who.you {
    color: var(--diff-add);
  }
  .history-row .subject {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--chrome-fg);
  }
  .history-row .age {
    color: var(--chrome-muted);
  }
</style>

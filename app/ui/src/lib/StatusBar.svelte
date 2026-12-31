<script lang="ts">
  // The status bar, lualine style: the app mode (in its theme colour) ·
  // Vim mode · Space and git state · the Page's path in the Space · the
  // leader keys typed so far · its open Cards and grill questions ·
  // the Space's Board counts (`N awaiting · M doing`, in every mode; a
  // click opens the Board on that column) · line:col (in the mode colour,
  // as lualine's last block). Never empty: with nothing else to say, it
  // names the leader and Help.
  import GitBranchIcon from "@lucide/svelte/icons/git-branch";
  import type { GitState, HistoryInfo, OpenCounts } from "./api";
  import type { EditorStatus } from "./editor";
  import type { Mode } from "./modes";

  interface Props {
    /** The window's app mode. */
    mode: Mode;
    /** The leader and the keys typed after it so far, e.g. "SPC f" (null: no leader pending). */
    pending?: string | null;
    space: string | null;
    /** Null when the Space isn't a git repository. */
    git: GitState | null;
    /** The Space's remote/upstream state (null until read, or with no repo). */
    history?: HistoryInfo | null;
    /** The open Page's Space-relative path. */
    path: string | null;
    counts: OpenCounts | null;
    /** Null with no Page open. */
    editor: EditorStatus | null;
    /** In REVIEW: pending and reverted Pages, the file and hunk in hand ([n, of]). */
    review?: { pending: number; reverted: number; file: [number, number] | null; hunk: [number, number] | null } | null;
    /** The mode block's menu (the modes, the palette, the panels), under it. */
    onmodemenu?: (block: HTMLElement) => void;
    /** The branch's menu (history, REVIEW). */
    onbranchmenu?: (branch: HTMLElement) => void;
    /** The Space's Board counts: cards awaiting you and doing (null: not read). */
    work?: { awaiting: number; doing: number } | null;
    /** A count clicked: the Board, on that column. */
    onwork?: (column: "awaiting-you" | "doing") => void;
  }

  let { mode, pending = null, space, git, history = null, path, counts, editor, review = null, onmodemenu, onbranchmenu, work = null, onwork }: Props = $props();

  const busy = $derived(!!work && (work.awaiting > 0 || work.doing > 0));

  const colour = $derived(`var(--modes-${mode.id})`);

  /** The path as breadcrumbs: `projects › slate › plan.md`. */
  const crumbs = $derived(path ? path.split("/") : []);

  const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
</script>

<footer
  role="status"
  aria-label="Status bar"
  class="status-bar flex h-6 shrink-0 items-stretch border-t border-chrome-border bg-chrome-sidebar text-[11px] text-chrome-muted"
>
  <button
    type="button"
    tabindex="-1"
    data-testid="status-app-mode"
    class="flex items-center px-3 font-semibold tracking-wide"
    style:background={colour}
    style:color="var(--modes-fg)"
    aria-haspopup="menu"
    title="Modes and panels (SPC 1-4)"
    onclick={(e) => onmodemenu?.(e.currentTarget)}
  >
    {mode.label}
  </button>
  {#if editor?.mode}
    <span
      data-testid="status-mode"
      class="flex items-center px-3 font-semibold text-chrome-fg"
      style:background="color-mix(in srgb, {colour} 22%, var(--chrome-sidebar))"
    >
      {editor.mode}
    </span>
  {/if}
  <span data-testid="status-space" class="flex items-center gap-2 px-3">
    <span class="text-chrome-fg">{space ?? ""}</span>
    {#if git}
      <button
        type="button"
        tabindex="-1"
        class="status-branch inline-flex items-center gap-1"
        title="git branch: History (SPC g g), REVIEW"
        aria-haspopup="menu"
        onclick={(e) => onbranchmenu?.(e.currentTarget)}
        ><GitBranchIcon size={12} strokeWidth={1.5} aria-hidden="true" /><span class="sr-only">branch</span> {git.branch}</button
      >
      {#if history?.upstream && (history.ahead > 0 || history.behind > 0)}
        <button
          type="button"
          tabindex="-1"
          class="status-sync inline-flex items-center gap-1"
          data-testid="status-sync"
          title="Sync with the remote (SPC g s)"
          aria-label="Sync: {history.ahead} ahead, {history.behind} behind"
          onclick={(e) => onbranchmenu?.(e.currentTarget)}
        >
          {#if history.ahead > 0}<span>↑{history.ahead}</span>{/if}
          {#if history.behind > 0}<span>↓{history.behind}</span>{/if}
        </button>
      {/if}
      {#if git.uncommitted > 0}
        <span class="inline-flex items-center gap-1" title="Pages changed since the last commit"
          ><span class="dot" style:--dot="var(--git-modified)"></span>{plural(git.uncommitted, "uncommitted", "uncommitted")}</span
        >
      {/if}
    {/if}
  </span>
  {#if path}
    <span data-testid="status-path" class="flex min-w-0 items-center truncate border-l border-chrome-border px-3 font-mono" title={path}>
      {#each crumbs as part, i (i)}
        {#if i}<span class="crumb-sep">/</span>{/if}<span class={i === crumbs.length - 1 ? "text-chrome-fg" : "text-chrome-muted"}>{part}</span>
      {/each}
    </span>
  {/if}
  <span class="ml-auto flex items-center gap-3 px-3">
    {#if pending !== null}
      <span data-testid="status-leader" class="font-mono text-chrome-accent">{pending}</span>
    {/if}
    {#if review}
      <span data-testid="status-review" class="inline-flex items-center gap-3">
        {#if review.pending}<span class="text-chrome-fg">{review.pending} pending</span>{/if}
        {#if review.reverted}<span class="text-chrome-danger">{review.reverted} reverted</span>{/if}
        {#if review.file}<span>file {review.file[0]}/{review.file[1]}</span>{/if}
        {#if review.hunk}<span class="font-mono text-chrome-fg">hunk {review.hunk[0]}/{review.hunk[1]}</span>{/if}
      </span>
    {/if}
    {#if counts && counts.cards > 0}
      <span data-testid="status-cards" class="inline-flex items-center gap-1.5" title="open tasks on this Page"
        ><span class="dot" style:--dot="var(--chips-in-progress)"></span>{plural(counts.cards, "open task", "open tasks")}</span
      >
    {/if}
    {#if counts && counts.questions > 0}
      <span data-testid="status-questions" class="inline-flex items-center gap-1.5" title="open grill questions on this Page"
        ><span class="dot" style:--dot="var(--chips-awaiting-you)"></span>{plural(counts.questions, "open question", "open questions")}</span
      >
    {/if}
    {#if busy && work}
      <span data-testid="status-work" class="inline-flex items-center gap-1.5">
        <button
          type="button"
          tabindex="-1"
          class="status-link inline-flex items-center gap-1.5"
          data-action="mode-plan"
          title="The Board's Awaiting you column (SPC 2)"
          onclick={() => onwork?.("awaiting-you")}><span class="dot" style:--dot="var(--chips-awaiting-you)"></span>{work.awaiting} awaiting</button
        >
        <span aria-hidden="true">·</span>
        <button
          type="button"
          tabindex="-1"
          class="status-link inline-flex items-center gap-1.5"
          data-action="mode-plan"
          title="The Board's Doing column (SPC 2)"
          onclick={() => onwork?.("doing")}><span class="dot" style:--dot="var(--chips-in-progress)"></span>{work.doing} doing</button
        >
      </span>
    {:else if pending === null && !(counts && (counts.cards || counts.questions)) && !editor && !review}
      <span data-testid="status-hint" class="inline-flex items-center gap-1.5"><kbd>SPC</kbd> keys <kbd>?</kbd> help</span>
    {/if}
  </span>
  {#if editor}
    <span data-testid="status-position" class="flex items-center px-3 font-mono font-semibold" style:background={colour} style:color="var(--modes-fg)">
      {editor.line}:{editor.column}
    </span>
  {/if}
</footer>

<style>
  .status-branch:hover,
  .status-link:hover {
    color: var(--chrome-fg);
  }
</style>

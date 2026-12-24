<script lang="ts">
  // The status bar, lualine style: the app mode (in its theme colour) ·
  // Vim mode · Space and git state · the Page's path in the Space · the
  // leader keys typed so far · its open Cards and grill questions ·
  // line:col. Coloured from the theme's chrome and modes tokens.
  import type { GitState, OpenCounts } from "./api";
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
    /** The open Page's Space-relative path. */
    path: string | null;
    counts: OpenCounts | null;
    /** Null with no Page open. */
    editor: EditorStatus | null;
  }

  let { mode, pending = null, space, git, path, counts, editor }: Props = $props();

  const colour = $derived(`var(--modes-${mode.id})`);

  const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
</script>

<footer
  role="status"
  aria-label="Status bar"
  class="flex h-6 shrink-0 items-stretch border-t border-chrome-border bg-chrome-sidebar text-xs text-chrome-muted"
>
  <span
    data-testid="status-app-mode"
    class="flex items-center px-3 font-semibold tracking-wide"
    style:background={colour}
    style:color="var(--modes-fg)"
  >
    {mode.label}
  </span>
  {#if editor?.mode}
    <span
      data-testid="status-mode"
      class="flex items-center px-3 font-semibold text-chrome-fg"
      style:background="color-mix(in srgb, {colour} 28%, var(--chrome-sidebar))"
    >
      {editor.mode}
    </span>
  {/if}
  <span data-testid="status-space" class="flex items-center gap-2 border-r border-chrome-border px-3">
    <span class="text-chrome-fg">{space ?? ""}</span>
    {#if git}
      <span title="git branch">⎇ {git.branch}</span>
      {#if git.uncommitted > 0}
        <span title="Pages changed since the last commit">{plural(git.uncommitted, "uncommitted", "uncommitted")}</span>
      {/if}
    {/if}
  </span>
  {#if path}
    <span data-testid="status-path" class="flex min-w-0 items-center truncate px-3 text-chrome-fg">{path}</span>
  {/if}
  <span class="ml-auto flex items-center gap-3 px-3">
    {#if pending !== null}
      <span data-testid="status-leader" class="text-chrome-accent">{pending}</span>
    {/if}
    {#if counts && counts.cards > 0}
      <span data-testid="status-cards" title="open Cards on this Page">{plural(counts.cards, "open Card", "open Cards")}</span>
    {/if}
    {#if counts && counts.questions > 0}
      <span data-testid="status-questions" title="open grill questions on this Page">
        {plural(counts.questions, "open question", "open questions")}
      </span>
    {/if}
  </span>
  {#if editor}
    <span data-testid="status-position" class="flex items-center bg-chrome-hover px-3 text-chrome-fg">
      {editor.line}:{editor.column}
    </span>
  {/if}
</footer>

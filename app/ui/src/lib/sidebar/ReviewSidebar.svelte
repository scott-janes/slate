<script lang="ts" module>
  import { CHANGED_KEYS, HISTORY_KEYS, hintsOf } from "../review/keys";

  /** REVIEW's sidebar keys, for the footer (Changed's; History's in Help). */
  export const REVIEW_SIDEBAR_HINTS: [string, string][] = hintsOf(CHANGED_KEYS);
  export const REVIEW_HISTORY_HINTS: [string, string][] = hintsOf(HISTORY_KEYS);
</script>

<script lang="ts">
  // REVIEW's sidebar. Changed: the Pages changed outside slate this week
  // (Claude through slate mcp, another editor, git) since you last reviewed
  // them, newest first, grouped Today / Yesterday / Earlier, each with its
  // state (● pending, ✓ accepted, ✗ reverted), age and +/- counts. <cr> (or
  // a click) diffs it in the view, `ga` accepts it, `gr` reverts it, `A`
  // accepts every pending Page, `]g` the next. History: the Space's log
  // (each commit with who made it); <cr> shows the commit's change to its
  // first Page in the view, `R` restores that Page to it, `P` pushes (only
  // shown with a remote). Both read the window's `ReviewStore`.
  import CheckIcon from "@lucide/svelte/icons/check";
  import XIcon from "@lucide/svelte/icons/x";
  import { onMount } from "svelte";
  import type { LogEntry, ReviewEntry } from "../api";
  import { reviewKeys } from "../review/keys";
  import { when } from "../time";
  import { rowNav } from "./rowNav";
  import type { SidebarProps } from "./types";

  let { ctx, source }: SidebarProps = $props();
  const review = $derived(ctx.review);

  let host = $state<HTMLElement>();
  const nav = rowNav(() => host);

  onMount(() => {
    if (!review.loaded) void review.load();
  });

  const DAY = 24 * 60 * 60;
  const startOfDay = (t: number) => {
    const d = new Date(t * 1000);
    d.setHours(0, 0, 0, 0);
    return d.getTime() / 1000;
  };

  /** The Changed list in groups: Today (with its pending count), Yesterday, Earlier. */
  const groups = $derived.by(() => {
    const today = startOfDay(Date.now() / 1000);
    const out: { label: string; entries: ReviewEntry[] }[] = [];
    const put = (label: string, e: ReviewEntry) => {
      const g = out.find((g) => g.label.startsWith(label)) ?? out[out.push({ label, entries: [] }) - 1];
      g.entries.push(e);
    };
    for (const e of review.entries) {
      if (e.time >= today) put("Today", e);
      else if (e.time >= today - DAY) put("Yesterday", e);
      else put("Earlier", e);
    }
    for (const g of out) {
      const pending = g.entries.filter((e) => e.state === "pending").length;
      if (g.label === "Today" && pending) g.label = `Today · ${pending} pending`;
    }
    return out;
  });

  const name = (path: string) => path.slice(path.lastIndexOf("/") + 1);

  export function focus() {
    if (!nav.focusWhere((r) => r.dataset.path === review.selected && r.dataset.kind === "changed")) {
      (nav.rows()[0] ?? host)?.focus();
    }
  }

  /** The Page or commit a focused row shows. */
  const focusedPath = () => nav.focused()?.dataset.path ?? null;
  const focusedCommit = (): LogEntry | null => {
    const hash = nav.focused()?.dataset.commit;
    return review.log.find((c) => c.hash === hash) ?? null;
  };

  async function choose(path: string) {
    await review.select(path);
  }

  async function showCommit(c: LogEntry) {
    if (!c.pages.length) return;
    const path = c.pages.includes(review.selected ?? "") ? review.selected! : c.pages[0];
    await review.showCommit(c.hash, path);
  }

  const changedKeys = reviewKeys(
    () => CHANGED_KEYS,
    (action) => {
      const path = focusedPath();
      switch (action) {
        case "open":
          return false; // The row's button takes <cr>.
        case "accept-file":
        case "revert-file":
          if (!path) return false;
          void review.select(path).then(() => (action === "accept-file" ? review.accept(null) : review.revert(null)));
          return;
        case "accept-all":
          void review.acceptAll();
          return;
        case "next-file":
          void review.moveFile(1).then(() => nav.focusWhere((r) => r.dataset.path === review.selected));
          return;
      }
      return false;
    },
  );

  const historyKeys = reviewKeys(
    () => HISTORY_KEYS,
    (action) => {
      const c = focusedCommit();
      switch (action) {
        case "open":
          return false;
        case "restore": {
          if (!c?.pages.length) return false;
          const path = c.pages.includes(review.selected ?? "") ? review.selected! : c.pages[0];
          void review.restore(c.hash, path);
          return;
        }
        case "push":
          if (!review.info?.remote) return false;
          void review.push();
          return;
      }
      return false;
    },
  );

  export function key(e: KeyboardEvent): boolean {
    if (!e.metaKey && !e.ctrlKey && !e.altKey && (e.key === "j" || e.key === "k")) {
      nav.step(e.key === "j" ? 1 : -1);
      return true;
    }
    return source === "history" ? historyKeys(e) : changedKeys(e);
  }

  const heading = "section-label px-2 pt-3 pb-1";
</script>

<div class="flex min-h-0 flex-1 flex-col overflow-y-auto px-1 pb-2 text-sm" bind:this={host}>
  {#if review.info && !review.info.repo}
    <p class="px-3 py-2 text-chrome-muted">Not a git repository: REVIEW offers git init.</p>
  {:else if source === "history"}
    <p class={heading} aria-hidden="true">History</p>
    {#if review.info?.remote}
      <button class="btn btn-secondary btn-sm mx-2 mb-1 self-start" onclick={() => void review.push()}>Push <kbd>P</kbd></button>
    {/if}
    <ul aria-label="History">
      {#each review.log as c (c.hash)}
        <li>
          <button class="row font-mono text-xs" data-row data-kind="commit" data-commit={c.hash} title={c.pages.join("\n")} onclick={() => void showCommit(c)}>
            <span class="text-[var(--code-number)]">{c.short}</span>
            <span class={["w-14 shrink-0 truncate", c.by === "claude" ? "text-[var(--syntax-link)]" : c.by === "you" ? "text-[var(--diff-add)]" : "text-chrome-muted"]}
              >{c.by === "claude" ? "Claude" : c.by === "you" ? "you" : c.author}</span
            >
            <span class="min-w-0 flex-1 truncate">{c.subject}</span>
            <span class="row-meta">{when(c.time)}</span>
          </button>
        </li>
      {:else}
        <li class="px-3 py-2 text-chrome-muted">No commits yet.</li>
      {/each}
    </ul>
  {:else}
    {#each groups as g (g.label)}
      <p class={heading} aria-hidden="true">{g.label}</p>
      <ul aria-label={g.label}>
        {#each g.entries as e (e.path)}
          <li>
            <button
              class={["row font-mono text-xs", e.path === review.selected && "selected"]}
              data-row
              data-kind="changed"
              data-path={e.path}
              data-state={e.state}
              title={e.path}
              onclick={() => void choose(e.path)}
            >
              {#if e.state === "pending"}
                <span class="state-dot" aria-label="pending"></span>
              {:else if e.state === "accepted"}
                <CheckIcon size={12} strokeWidth={2} class="text-[var(--diff-add)]" aria-label="accepted" />
              {:else}
                <XIcon size={12} strokeWidth={2} class="text-[var(--diff-del)]" aria-label="reverted" />
              {/if}
              <span class={["min-w-0 flex-1 truncate", e.state !== "pending" && "text-chrome-muted"]}>{name(e.path)}</span>
              <span class="text-chrome-muted">{when(e.time)}</span>
              <span class="w-8 text-right text-[var(--diff-add)]">+{e.added}</span>
              <span class="w-7 text-right text-[var(--diff-del)]">-{e.removed}</span>
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="px-3 py-2 text-chrome-muted">{review.loaded ? "Nothing changed outside slate this week." : "Reading…"}</p>
    {/each}
  {/if}
</div>

<style>
  .state-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex: none;
    background: var(--diff-change);
  }
</style>

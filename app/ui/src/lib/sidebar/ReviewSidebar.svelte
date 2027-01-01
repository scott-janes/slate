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
  // shown with a remote). Both read the window's `ReviewStore`. A ticket or
  // plan waiting for its code review is a Code row in its plan's group
  // (`CodeStore`), also in a Space without git.
  import CheckIcon from "@lucide/svelte/icons/check";
  import XIcon from "@lucide/svelte/icons/x";
  import CodeIcon from "@lucide/svelte/icons/code-xml";
  import { onMount } from "svelte";
  import type { CodeEntry, LogEntry, ReviewEntry } from "../api";
  import { reviewKeys } from "../review/keys";
  import { when } from "../time";
  import { rowNav } from "./rowNav";
  import type { SidebarProps } from "./types";

  let { ctx, source }: SidebarProps = $props();
  const review = $derived(ctx.review);
  const code = $derived(ctx.code);

  let host = $state<HTMLElement>();
  const nav = rowNav(() => host);

  onMount(() => {
    if (!review.loaded) void review.load();
    if (!code.loaded) void code.load();
  });

  /**
   * The Changed list in groups: one per plan (its title, with its pending
   * count), the plan with the newest change first, then Other for Pages in
   * no plan. Within a group, its code reviews, then the Pages, newest
   * first (as slate-core lists them). Plans with only a code review come
   * before Other.
   */
  const groups = $derived.by(() => {
    const out: { key: string; label: string; code: CodeEntry[]; entries: ReviewEntry[] }[] = [];
    const groupOf = (e: CodeEntry | ReviewEntry) => {
      const key = e.plan ?? "";
      return out.find((g) => g.key === key) ?? out[out.push({ key, label: e.plan ? (e.plan_title ?? e.plan) : "Other", code: [], entries: [] }) - 1];
    };
    for (const e of review.entries) groupOf(e).entries.push(e);
    for (const e of code.entries) groupOf(e).code.push(e);
    out.sort((a, b) => Number(a.key === "") - Number(b.key === ""));
    for (const g of out) {
      const pending = g.entries.filter((e) => e.state === "pending").length;
      if (pending) g.label = `${g.label} · ${pending} pending`;
    }
    return out;
  });

  const noRepo = $derived(!!review.info && !review.info.repo);
  const name = (path: string) => path.slice(path.lastIndexOf("/") + 1);

  export function focus() {
    const [kind, path] = code.selected ? ["code", code.selected] : ["changed", review.selected];
    if (!nav.focusWhere((r) => r.dataset.path === path && r.dataset.kind === kind)) {
      (nav.rows()[0] ?? host)?.focus();
    }
  }

  /** The changed Page or the commit a focused row shows. */
  const focusedPath = () => (nav.focused()?.dataset.kind === "changed" ? nav.focused()!.dataset.path! : null);
  const focusedCommit = (): LogEntry | null => {
    const hash = nav.focused()?.dataset.commit;
    return review.log.find((c) => c.hash === hash) ?? null;
  };

  async function choose(path: string) {
    code.close();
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
          void choose(path).then(() => (action === "accept-file" ? review.accept(null) : review.revert(null)));
          return;
        case "accept-all":
          void review.acceptAll();
          return;
        case "next-file":
          code.close();
          void review.moveFile(1).then(() => nav.focusWhere((r) => r.dataset.path === review.selected && r.dataset.kind === "changed"));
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
        case "sync":
          if (!review.info?.remote) return false;
          void review.sync();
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
  {#if noRepo && (source === "history" || !code.entries.length)}
    <p class="px-3 py-2 text-chrome-muted">Not a git repository: REVIEW offers git init.</p>
  {:else if source === "history"}
    <p class={heading} aria-hidden="true">History</p>
    {#if review.info?.remote}
      <div class="mx-2 mb-1 flex gap-2 self-start">
        <button class="btn btn-secondary btn-sm" onclick={() => void review.sync()}>Sync <kbd>S</kbd></button>
        <button class="btn btn-secondary btn-sm" onclick={() => void review.push()}>Push <kbd>P</kbd></button>
      </div>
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
    {#each groups as g (g.key)}
      <p class={heading} aria-hidden="true">{g.label}</p>
      <ul aria-label={g.label}>
        {#each g.code as e (e.path)}
          <li>
            <!-- The list's menu is for changed Pages: not here. -->
            <button
              class={["row font-mono text-xs", e.path === code.selected && "selected"]}
              data-row
              data-kind="code"
              data-path={e.path}
              title="Review the code: {e.path}"
              onclick={() => ctx.reviewCode(e.path)}
              oncontextmenu={(event) => {
                event.preventDefault();
                event.stopPropagation();
              }}
            >
              <CodeIcon size={12} strokeWidth={2} class="text-[var(--modes-review)]" aria-hidden="true" />
              <span class="min-w-0 flex-1 truncate">{e.title}</span>
              <span class="badge">Code</span>
            </button>
          </li>
        {/each}
        {#each g.entries as e (e.path)}
          <li>
            <button
              class={["row font-mono text-xs", e.path === review.selected && !code.selected && "selected"]}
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

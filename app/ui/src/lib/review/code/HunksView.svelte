<script lang="ts">
  // The code review that is open in the Hunks style: one change at a time,
  // over the whole view, with its file and line above it and a few lines around
  // it, drawn as in Diff (`CodeRows.svelte`). The strip (`HunkStrip.svelte`)
  // has them all; `a` says it is fine and `s` skips it, `c` and `n` comment on
  // the line in hand, and each goes on to the next; `u` takes the last verdict
  // back, `e` shows more around it, `f` shows it in Diff. After the last one
  // comes the summary (`HunksSummary.svelte`), with what is on the whole change.
  // What is said elsewhere on the file is under the code, so that the change
  // comes first. The state is `code.hunks`.
  import { type Snippet, tick } from "svelte";
  import { pressing } from "../../press";
  import CodeRows from "./CodeRows.svelte";
  import type { CodeStore } from "./codeStore.svelte";
  import FilePath from "./FilePath.svelte";
  import { noteOf, statusOf } from "./files";
  import type { Highlights } from "./highlight.svelte";
  import HunksSummary from "./HunksSummary.svelte";
  import HunkStrip from "./HunkStrip.svelte";
  import Threads from "./Threads.svelte";
  import Viewed from "./Viewed.svelte";

  interface Props {
    code: CodeStore;
    highlights: Highlights;
    openPage: (path: string) => void;
    /** Why this is more than the user last saw. */
    lost: Snippet;
    /** What is on the whole change. */
    onChange: Snippet;
    /** Instead of the changes, when there are none. */
    nothing: Snippet;
  }
  let { code, highlights, openPage, lost, onChange, nothing }: Props = $props();
  const hunks = $derived(code.hunks);
  const now = $derived(hunks.now);
  const file = $derived(now ? code.files[now.file] : null);
  const diff = $derived(file && now && now.hunk !== null ? file.hunks[now.hunk] : null);
  const commit = $derived(now ? (code.commits.partOf(now.file)?.commit ?? null) : null);
  const box = $derived(now ? code.boxOn(now.file) : null);

  let scroller = $state<HTMLElement>();
  // Another change starts at its top; a move brings the line in hand into view.
  $effect(() => {
    void now?.key;
    void hunks.done;
    if (scroller) scroller.scrollTop = 0;
  });
  $effect(() => {
    const move = code.move;
    if (!move) return;
    void tick().then(() => {
      // To a comment on the whole change: it is in the summary.
      if (hunks.done) scroller?.querySelector(".hunks-change")?.scrollIntoView?.({ block: "nearest" });
      else scroller?.querySelector("[data-in-hand]")?.scrollIntoView?.({ block: move.to === "line" ? "nearest" : "center" });
    });
  });
</script>

{#snippet change()}<div class="hunks-change">{@render onChange()}</div>{/snippet}

{#if hunks.all.length}<HunkStrip {code} />{/if}
<div class="hunks" data-testid="hunks" bind:this={scroller} onscrollcapture={() => code.hovers.hide()}>
  {#if hunks.at <= 0}<div class="hunks-note">{@render lost()}</div>{/if}
  {#if hunks.changeShows && !hunks.done}{@render change()}{/if}
  {#if !now || !file}
    {@render nothing()}
  {:else if hunks.done}
    <HunksSummary {code} {openPage} />
    {@render change()}
  {:else}
    {const note = $derived(noteOf(file))}
    <section aria-label={now.where} data-hunk={now.key}>
      <header class="hunk-head">
        <FilePath {file} />
        {#if now.line}<span class="shrink-0 font-mono text-xs text-chrome-muted">{now.line}</span>{/if}
        {#if file.status !== "modified"}<span class="badge">{statusOf(file).label}</span>{/if}
        {#if diff}
          <span class="shrink-0 font-mono text-2xs"
            ><span class="text-[var(--diff-add)]">+{diff.new.length}</span> <span class="text-[var(--diff-del)]">-{diff.old.length}</span></span
          >
        {/if}
        {#if commit}<span class="hunk-commit truncate text-xs text-chrome-muted" title={commit.subject}><span class="font-mono">{commit.sha.slice(0, 7)}</span> {commit.subject}</span>{/if}
        <span class="flex-1"></span>
        <button class="btn btn-quiet btn-sm" title="Comment on the whole file (C)" data-action="code-review.comment-file" onclick={() => code.commentFile()}>Comment on the file</button>
        {#if !commit}<Viewed {code} {file} at={now.file} label />{/if}
      </header>
      {#if box}<div class="hunk-box"><Threads {code} threads={[]} {box} /></div>{/if}
      {#if note}
        <p class="p-4 text-xs text-chrome-muted">{note}</p>
      {:else}
        {#key now.key}<CodeRows {code} {file} at={now.file} {highlights} around={hunks.around} />{/key}
      {/if}
      {#if hunks.aside.length}
        <div class="hunk-aside" role="group" aria-labelledby="hunk-aside">
          <h3 class="section-label" id="hunk-aside">Also on this file</h3>
          <Threads {code} threads={hunks.aside} box={null} />
        </div>
      {/if}
    </section>
  {/if}
</div>
{#if now}
  {const off = $derived(hunks.done)}
  <div class="hunk-keys" role="toolbar" aria-label="This hunk">
    <button class="btn btn-secondary btn-sm" data-action="code-review.fine" title="Nothing to say: on to the next (a)" disabled={off} onclick={pressing("a")}>Fine <kbd>a</kbd></button>
    <button class="btn btn-secondary btn-sm" data-action="code-review.comment" title="Comment on the line in hand (c)" disabled={off} onclick={pressing("c")}>Comment <kbd>c</kbd></button>
    <button class="btn btn-secondary btn-sm" data-action="code-review.nit" title="A suggestion on the line in hand: the agent may leave it, and it never holds up Approve (n)" disabled={off} onclick={pressing("n")}
      >Nit <kbd>n</kbd></button
    >
    <button class="btn btn-secondary btn-sm" data-action="code-review.skip" title="Come back to it from the summary (s)" disabled={off} onclick={pressing("s")}>Skip <kbd>s</kbd></button>
    <button class="btn btn-quiet btn-sm" data-action="code-review.undo" title="Take back the last Fine or Skip, and return to it (u)" onclick={pressing("u")}>Undo <kbd>u</kbd></button>
    <span class="flex-1"></span>
    <button class="btn btn-quiet btn-sm" data-action="code-review.more-context" title="Show more lines around it (e)" disabled={off || hunks.whole} onclick={pressing("e")}>More lines <kbd>e</kbd></button>
    <button class="btn btn-quiet btn-sm" data-action="code-review.in-diff" title="Show it in its file, in Diff (f)" disabled={off} onclick={pressing("f")}>Whole file <kbd>f</kbd></button>
  </div>
{/if}

<style>
  .hunks {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .hunks-note > :global(*) {
    margin: 14px 18px;
  }
  /* As wide as the summary above it, less what the boxes' own padding adds. */
  .hunks-change {
    max-width: 628px;
    margin: 0 auto 24px;
  }
  .hunk-head {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 36px;
    padding: 0 18px;
    border-bottom: var(--line);
    background: var(--chrome-sidebar);
  }
  /* In a narrow window the commit's subject goes before the file's name. */
  .hunk-commit {
    min-width: 0;
    flex-shrink: 1000;
  }
  .hunk-box {
    border-bottom: var(--line);
  }
  .hunk-aside {
    margin-top: 16px;
    padding: 10px 6px;
    border-top: var(--line);
  }
  .hunk-aside > h3 {
    padding: 0 12px;
  }
  .hunk-keys {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 8px;
    padding: 8px 18px;
    border-top: var(--line);
  }
</style>

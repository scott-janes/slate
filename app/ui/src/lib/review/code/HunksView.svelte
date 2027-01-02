<script lang="ts">
  // The code review that is open in the Hunks style: one change at a time,
  // over the whole view (`HunkFile.svelte`), with what its step in the Tour is
  // called above it. The strip (`HunkStrip.svelte`)
  // has them all; `a` says it is fine and `s` skips it, `c` and `n` comment on
  // the line in hand, and each goes on to the next; `u` takes the last verdict
  // back, `e` shows more around it, `f` shows it in Diff. After the last one
  // comes the summary (`HunksSummary.svelte`), with what is on the whole change.
  // The state is `code.hunks`.
  import { type Snippet, tick } from "svelte";
  import { pressing } from "../../press";
  import Bar from "./Bar.svelte";
  import type { CodeStore } from "./codeStore.svelte";
  import type { Highlights } from "./highlight.svelte";
  import HunkFile from "./HunkFile.svelte";
  import HunksSummary from "./HunksSummary.svelte";
  import HunkStrip from "./HunkStrip.svelte";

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
      if (hunks.done) scroller?.querySelector(".summary-change")?.scrollIntoView?.({ block: "nearest" });
      else scroller?.querySelector("[data-in-hand]")?.scrollIntoView?.({ block: move.to === "line" ? "nearest" : "center" });
    });
  });
</script>

{#if hunks.all.length}<HunkStrip {code} />{/if}
<div class="hunks" data-testid="hunks" bind:this={scroller} onscrollcapture={() => code.hovers.hide()}>
  {#if hunks.at <= 0}<div class="hunks-note">{@render lost()}</div>{/if}
  {#if hunks.changeShows && !hunks.done}<div class="hunks-change">{@render onChange()}</div>{/if}
  {#if !now}
    {@render nothing()}
  {:else if hunks.done}
    <HunksSummary {code} {openPage} {onChange} />
  {:else}
    {#if code.tour.of(now)}<p class="hunks-step">{code.tour.of(now)}</p>{/if}
    {#key now.key}<HunkFile {code} {highlights} group={hunks.groups[0]} />{/key}
  {/if}
</div>
{#if now}
  {const off = $derived(hunks.done)}
  <Bar end label="This hunk">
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
  </Bar>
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
  .hunks-change {
    max-width: 628px;
    margin: 0 auto 24px;
  }
  /* What its step in the Tour is called. */
  .hunks-step {
    padding: 8px 18px;
    border-bottom: var(--line);
    font-size: var(--text-sm);
    font-weight: 600;
  }
</style>

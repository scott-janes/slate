<script lang="ts">
  // The code review that is open in the Tour style: a step at a time, what its
  // build wrote of it on the left (above, in a narrow window) and the changes
  // it is about on the right, each file as in Hunks (`HunkFile.svelte`). `j`
  // `k` go from step to step, `]c` `[c` over the changes of one, the arrows (or a
  // click) over its lines, and `c` and `n` comment on the one in hand. Lines
  // that changed since the step was written, or are gone, are named under what
  // it says. After the steps come the changes none of them has, and then the
  // summary (`HunksSummary.svelte`). What a step says is an agent's: text,
  // never HTML (`Prose.svelte`). The state is `code.tour`. When another model
  // writes them, **Write the tour** is here while there are none, or when they
  // couldn't be brought up to date.
  import { type Snippet, tick } from "svelte";
  import type { TourStep } from "../../api";
  import { pressing } from "../../press";
  import Bar from "./Bar.svelte";
  import type { CodeStore } from "./codeStore.svelte";
  import type { Highlights } from "./highlight.svelte";
  import HunkFile from "./HunkFile.svelte";
  import HunksSummary from "./HunksSummary.svelte";
  import Prose from "./Prose.svelte";
  import type { Stop } from "./tour.svelte";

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
  const tour = $derived(code.tour);
  const stop = $derived(tour.stop);
  const step = $derived(stop?.step ?? null);

  const REST = "Not in the tour";
  const SINCE: Record<TourStep["refs"][number]["state"], string | null> = {
    here: null,
    changed: "changed since this step was written",
    gone: "isn't there any more",
    unread: "isn't something slate can show",
  };
  const notes = $derived((step?.refs ?? []).filter((r) => SINCE[r.state]));
  const name = (s: Stop, at: number) => (s.step ? `Step ${at + 1}: ${s.step.title}${tour.quiet(s) ? " (nothing new)" : ""}` : `${REST}: ${s.hunks.length}`);

  let host = $state<HTMLElement>();
  // A step starts at its top; a move brings the line in hand into view.
  $effect(() => {
    // Not the stop itself: a tour that is written again stays where it is.
    void tour.at;
    void code.review?.diff;
    void hunks.done;
    toTop();
  });
  $effect(() => {
    const move = code.move;
    if (!move) return;
    void tick().then(() => {
      if (hunks.done) host?.querySelector(".summary-change")?.scrollIntoView?.({ block: "nearest" });
      else if (move.to === "top") toTop();
      else host?.querySelector("[data-in-hand]")?.scrollIntoView?.({ block: move.to === "line" ? "nearest" : "center" });
    });
  });
  function toTop() {
    for (const el of [host, ...(host?.querySelectorAll<HTMLElement>(".tour-says, .tour-hunks") ?? [])]) if (el) el.scrollTop = 0;
  }
</script>

{#snippet write()}
  {const writing = $derived(code.writer.writing)}
  <button class="btn btn-secondary btn-sm" disabled={writing} title={writing ? "It is being written" : "Asks the model set in Settings → Agents → Steps"} onclick={() => void code.writer.write()}>Write the tour</button>
{/snippet}
{#if tour.there && code.writer.failed}
  <Bar label="The tour">
    <span class="min-w-0 flex-1 text-chrome-muted">This tour isn't up to date: {code.writer.failed}</span>
    {@render write()}
  </Bar>
{/if}
{#if stop && hunks.all.length}
  <Bar label="Steps">
    <nav class="steps" aria-label="Steps">
      {#each tour.stops as s, at (at)}
        {const current = $derived(s === stop && !hunks.done)}
        <button class={["step", tour.quiet(s) && "quiet"]} aria-current={current ? "step" : undefined} aria-label={name(s, at)} title={name(s, at)} onclick={() => tour.goTo(at)}
          >{s.step ? at + 1 : `+${s.hunks.length}`}</button
        >
      {/each}
    </nav>
    <span class="shrink-0 text-chrome-muted tabular-nums" data-testid="tour-at">{hunks.done ? `${tour.steps} steps` : step ? `${tour.stops.indexOf(stop) + 1} of ${tour.steps}` : REST}</span>
    <span class="flex-1"></span>
    {#if hunks.done}
      <button class="btn btn-quiet btn-sm" title="The step you were at (k)" onclick={pressing("k")}>Back to the step</button>
    {:else}
      <button class="btn btn-quiet btn-sm" title="What you said of each hunk, and how the review ends" onclick={() => hunks.finish()}>Summary</button>
    {/if}
  </Bar>
{/if}
<div class={["tour", (hunks.done || !stop || !hunks.all.length) && "one"]} data-testid="tour" bind:this={host} onscrollcapture={() => code.hovers.hide()}>
  {#if !tour.there}
    {@render onChange()}
    <div class="mx-auto max-w-md space-y-3 py-8 text-center text-chrome-muted">
      <p role="status">
        {#if code.writer.writing}The tour is being written. Until it is there, Hunks and Diff show the change.
        {:else if code.writer.failed}There is no tour: {code.writer.failed}
        {:else}This change has no tour yet.{/if}
      </p>
      {@render write()}
    </div>
  {:else if !stop || !hunks.all.length}
    <div>{@render onChange()}{@render nothing()}</div>
  {:else if hunks.done}
    <HunksSummary {code} {openPage} {onChange} />
  {:else}
    <section class="tour-says" aria-label={step ? "What this step says" : REST}>
      {#if tour.at === 0}{@render lost()}{/if}
      {#if hunks.changeShows}{@render onChange()}{/if}
      <h2 class="tour-title">{step ? step.title || `Step ${tour.stops.indexOf(stop) + 1}` : REST}</h2>
      {#if step}
        <Prose text={step.text} />
        {#if step.unsure}
          <div class="unsure" role="note" aria-label="Unsure">
            <strong>Unsure</strong>
            <Prose text={step.unsure} />
          </div>
        {/if}
        {#if notes.length}
          <ul class="tour-notes" aria-label="Changed since">
            {#each notes as r, i (i)}<li><code>{r.text}</code> {SINCE[r.state]}</li>{/each}
          </ul>
        {/if}
      {:else}
        <p>{stop.hunks.length === 1 ? "No step says anything of this hunk." : `No step says anything of these ${stop.hunks.length} hunks.`}</p>
      {/if}
    </section>
    <div class="tour-hunks">
      {#each hunks.groups as group (`${tour.at}:${group.file}`)}
        <HunkFile {code} {highlights} {group} />
      {:else}
        <p class="p-4 text-chrome-muted">{code.round.onlyNew ? "Nothing in this step has changed since your last review." : "This step has no change to show."}</p>
      {/each}
    </div>
  {/if}
</div>
{#if stop && hunks.all.length}
  <Bar end label="This step">
    <button class="btn btn-secondary btn-sm" data-action="code-review.prev-step" title="Previous step (k)" disabled={tour.at === 0 && !hunks.done} onclick={pressing("k")}>Previous <kbd>k</kbd></button>
    <button class="btn btn-secondary btn-sm" data-action="code-review.next-step" title="Next step, and after the last one the summary (j)" disabled={hunks.done} onclick={pressing("j")}>Next <kbd>j</kbd></button>
    <span class="flex-1"></span>
    <button class="btn btn-quiet btn-sm" data-action="code-review.comment" title="Comment on the line in hand: a click or the arrows take another (c)" disabled={hunks.idle} onclick={pressing("c")}>Comment <kbd>c</kbd></button>
    <button class="btn btn-quiet btn-sm" data-action="code-review.nit" title="A suggestion on the line in hand: the agent may leave it, and it never holds up Approve (n)" disabled={hunks.idle} onclick={pressing("n")}
      >Nit <kbd>n</kbd></button
    >
  </Bar>
{/if}

<style>
  .tour {
    display: flex;
    flex: 1;
    min-height: 0;
  }
  .tour.one {
    display: block;
    overflow-y: auto;
  }
  .tour-says {
    display: flex;
    width: 34%;
    max-width: 480px;
    flex: none;
    flex-direction: column;
    gap: 12px;
    overflow-y: auto;
    padding: 18px;
    border-right: var(--line);
    font: var(--text-sm) / 21px var(--font-ui);
  }
  .tour-hunks {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
  }
  .tour-hunks > :global(section + section) {
    margin-top: 18px;
    border-top: var(--line);
  }
  .tour-title {
    font-size: 16px;
    font-weight: 600;
    line-height: 22px;
  }
  .unsure {
    border-left: 3px solid var(--chips-awaiting-you);
    border-radius: 4px;
    padding: 8px 12px;
    background: color-mix(in srgb, var(--chips-awaiting-you) 12%, transparent);
  }
  .tour-notes {
    color: var(--chrome-muted);
    font-size: var(--text-xs);
    overflow-wrap: anywhere;
  }
  .tour-notes code {
    font-family: var(--font-mono);
  }
  .steps {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .step {
    min-width: 22px;
    height: 20px;
    border: 1px solid var(--chrome-muted);
    border-radius: 4px;
    padding: 0 5px;
    font: 600 11px/18px var(--font-ui);
  }
  .step:hover {
    background: var(--hover);
  }
  .step.quiet {
    border-style: dashed;
    color: var(--chrome-muted);
  }
  .step[aria-current] {
    border-color: var(--chrome-accent);
    background: var(--chrome-accent);
    color: var(--chrome-accent-fg);
  }
  /* Narrow: what a step says above its changes, all in one scroll. */
  @container (max-width: 900px) {
    .tour {
      display: block;
      overflow-y: auto;
    }
    .tour-says {
      width: auto;
      max-width: none;
      overflow: visible;
      border-right: 0;
      border-bottom: var(--line);
    }
    .tour-hunks {
      overflow: visible;
    }
  }
</style>

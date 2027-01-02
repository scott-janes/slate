<script lang="ts">
  // After Hunks' last change, or the Tour's last step: what became of them, with a way back to those
  // skipped or not looked at, the comments that will go to the agent, the two
  // ways to end the review, and what is on the whole change.
  import type { Snippet } from "svelte";
  import CheckReport from "./CheckReport.svelte";
  import type { CodeStore } from "./codeStore.svelte";
  import EndButtons from "./EndButtons.svelte";
  import ThreadLinks from "./ThreadLinks.svelte";

  interface Props {
    code: CodeStore;
    openPage: (path: string) => void;
    onChange: Snippet;
  }
  let { code, openPage, onChange }: Props = $props();
  const hunks = $derived(code.hunks);
  const mine = $derived(code.threads.filter((t) => t.comment.for_agent));
  const many = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;
</script>

<section class="summary" aria-label="Summary">
  <h2 class="pane-title">{many(hunks.all.length, "hunk")}</h2>
  <ul class="summary-counts">
    <li><strong>{hunks.count("fine")}</strong> fine</li>
    <li><strong>{hunks.count("commented")}</strong> with a comment of yours</li>
    <li>
      <strong>{hunks.count("skipped")}</strong> skipped
      {#if hunks.count("skipped")}<button class="btn btn-quiet btn-sm" onclick={() => hunks.back("skipped")}>Go back to {hunks.count("skipped") === 1 ? "it" : "them"}</button>{/if}
    </li>
    {#if hunks.count("seen")}<li><strong>{hunks.count("seen")}</strong> looked at in the Tour</li>{/if}
    <li>
      <strong>{hunks.count("unseen")}</strong> not looked at
      {#if hunks.count("unseen")}<button class="btn btn-quiet btn-sm" onclick={() => hunks.back("unseen")}>Look at {hunks.count("unseen") === 1 ? "it" : "them"}</button>{/if}
    </li>
    {#if hunks.closed.length}
      <li>
        <strong>{hunks.closed.length}</strong>
        {hunks.closed.length === 1 ? "commit" : "commits"} not opened
        <button class="btn btn-quiet btn-sm" onclick={() => hunks.openCommit()}>Open the next</button>
      </li>
    {/if}
  </ul>
  {#if mine.length}
    <h3 class="section-label mt-4 mb-1">Your comments</h3>
    <div class="panel p-1.5"><ThreadLinks label="Your comments" threads={mine} onpick={(t) => void code.showThread(t)} /></div>
  {:else}
    <p class="mt-4 text-chrome-muted">You have no open comments for the agent.</p>
  {/if}
  <CheckReport {code} {openPage} />
  <div class="mt-4 flex justify-end gap-2"><EndButtons {code} /></div>
</section>
<div class="summary-change">{@render onChange()}</div>

<style>
  .summary {
    max-width: 640px;
    margin: 24px auto;
    padding: 0 18px;
    font-size: var(--text-sm);
  }
  /* As wide as what is above it, less what the boxes' own padding adds. */
  .summary-change {
    max-width: 628px;
    margin: 0 auto 24px;
  }
  .summary-counts {
    margin-top: 8px;
  }
  .summary-counts li {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 26px;
  }
</style>

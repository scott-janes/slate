<script lang="ts">
  // One comment of a code review with its replies: who wrote each, its text
  // as it was typed (never as HTML), Reply and Resolve. Away from its line
  // (or under a removed one beside the line that replaced it) it says which it is or was on, with that line as it read then, and when
  // it is outdated: the line was changed or removed since. A resolved one
  // is a single line until it is shown, a suggestion (`NBD:`) has a nit badge
  // and is calmer. A finding of check's says how bad it is, and is dimmed, with
  // Keep and Dismiss, until the user has decided.
  import CheckIcon from "@lucide/svelte/icons/check";
  import CommentBox from "./CommentBox.svelte";
  import type { CodeStore } from "./codeStore.svelte";
  import { undecided } from "./findings";
  import { type Thread, whereOf } from "./threads";

  interface Props {
    code: CodeStore;
    thread: Thread;
  }
  let { code, thread }: Props = $props();

  const comment = $derived(thread.comment);
  const box = $derived(code.replyBox(thread));
  /** What it is on, when its place doesn't say. */
  const where = $derived.by(() => {
    const on = thread.location;
    // Side by side it is under a row of two lines.
    if (on?.old && thread.row !== null && code.split) return whereOf(on);
    if (!on || thread.row !== null || (on.line === null && thread.file !== null)) return null;
    return thread.file === null && on.line !== null ? `${on.path}, ${whereOf(on)}` : whereOf(on);
  });
  let shown = $state(false);

  function resolve(resolved: boolean) {
    shown = false;
    void code.resolve(thread, resolved);
  }
  const folded = $derived(comment.resolved && !shown && !box);
  const deciding = $derived(undecided(comment));
  /** `you`, `claude`, `check`: the user is who reads this. */
  const said = $derived([{ by: comment.check ? "check" : "you", text: comment.text }, ...comment.replies]);
</script>

{#snippet mark()}
  {#if comment.check}<span class="pill shrink-0" title={comment.check === "hard" ? "It breaks a rule or a requirement" : "A judgement call"}>{comment.check}</span>{/if}
  {#if comment.nit}<span class="pill shrink-0" title="A suggestion: the agent may leave it, and it never holds up Approve">nit</span>{/if}
{/snippet}

<article class={["panel thread", comment.nit && "nit", deciding && "finding"]} aria-label="Comment: {comment.text.split('\n')[0]}" data-thread={thread.key}>
  {#if folded}
    <div class="thread-resolved">
      <CheckIcon size={14} strokeWidth={1.5} class="shrink-0" aria-hidden="true" />
      {@render mark()}
      <span class="truncate"><span class="sr-only">Resolved:{" "}</span>{comment.text}</span>
      <span class="flex-1"></span>
      <button class="btn btn-quiet btn-sm" onclick={() => (shown = true)}>Show</button>
    </div>
  {:else}
    {#if where}
      <div class="thread-where">
        <span class="font-mono">{where}</span>
        {#if thread.state === "outdated"}
          <span class="pill shrink-0" title="This line was changed or removed after the comment">outdated</span>
        {:else if thread.state === "elsewhere" && code.round.passed}
          <span class="shrink-0">{code.round.onlyNew ? "see Whole" : "see Since my last review"}</span>
        {/if}
        {#if comment.quote?.trim()}<code>{comment.quote}</code>{/if}
      </div>
    {/if}
    <ol>
      {#each said as s, i (i)}
        <li class="thread-said">
          <span class={["thread-by", s.by === "you" && "you"]}>{s.by}</span>
          {#if i === 0}{@render mark()}{/if}
          <p class="thread-text">{s.text}</p>
        </li>
      {/each}
    </ol>
    {#if box}
      <CommentBox {code} {box} />
    {:else}
      <div class="thread-actions">
        {#if deciding}
          <button class="btn btn-secondary btn-sm" data-action="code-review.keep" title="Make it your comment, which Request changes sends (gk)" onclick={() => void code.findings.decide(thread, true)}>Keep</button>
          <button class="btn btn-quiet btn-sm" data-action="code-review.dismiss" title="Resolve it, nothing to change (gx)" onclick={() => void code.findings.decide(thread, false)}>Dismiss</button>
        {/if}
        <button class="btn btn-quiet btn-sm" title={comment.check ? "Your reply keeps it too" : undefined} onclick={() => code.reply(thread)}>Reply</button>
        {#if !deciding}
          <button class="btn btn-quiet btn-sm" onclick={() => resolve(!comment.resolved)}>{comment.resolved ? "Reopen" : "Resolve"}</button>
        {/if}
        {#if comment.resolved}
          <span class="flex-1"></span>
          <button class="btn btn-quiet btn-sm" onclick={() => (shown = false)}>Hide</button>
        {/if}
      </div>
    {/if}
  {/if}
</article>

<style>
  .thread-resolved {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 32px;
    padding: 2px 6px 2px 12px;
    color: var(--chrome-muted);
    font-size: var(--text-xs);
  }
  .thread-where {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    padding: 6px 12px;
    border-bottom: var(--line);
    color: var(--chrome-muted);
    font-size: 11px;
  }
  .thread-where > span:first-child {
    flex: none;
    max-width: 50%;
    overflow-wrap: anywhere;
  }
  .thread-where > code {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: pre;
  }
  .thread-said {
    padding: 8px 12px 0;
  }
  .thread-by {
    color: var(--chips-agent);
    font-size: var(--text-xs);
    font-weight: 600;
  }
  .thread-by.you {
    color: var(--chrome-fg);
  }
  .thread-text {
    color: var(--chrome-fg);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .finding {
    border-style: dashed;
    background: transparent;
  }
  .nit .thread-said:first-child .thread-text,
  .finding .thread-said:first-child .thread-text {
    color: var(--chrome-muted);
  }
  .thread-actions {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px 6px 6px;
  }
</style>

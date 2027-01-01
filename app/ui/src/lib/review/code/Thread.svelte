<script lang="ts">
  // One comment of a code review with its replies: who wrote each, its text
  // as it was typed (never as HTML), Reply and Resolve. Away from its line
  // it says which it was on, with that line as it read then. A resolved one
  // is a single line until it is shown.
  import CheckIcon from "@lucide/svelte/icons/check";
  import CommentBox from "./CommentBox.svelte";
  import type { CodeStore } from "./codeStore.svelte";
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
    const on = comment.location;
    if (!on || thread.row !== null || (on.line === null && thread.file !== null)) return null;
    return thread.file === null && on.line !== null ? `${on.path}, ${whereOf(on)}` : whereOf(on);
  });
  let shown = $state(false);

  function resolve(resolved: boolean) {
    shown = false;
    void code.resolve(thread, resolved);
  }
  const folded = $derived(comment.resolved && !shown && !box);
  /** `you`, `claude`: the user is who reads this. */
  const said = $derived([{ by: "you", text: comment.text }, ...comment.replies]);
</script>

<article class="panel thread" aria-label="Comment: {comment.text.split('\n')[0]}" data-thread={thread.key}>
  {#if folded}
    <div class="thread-resolved">
      <CheckIcon size={14} strokeWidth={1.5} class="shrink-0" aria-hidden="true" />
      <span class="truncate"><span class="sr-only">Resolved:{" "}</span>{comment.text}</span>
      <span class="flex-1"></span>
      <button class="btn btn-quiet btn-sm" onclick={() => (shown = true)}>Show</button>
    </div>
  {:else}
    {#if where}
      <div class="thread-where">
        <span class="font-mono">{where}</span>
        {#if comment.quote?.trim()}<code>{comment.quote}</code>{/if}
      </div>
    {/if}
    <ol>
      {#each said as s, i (i)}
        <li class="thread-said">
          <span class={["thread-by", s.by === "you" && "you"]}>{s.by}</span>
          <p class="thread-text">{s.text}</p>
        </li>
      {/each}
    </ol>
    {#if box}
      <CommentBox {code} {box} />
    {:else}
      <div class="thread-actions">
        <button class="btn btn-quiet btn-sm" onclick={() => code.reply(thread)}>Reply</button>
        <button class="btn btn-quiet btn-sm" onclick={() => resolve(!comment.resolved)}>{comment.resolved ? "Reopen" : "Resolve"}</button>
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
  .thread-where > span {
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
  .thread-actions {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px 6px 6px;
  }
</style>

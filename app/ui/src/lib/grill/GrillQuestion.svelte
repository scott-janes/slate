<script lang="ts">
  // One grill question, as PLAN's answer split and WRITE's grill form show
  // it: its text, suggestion and notes, "rephrase requested" while its
  // `rephrase:` line is there, then either the answer box (open) with
  // Accept, Save and Rephrase, or its answer (ticked) with Reopen. Keys on
  // the answer box go to `onlinekey` (the grill keys, `keys.ts`).
  import { tick } from "svelte";
  import type { Question } from "../api";

  interface Props {
    question: Question;
    /** The draft answer. */
    draft: string;
    ondraft: (text: string) => void;
    /** The question in hand (the form marks it). */
    active?: boolean;
    /** A key on the answer box; true if taken. */
    onlinekey: (e: KeyboardEvent) => boolean;
    onaccept: () => void;
    onsave: () => void;
    onreopen: () => void;
    onrephrase: () => void;
  }

  let { question, draft, ondraft, active = false, onlinekey, onaccept, onsave, onreopen, onrephrase }: Props = $props();

  let box = $state<HTMLTextAreaElement>();

  /** Focuses the answer box; false when the question is ticked (there is none). */
  export async function focus(): Promise<boolean> {
    await tick();
    box?.focus();
    return !!box;
  }

  /** Whether the answer box has focus. */
  export function onLine(): boolean {
    return !!box && document.activeElement === box;
  }

  function key(e: KeyboardEvent) {
    if (onlinekey(e)) e.preventDefault();
  }

  /** `**Q2 — Which database?**` as `Which database?`. */
  const plain = (text: string) => text.replace(/\*\*/g, "").replace(/^Q\d+\s*[—–-]\s*/, "");
  const button = "rounded border border-chrome-border px-2 py-0.5 text-xs hover:bg-chrome-hover disabled:opacity-50";
</script>

<article
  class="space-y-1"
  aria-label="Question {question.id}"
  aria-current={active ? "true" : undefined}
  data-question={question.id}
  data-state={question.state}
>
  <p>
    <strong>{question.id}</strong>
    {plain(question.text)}
    {#if question.rephrase}
      <span class="ml-1 rounded px-1 text-xs" style:color="var(--chips-awaiting-you)" data-testid="rephrase-requested">rephrase requested</span>
    {/if}
  </p>
  {#if question.suggestion}
    <p class="text-chrome-muted">suggestion: {question.suggestion}</p>
  {/if}
  {#each question.notes as note, i (i)}
    <p class="text-xs text-chrome-muted">{note}</p>
  {/each}
  {#if question.state === "open"}
    <label class="flex items-start gap-2 rounded border border-chrome-border px-2 py-1">
      <span class="text-chrome-accent" aria-hidden="true">&gt;</span>
      <textarea
        class="min-w-0 flex-1 resize-none bg-transparent focus:outline-none"
        rows="1"
        aria-label="Answer {question.id}"
        bind:this={box}
        value={draft}
        oninput={(e) => ondraft(e.currentTarget.value)}
        onkeydown={key}
      ></textarea>
    </label>
    <div class="flex flex-wrap gap-2">
      <button class={button} disabled={!question.suggestion} onclick={onaccept}>Accept suggestion</button>
      <button class={button} onclick={onsave}>Save answer</button>
      <button class={button} onclick={onrephrase} disabled={question.rephrase}>Ask Claude to rephrase</button>
    </div>
  {:else}
    <p class="text-chrome-muted" role="note">
      {question.state === "accepted" ? "Suggestion accepted" : `Answered: ${question.answer}`}
    </p>
    <div class="flex gap-2">
      <button class={button} onclick={onreopen}>Reopen</button>
    </div>
  {/if}
</article>

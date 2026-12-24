<script lang="ts">
  // One grill question, as PLAN's answer split and WRITE's grill form show
  // it: its text, suggestion and notes, "rephrase requested" while its
  // `rephrase:` line is there, then either the answer box (open) with
  // Accept, Save and Rephrase, or its answer (ticked) with Reopen. Keys on
  // the answer box go to `onlinekey` (the grill keys, `keys.ts`).
  import { tick } from "svelte";
  import CheckIcon from "@lucide/svelte/icons/check";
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
    /** Moves on without answering (PLAN's split). */
    onskip?: () => void;
    /** How many questions the round has, for "Q3 of 7". */
    total?: number;
  }

  let { question, draft, ondraft, active = false, onlinekey, onaccept, onsave, onreopen, onrephrase, onskip, total }: Props = $props();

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

  /** The choices an `options: a | b | c` note offers (split on `|`, else `;`). */
  const options = $derived.by(() => {
    const note = question.notes.find((n) => /^options:/i.test(n));
    if (!note) return [];
    const list = note.replace(/^options:\s*/i, "");
    return (list.includes("|") ? list.split("|") : list.split(";")).map((o) => o.trim()).filter(Boolean);
  });
  const others = $derived(question.notes.filter((n) => !/^options:/i.test(n)));
  /** Whether `option` is the one Claude suggests. */
  const recommended = (option: string) =>
    !!question.suggestion && question.suggestion.toLowerCase().startsWith(option.toLowerCase());
</script>

<article
  class="grill-question"
  aria-label="Question {question.id}"
  aria-current={active ? "true" : undefined}
  data-question={question.id}
  data-state={question.state}
>
  <p class="font-mono text-[11px] tracking-wide text-chrome-muted uppercase">
    {total ? `${question.id} of ${total}` : question.id}
  </p>
  <h3 class="mt-1 text-[20px]/7 font-semibold text-chrome-fg">
    {plain(question.text)}
    {#if question.rephrase}
      <span class="pill pill-tinted ml-1 align-middle" style:--pill="var(--chips-awaiting-you)" data-testid="rephrase-requested">rephrase requested</span>
    {/if}
  </h3>
  {#if question.suggestion}
    <p class="mt-2 text-[14px]/6 text-chrome-muted">suggestion: {question.suggestion}</p>
  {/if}
  {#each others as note, i (i)}
    <p class="mt-1 text-xs text-chrome-muted">{note}</p>
  {/each}
  {#if options.length}
    <ol class="mt-4 space-y-2" aria-label="Options for {question.id}">
      {#each options as option, i (i)}
        <li>
          <button
            class={["grill-option", draft.trim() === option && "grill-option-chosen"]}
            disabled={question.state !== "open"}
            onclick={() => {
              ondraft(option);
              void focus();
            }}
          >
            <kbd aria-hidden="true">{i + 1}</kbd>
            <span class="flex-1 text-left">{option}</span>
            {#if recommended(option)}
              <span class="pill"><span class="dot" style:--dot="var(--chips-agent)"></span>Claude recommends</span>
            {/if}
          </button>
        </li>
      {/each}
    </ol>
  {/if}
  {#if question.state === "open"}
    <label class="mt-4 block">
      <span class="mb-1.5 block text-xs text-chrome-muted">Answer</span>
      <textarea
        class="field min-h-[72px] w-full resize-y"
        rows="2"
        aria-label="Answer {question.id}"
        placeholder={question.suggestion ? "Type an answer, or <c-y> to take the suggestion" : "Type an answer"}
        bind:this={box}
        value={draft}
        oninput={(e) => ondraft(e.currentTarget.value)}
        onkeydown={key}
      ></textarea>
    </label>
    <div class="mt-4 flex flex-wrap items-center gap-1">
      <button class="btn btn-primary" onclick={onsave}>Save and next <kbd aria-hidden="true">ctrl-s</kbd></button>
      <button class="btn btn-quiet" disabled={!question.suggestion} onclick={onaccept}>Accept suggestion <kbd aria-hidden="true">ctrl-y</kbd></button>
      {#if onskip}<button class="btn btn-quiet" onclick={onskip}>Skip <kbd aria-hidden="true">]q</kbd></button>{/if}
      <button class="btn btn-quiet" onclick={onrephrase} disabled={question.rephrase}>Ask Claude to rephrase <kbd aria-hidden="true">ctrl-c</kbd></button>
    </div>
  {:else}
    <p class="mt-4 flex items-center gap-2 text-[14px] text-chrome-muted" role="note">
      <CheckIcon size={14} strokeWidth={2} class="text-[var(--chips-done)]" aria-hidden="true" />
      {question.state === "accepted" ? "Suggestion accepted" : `Answered: ${question.answer}`}
    </p>
    <div class="mt-3 flex gap-2">
      <button class="btn btn-secondary btn-sm" onclick={onreopen}>Reopen <kbd aria-hidden="true">o</kbd></button>
    </div>
  {/if}
</article>

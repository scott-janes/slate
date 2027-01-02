<script lang="ts">
  // One grill question, as BOARD's answer split and WRITE's grill form show
  // it: its text, suggestion and notes, "rephrase requested" while its
  // `rephrase:` line is there, then either the answer box (open) with
  // Accept, Save and Rephrase on one line, or its answer (ticked) with
  // Reopen. The suggestion shows under "Claude suggests" with its `why:`
  // beneath, no raw labels. 1–9 on an empty answer box pick an option
  // (`pick`, also what BOARD's split calls off the box). Other keys on the
  // answer box go to `onlinekey` (the grill keys, `keys.ts`).
  import { tick } from "svelte";
  import CheckIcon from "@lucide/svelte/icons/check";
  import type { Question } from "../api";
  import { grillKeysOf } from "./keys";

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
    /** Moves on without answering (BOARD's split). */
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

  /** Picks option `n` (1-based) as the answer, then the answer box; false if there is none. */
  export function pick(n: number): boolean {
    const option = options[n - 1];
    if (!option || question.state !== "open") return false;
    ondraft(option);
    void focus();
    return true;
  }

  function key(e: KeyboardEvent) {
    // 1–9 on an empty answer box pick an option; with text they are typed.
    if (!e.ctrlKey && !e.metaKey && !e.altKey && /^[1-9]$/.test(e.key) && !draft.trim() && pick(Number(e.key))) {
      e.preventDefault();
      return;
    }
    if (onlinekey(e)) e.preventDefault();
  }

  /** `**Q2 — Which database?**` as `Which database?`. */
  const plain = (text: string) => text.replace(/\*\*/g, "").replace(/^Q\d+\s*[—–-]\s*/, "");

  /** The choices an `options: a | b | c` note offers (split on `|`, else `;`), each on one line however the note is wrapped. */
  const options = $derived.by(() => {
    const note = question.notes.find((n) => /^options:/i.test(n));
    if (!note) return [];
    const list = note.replace(/^options:\s*/i, "").replace(/\n/g, " ");
    return (list.includes("|") ? list.split("|") : list.split(";")).map((o) => o.trim()).filter(Boolean);
  });
  /** The suggestion's reason (`why:`), shown under it without its label. */
  const why = $derived(question.notes.find((n) => /^why:/i.test(n))?.replace(/^why:\s*/i, "") ?? null);
  const others = $derived(question.notes.filter((n) => !/^(options|why):/i.test(n)));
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
    <div class="grill-suggestion" data-testid="suggestion">
      <span class="section-label">Claude suggests</span>
      <p class="mt-1 text-[14px]/6 whitespace-pre-line text-chrome-fg">{question.suggestion}</p>
      {#if why}<p class="mt-1 text-xs whitespace-pre-line text-chrome-muted" data-testid="why">{why}</p>{/if}
    </div>
  {:else if why}
    <p class="mt-2 text-xs whitespace-pre-line text-chrome-muted" data-testid="why">{why}</p>
  {/if}
  {#each others as note, i (i)}
    <p class="mt-1 text-xs whitespace-pre-line text-chrome-muted">{note}</p>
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
              <span class="pill" title="The answer the grill suggests"><span class="dot" style:--dot="var(--chips-agent)"></span>Claude recommends</span>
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
    <div class="mt-4 flex flex-nowrap items-center gap-1 whitespace-nowrap" data-testid="grill-actions">
      <button class="btn btn-primary" onclick={onsave}>Save and next <kbd aria-hidden="true">{grillKeysOf("save")}</kbd></button>
      <button class="btn btn-quiet" disabled={!question.suggestion} onclick={onaccept}>Accept suggestion <kbd aria-hidden="true">{grillKeysOf("accept")}</kbd></button>
      {#if onskip}<button class="btn btn-quiet" onclick={onskip}>Skip <kbd aria-hidden="true">{grillKeysOf("next")}</kbd></button>{/if}
      <button class="btn btn-quiet" onclick={onrephrase} disabled={question.rephrase}>Ask Claude to rephrase <kbd aria-hidden="true">{grillKeysOf("rephrase")}</kbd></button>
    </div>
  {:else}
    <p class="mt-4 flex items-center gap-2 text-[14px] text-chrome-muted" role="note">
      <CheckIcon size={14} strokeWidth={2} class="text-[var(--chips-done)]" aria-hidden="true" />
      <span class="whitespace-pre-line">{question.state === "accepted" ? "Suggestion accepted" : `Answered: ${question.answer}`}</span>
    </p>
    <div class="mt-3 flex gap-2">
      <button class="btn btn-secondary btn-sm" onclick={onreopen}>Reopen <kbd aria-hidden="true">o</kbd></button>
    </div>
  {/if}
</article>

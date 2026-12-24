<script lang="ts">
  // The grill answer split, quickfix style: a bottom split under the Board
  // (which stays visible) showing one question of a grill round, its
  // suggestion and notes, and an answer line. On the answer line: <c-s> or
  // Enter saves the answer, <c-y> accepts the suggestion, <c-n>/<c-p> move
  // between questions, <esc> leaves it. Off it (normal): ]q [q move, i
  // goes back to the answer line, <c-s>/<c-y> as above, <esc> closes the
  // split. Answers go through slate-core's answer_grill.
  import { onMount, tick } from "svelte";
  import { api, type Card, type Question } from "../api";
  import { message } from "../pageSession.svelte";
  import { pageName } from "./board";

  interface Props {
    space: string;
    /** The grill round's Card. */
    card: Card;
    /** Closes the split; `notice` says why (the round is answered). */
    onclose: (notice?: string) => void;
    /** An answer was written: the Board reads again. */
    onanswered: () => void;
    report: (error: string | null) => void;
    /** Runs the answer as a core edit of the round's Page (`ModeContext.coreEdit`). */
    coreEdit: <T>(paths: string[], run: () => Promise<T>) => Promise<T | undefined>;
  }

  let { space, card, onclose, onanswered, report, coreEdit }: Props = $props();

  let questions = $state<Question[]>([]);
  let index = $state(0);
  let answer = $state("");
  let host = $state<HTMLElement>();
  let input = $state<HTMLInputElement>();
  /** `]` or `[` typed in normal mode, waiting for `q`. */
  let bracket: "]" | "[" | null = null;

  const question = $derived(questions[index] ?? null);
  const open = $derived(questions.filter((q) => q.state === "open").length);

  onMount(async () => {
    try {
      questions = await api.grillQuestions(space, card.path);
      index = Math.max(0, questions.findIndex((q) => q.state === "open"));
      await focus();
    } catch (e) {
      report(message(e));
      onclose();
    }
  });

  /** Focuses the answer line, or the split when the question is answered. */
  export async function focus() {
    await tick();
    if (input) input.focus();
    else host?.focus();
  }

  /** Whether `el` is in the split. */
  export function has(el: Element | null): boolean {
    return !!el && !!host?.contains(el);
  }

  /** Moves to the next (1) or previous (-1) question, staying on the answer line or off it. */
  function move(by: 1 | -1) {
    if (!questions.length) return;
    const onLine = !!input && document.activeElement === input;
    index = (index + by + questions.length) % questions.length;
    answer = "";
    if (onLine) void focus();
  }

  async function write(text: string | null) {
    const q = question;
    if (!q) return;
    try {
      const after = await coreEdit([card.path], () => api.answerGrill(space, card.path, q.id, text));
      if (!after) return;
      questions = after;
      report(null);
    } catch (e) {
      report(message(e));
      return;
    }
    answer = "";
    onanswered();
    const after = [...questions.slice(index + 1), ...questions.slice(0, index + 1)];
    const next = after.find((n) => n.state === "open");
    if (!next) {
      onclose(`${pageName(card.path)} answered`);
      return;
    }
    index = questions.indexOf(next);
    await focus();
  }

  function save() {
    if (question?.state !== "open") {
      report(`${question?.id ?? "This question"} is already answered`);
      return;
    }
    if (!answer.trim()) {
      report("Type an answer first, or <c-y> to accept the suggestion");
      return;
    }
    void write(answer);
  }

  function accept() {
    if (question?.state !== "open") {
      report(`${question?.id ?? "This question"} is already answered`);
      return;
    }
    if (!question.suggestion) {
      report(`${question.id} has no suggestion to accept; type an answer`);
      return;
    }
    void write(null);
  }

  /** Keys both on and off the answer line; true if taken. */
  function common(e: KeyboardEvent): boolean {
    if (!e.ctrlKey || e.metaKey || e.altKey) return false;
    if (e.key === "s") save();
    else if (e.key === "y") accept();
    else return false;
    return true;
  }

  /** A key in normal mode (the split has focus, not the answer line); true if taken. */
  export function key(e: KeyboardEvent): boolean {
    if (common(e)) return true;
    if (e.ctrlKey || e.metaKey || e.altKey) return false;
    if (bracket) {
      const by = bracket === "]" ? 1 : -1;
      bracket = null;
      if (e.key === "q") move(by);
      return true;
    }
    switch (e.key) {
      case "]":
      case "[":
        bracket = e.key;
        return true;
      case "i":
      case "a":
      case "Enter":
        void focus();
        return true;
      case "Escape":
        onclose();
        return true;
    }
    return false;
  }

  function inputKey(e: KeyboardEvent) {
    if (common(e)) {
      e.preventDefault();
    } else if (e.ctrlKey && (e.key === "n" || e.key === "p")) {
      e.preventDefault();
      move(e.key === "n" ? 1 : -1);
    } else if (e.key === "Enter") {
      e.preventDefault();
      save();
    } else if (e.key === "Escape") {
      e.preventDefault();
      host?.focus();
    }
  }

  /** `**Q2 — Which database?**` as `Which database?`. */
  const plain = (text: string) => text.replace(/\*\*/g, "").replace(/^Q\d+\s*[—–-]\s*/, "");
</script>

<section
  aria-label="Grill answers"
  tabindex="-1"
  class="shrink-0 border-t-2 border-chrome-border bg-chrome-sidebar px-4 py-2 text-sm focus:outline-none"
  style:border-top-color="var(--modes-plan)"
  bind:this={host}
>
  <header class="flex items-center gap-2 text-xs">
    <span class="font-semibold" style:color="var(--chips-awaiting-you)">{pageName(card.path)}</span>
    {#if question}<span class="text-chrome-muted">· {question.id} of {questions.length}</span>{/if}
    <span class="ml-auto text-chrome-muted" data-testid="grill-counts">
      {questions.length - open} answered · {open} open
    </span>
  </header>
  {#if question}
    <p class="mt-1"><strong>{question.id}</strong> {plain(question.text)}</p>
    {#if question.suggestion}
      <p class="text-chrome-muted">suggestion: {question.suggestion}</p>
    {/if}
    {#each question.notes as note, i (i)}
      <p class="text-xs text-chrome-muted">{note}</p>
    {/each}
    {#if question.state === "open"}
      <label class="mt-1 flex items-center gap-2 rounded border border-chrome-border px-2 py-1">
        <span class="text-chrome-accent" aria-hidden="true">&gt;</span>
        <input
          class="min-w-0 flex-1 bg-transparent focus:outline-none"
          aria-label="Answer {question.id}"
          bind:this={input}
          bind:value={answer}
          onkeydown={inputKey}
        />
      </label>
    {:else}
      <p class="mt-1 text-chrome-muted" role="note">
        {question.state === "accepted" ? "Suggestion accepted" : `Answered: ${question.answer}`}
      </p>
    {/if}
  {/if}
  <footer class="mt-1 flex flex-wrap gap-x-3 text-xs text-chrome-muted" aria-label="Grill keys">
    <span><kbd class="text-chrome-fg">]q</kbd> next</span>
    <span><kbd class="text-chrome-fg">[q</kbd> prev</span>
    <span><kbd class="text-chrome-fg">&lt;c-s&gt;</kbd> save answer</span>
    <span><kbd class="text-chrome-fg">&lt;c-y&gt;</kbd> accept suggestion</span>
    <span><kbd class="text-chrome-fg">&lt;esc&gt;</kbd> normal, again to close</span>
  </footer>
</section>

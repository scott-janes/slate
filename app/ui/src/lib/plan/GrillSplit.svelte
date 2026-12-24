<script lang="ts">
  // The grill answer split, quickfix style: a bottom split under the Board
  // (which stays visible) showing one question of a grill round, its
  // suggestion and notes, and an answer box. The keys are the grill keys
  // (`../grill/keys.ts`), shared with WRITE's grill form: on the answer box
  // <c-s> or Enter saves, <c-y> accepts the suggestion, <c-c> asks Claude to
  // rephrase, <c-n>/<c-p> move, <esc> leaves it; off it ]q [q move, i goes
  // back to the answer box, o reopens, gn copies "next", <esc> closes the
  // split. Writes go through slate-core (`GrillRound`).
  import { onMount, tick } from "svelte";
  import { api, type Card } from "../api";
  import GrillQuestion from "../grill/GrillQuestion.svelte";
  import { GRILL_HINTS, grillKeys } from "../grill/keys";
  import { nextCommand } from "../grill/next";
  import { GrillRound, type WriteResult } from "../grill/round.svelte";
  import { message } from "../pageSession.svelte";
  import { pageName } from "./board";

  interface Props {
    space: string;
    /** The Space's folder, for "Copy next". */
    root: string | null;
    /** The Space's Pages, to find the round's plan. */
    pages: readonly string[];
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

  let { space, root, pages, card, onclose, onanswered, report, coreEdit }: Props = $props();

  const round = new GrillRound({
    space: () => space,
    path: () => card.path,
    report: (e) => report(e),
    coreEdit: (paths, run) => coreEdit(paths, run),
    written: () => onanswered(),
  });
  let host = $state<HTMLElement>();
  let view = $state<ReturnType<typeof GrillQuestion>>();
  let notice = $state<string | null>(null);
  const question = $derived(round.question);

  onMount(async () => {
    try {
      round.set(await api.grillQuestions(space, card.path));
      round.firstOpen();
      await focus();
    } catch (e) {
      report(message(e));
      onclose();
    }
  });

  /** Focuses the answer box, or the split when the question is answered. */
  export async function focus() {
    await tick();
    if (!(await view?.focus())) host?.focus();
  }

  /** Whether `el` is in the split. */
  export function has(el: Element | null): boolean {
    return !!el && !!host?.contains(el);
  }

  async function reopen() {
    if ((await round.reopen()) !== "failed") await focus();
  }

  function move(by: 1 | -1) {
    const onLine = !!view?.onLine();
    round.move(by);
    if (onLine) void focus();
    else host?.focus();
  }

  /** After an answer: on to the next open question, or closed when none is left. */
  async function answered(result: Promise<WriteResult>) {
    const r = await result;
    if (r === "done") onclose(`${pageName(card.path)} answered`);
    else if (r === "written") await focus();
  }

  async function copyNext() {
    const command = nextCommand(root, card.path, pages);
    try {
      await api.setClipboardText(command);
      notice = `Copied: ${command}`;
      report(null);
    } catch (e) {
      report(message(e));
    }
  }

  const keys = grillKeys(() => ({
    next: () => move(1),
    prev: () => move(-1),
    save: () => void answered(round.save()),
    accept: () => void answered(round.accept()),
    rephrase: () => void round.rephrase(),
    reopen: () => void reopen(),
    "copy-next": () => void copyNext(),
    answer: () => void focus(),
    normal: () => host?.focus(),
    leave: () => onclose(),
  }));

  /** A key in normal mode (the split has focus, not the answer box); true if taken. */
  export function key(e: KeyboardEvent): boolean {
    return keys.normal(e);
  }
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
    {#if round.question}<span class="text-chrome-muted">· {round.question.id} of {round.questions.length}</span>{/if}
    {#if notice}<span class="text-chrome-muted" data-testid="grill-notice">{notice}</span>{/if}
    <span class="ml-auto text-chrome-muted" data-testid="grill-counts">
      {round.questions.length - round.open} answered · {round.open} open
    </span>
  </header>
  {#if question}
    <div class="mt-1">
      <GrillQuestion
        bind:this={view}
        {question}
        draft={round.drafts[question.id] ?? ""}
        ondraft={(text) => (round.drafts[question.id] = text)}
        onlinekey={(e) => keys.line(e)}
        onaccept={() => void answered(round.accept())}
        onsave={() => void answered(round.save())}
        onreopen={() => void reopen()}
        onrephrase={() => void round.rephrase()}
      />
    </div>
  {/if}
  <footer class="mt-1 flex flex-wrap gap-x-3 text-xs text-chrome-muted" aria-label="Grill keys">
    {#each GRILL_HINTS as [k, label] (k)}
      <span><kbd class="text-chrome-fg">{k}</kbd> {label}</span>
    {/each}
    <span><kbd class="text-chrome-fg">&lt;esc&gt;</kbd> normal, again to close</span>
  </footer>
</section>

<script lang="ts">
  // A grill round opened from the Board: it fills PLAN's main area (the
  // Board hidden until <esc> goes back), one question of the round at a
  // time with its suggestion and notes, and an answer box. The keys are the grill keys
  // (`../grill/keys.ts`), shared with WRITE's grill form: on the answer box
  // <c-s> or Enter saves, <c-y> accepts the suggestion, <c-c> asks Claude to
  // rephrase, <c-n>/<c-p> move, <esc> leaves it; off it ]q [q move, i goes
  // back to the answer box, o reopens, gn copies "next", <esc> closes the
  // split. Writes go through slate-core (`GrillRound`).
  import { onMount, tick } from "svelte";
  import { api, type Card } from "../api";
  import { grillControls } from "../grill/controls";
  import GrillQuestion from "../grill/GrillQuestion.svelte";
  import { GRILL_HINTS } from "../grill/keys";
  import { GrillRound } from "../grill/round.svelte";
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

  /** Whether the answer box had focus before a move: focus follows to the new question's. */
  let lineBeforeMove = false;

  const controls = grillControls(round, {
    root: () => root,
    pages: () => pages,
    path: () => card.path,
    moved: () => {
      if (lineBeforeMove) void focus();
      else host?.focus();
    },
    // After an answer: on to the next open question, or closed when none is left.
    answered: (r) => {
      if (r === "done") onclose(`${pageName(card.path)} answered`);
      else if (r === "written") void focus();
    },
    reopened: () => void focus(),
    focusAnswer: () => void focus(),
    focusView: () => host?.focus(),
    leave: () => onclose(),
    notice: (text) => (notice = text),
    report: (e) => report(e),
  });

  const keys = {
    normal: (e: KeyboardEvent) => {
      lineBeforeMove = false;
      return controls.keys.normal(e);
    },
    line: (e: KeyboardEvent) => {
      lineBeforeMove = !!view?.onLine();
      return controls.keys.line(e);
    },
  };

  /** A key in normal mode (the split has focus, not the answer box); true if taken. */
  export function key(e: KeyboardEvent): boolean {
    return keys.normal(e);
  }
</script>

<section
  aria-label="Grill answers"
  tabindex="-1"
  data-full="true"
  class="flex min-h-0 flex-1 flex-col border-t-2 border-chrome-border px-6 py-4 text-sm focus:outline-none"
  style:border-top-color="var(--modes-plan)"
  bind:this={host}
>
  <header class="flex items-center gap-2 border-b border-chrome-border pb-2 text-xs">
    <span class="font-semibold" style:color="var(--chips-awaiting-you)">{pageName(card.path)}</span>
    {#if round.question}<span class="text-chrome-muted">· {round.question.id} of {round.questions.length}</span>{/if}
    {#if notice}<span class="text-chrome-muted" data-testid="grill-notice">{notice}</span>{/if}
    <span class="ml-auto text-chrome-muted" data-testid="grill-counts">
      {round.questions.length - round.open} answered · {round.open} open
    </span>
  </header>
  {#if question}
    <div class="mx-auto mt-4 w-full max-w-3xl min-h-0 flex-1 overflow-y-auto">
      <GrillQuestion
        bind:this={view}
        {question}
        draft={round.drafts[question.id] ?? ""}
        ondraft={(text) => (round.drafts[question.id] = text)}
        onlinekey={(e) => keys.line(e)}
        onaccept={() => controls.run("accept")}
        onsave={() => controls.run("save")}
        onreopen={() => controls.run("reopen")}
        onrephrase={() => controls.run("rephrase")}
      />
    </div>
  {/if}
  <footer class="mt-2 flex flex-wrap gap-x-3 border-t border-chrome-border pt-2 text-xs text-chrome-muted" aria-label="Grill keys">
    {#each GRILL_HINTS as [k, label] (k)}
      <span><kbd class="text-chrome-fg">{k}</kbd> {label}</span>
    {/each}
    <span><kbd class="text-chrome-fg">&lt;esc&gt;</kbd> normal, again back to the Board</span>
  </footer>
</section>

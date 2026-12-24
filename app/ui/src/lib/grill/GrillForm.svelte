<script lang="ts">
  // WRITE's preview for a grill round Page: the round as a form. Each
  // question is a card (`GrillQuestion`, shared with PLAN's answer split)
  // with its suggestion, Accept, an answer box and Save; ticked questions
  // show their answer and can be reopened. "Copy next" (gn) copies what
  // continues the grill in Claude Code. The keys are the grill keys
  // (`keys.ts`); every write goes through slate-core (`GrillRound`) as a
  // core edit of the open Page, and the form follows the Page's text, so
  // edits in the raw editor show here too.
  import { tick, untrack } from "svelte";
  import type { GrillRound as RoundView } from "../api";
  import { grillControls } from "./controls";
  import GrillQuestion from "./GrillQuestion.svelte";
  import { GRILL_HINTS, type GrillAction } from "./keys";
  import { GrillRound, type WriteResult } from "./round.svelte";

  interface Props {
    space: string;
    /** The Space's folder, for "Copy next". */
    root: string | null;
    /** The Space's Pages, to find the round's plan. */
    pages: readonly string[];
    /** The round's Page. */
    path: string;
    /** The round as the Page's text reads now (slate-core). */
    view: RoundView;
    report: (error: string | null) => void;
    coreEdit: <T>(paths: string[], run: () => Promise<T>) => Promise<T | undefined>;
  }

  let { space, root, pages, path, view, report, coreEdit }: Props = $props();

  const round = new GrillRound({
    space: () => space,
    path: () => path,
    report: (e) => report(e),
    coreEdit: (paths, run) => coreEdit(paths, run),
  });
  let host = $state<HTMLElement>();
  const cards: Record<string, ReturnType<typeof GrillQuestion>> = $state({});
  let notice = $state<string | null>(null);
  let started = false;

  // Follow the Page's text: the core's writes and edits in the raw editor.
  $effect(() => {
    const questions = view.questions;
    untrack(() => {
      round.set(questions);
      if (!started) {
        started = true;
        round.firstOpen();
      }
    });
  });

  const name = $derived(path.split("/").pop()?.replace(/\.md$/, "") ?? path);

  /** Focuses the form (off the answer boxes). */
  export function focus() {
    host?.focus();
  }

  /** Whether `el` is in the form. */
  export function has(el: EventTarget | null): boolean {
    return el instanceof Node && !!host?.contains(el);
  }

  /** Focuses the answer box of the question in hand, or the form when it is ticked. */
  async function focusAnswer() {
    await tick();
    const q = round.question;
    if (!q || !(await cards[q.id]?.focus())) host?.focus();
  }

  function onLine(): boolean {
    const q = round.question;
    return !!q && !!cards[q.id]?.onLine();
  }

  /** Where the answer box had focus before a move, focus follows to the new question's. */
  let lineBeforeMove = false;

  async function moved() {
    await tick();
    const q = round.question;
    if (q) host?.querySelector(`[data-question="${q.id}"]`)?.scrollIntoView?.({ block: "nearest" });
    if (lineBeforeMove) await focusAnswer();
    else host?.focus();
  }

  function answered(r: WriteResult) {
    if (r === "done") {
      notice = "Every question is answered: the round is answered";
      host?.focus();
    } else if (r === "written") {
      notice = null;
      void focusAnswer();
    }
  }

  const controls = grillControls(round, {
    root: () => root,
    pages: () => pages,
    path: () => path,
    moved: () => void moved(),
    answered,
    reopened: () => {
      notice = null;
      void focusAnswer();
    },
    focusAnswer: () => void focusAnswer(),
    focusView: () => host?.focus(),
    notice: (text) => (notice = text),
    report: (e) => report(e),
  });

  const keys = {
    normal: (e: KeyboardEvent) => {
      lineBeforeMove = false;
      return controls.keys.normal(e);
    },
    line: (e: KeyboardEvent) => {
      lineBeforeMove = onLine();
      return controls.keys.line(e);
    },
  };

  /** Runs a grill action on the question in hand (the palette's grill commands); false if it has none. */
  export function run(action: GrillAction): boolean {
    lineBeforeMove = onLine();
    return controls.run(action);
  }

  /** A key while the form (not an answer box) has focus; true if taken. */
  export function key(e: KeyboardEvent): boolean {
    return keys.normal(e);
  }

  /** Makes question `i` the one in hand (a click on its card). */
  function take(i: number) {
    round.index = i;
  }
</script>

<section
  class="grill-form h-full overflow-y-auto px-6 py-4 text-sm focus:outline-none"
  aria-label="Grill round"
  tabindex="-1"
  data-testid="grill-form"
  bind:this={host}
>
  <header class="mb-3 flex flex-wrap items-center gap-2">
    <h2 class="font-semibold">{name}</h2>
    <span
      class="rounded px-1.5 text-xs"
      data-testid="grill-status"
      style:color={view.status === "answered" ? "var(--chips-in-progress)" : "var(--chips-awaiting-you)"}
    >
      {view.status}
    </span>
    <span class="text-xs text-chrome-muted" data-testid="grill-counts">
      {round.questions.length - round.open} answered · {round.open} open
    </span>
    <button
      class="ml-auto rounded border border-chrome-border px-2 py-0.5 text-xs hover:bg-chrome-hover"
      title="Copies what continues the grill in Claude Code"
      onclick={() => controls.run("copy-next")}
    >
      Copy next <kbd class="text-chrome-muted">gn</kbd>
    </button>
  </header>
  {#if notice}
    <p class="mb-2 text-xs text-chrome-muted" data-testid="grill-notice">{notice}</p>
  {/if}
  {#if !round.questions.length}
    <p class="text-chrome-muted">No questions yet. They are the round's top-level task lines.</p>
  {/if}
  <ol class="space-y-3">
    {#each round.questions as q, i (q.id)}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
      <li
        class={[
          "rounded border px-3 py-2",
          i === round.index ? "border-chrome-accent" : "border-chrome-border",
          q.state !== "open" && "opacity-80",
        ]}
        onclick={() => take(i)}
        onfocusin={() => take(i)}
      >
        <GrillQuestion
          bind:this={cards[q.id]}
          question={q}
          active={i === round.index}
          draft={round.drafts[q.id] ?? ""}
          ondraft={(text) => (round.drafts[q.id] = text)}
          onlinekey={(e) => keys.line(e)}
          onaccept={() => {
            take(i);
            controls.run("accept");
          }}
          onsave={() => {
            take(i);
            controls.run("save");
          }}
          onreopen={() => {
            take(i);
            controls.run("reopen");
          }}
          onrephrase={() => {
            take(i);
            controls.run("rephrase");
          }}
        />
      </li>
    {/each}
  </ol>
  <footer class="mt-3 flex flex-wrap gap-x-3 text-xs text-chrome-muted" aria-label="Grill keys">
    {#each GRILL_HINTS as [k, label] (k)}
      <span><kbd class="text-chrome-fg">{k}</kbd> {label}</span>
    {/each}
    <span><kbd class="text-chrome-fg">i</kbd> answer</span>
  </footer>
</section>

<script lang="ts">
  import FlameIcon from "@lucide/svelte/icons/flame";
  import CheckIcon from "@lucide/svelte/icons/check";
  import PlayIcon from "@lucide/svelte/icons/play";
  // WRITE's preview for a grill round Page: the round as a form. Each
  // question is a card (`GrillQuestion`, shared with BOARD's answer split)
  // with its suggestion, Accept, an answer box and Save. An answered
  // question folds to one line ("Qn <title> · accepted" / "· your answer:
  // …"), in hand or not: a click on the line, `l` or <cr> opens it up (its
  // answer and Reopen, `o`), and moving on folds it again. Open questions
  // stay open. With every question answered, everything folds under one
  // bar: "N/N answered · ▶ Send answers", or "Sent: the agent is carrying
  // on" while the run for the round's plan or `page:` is live
  // (`carryingOn`). "Copy next" (gn) copies what
  // continues the grill in Claude Code. The keys are the grill keys
  // (`keys.ts`); every write goes through slate-core (`GrillRound`) as a
  // core edit of the open Page, and the form follows the Page's text, so
  // edits in the raw editor show here too.
  import { tick, untrack } from "svelte";
  import type { GrillRound as RoundView } from "../api";
  import { grillControls } from "./controls";
  import GrillQuestion from "./GrillQuestion.svelte";
  import { GRILL_NAV_HINTS, type GrillAction, grillKeysOf } from "./keys";
  import KeyHints from "../KeyHints.svelte";
  import ContextMenu from "../ContextMenu.svelte";
  import { grillMenu } from "./menu";
  import { GrillRound, type WriteResult } from "./round.svelte";
  import { columnWord } from "../plan/board";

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
    /** "Send answers" (<c-cr>): the plan's agent continues; left out, there is no such button. */
    onsendanswers?: () => void;
    /** Why Send answers can't run (no agent set up), or null: the button shows, disabled, with this as its tooltip. */
    sendDisabled?: string | null;
    /** The run for the round's plan (or its `page:`) is live: the bar says the agent is carrying on. */
    carryingOn?: boolean;
  }

  let { space, root, pages, path, view, report, coreEdit, onsendanswers, sendDisabled = null, carryingOn = false }: Props = $props();

  const round = new GrillRound({
    space: () => space,
    path: () => path,
    report: (e) => report(e),
    coreEdit: (paths, run) => coreEdit(paths, run),
  });
  let host = $state<HTMLElement>();
  const cards: Record<string, ReturnType<typeof GrillQuestion>> = $state({});
  let notice = $state<string | null>(null);
  /** The answered question opened up (`l`, <cr>, a click) while it is in hand; moving on folds it. */
  let expanded = $state<string | null>(null);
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
    expanded = null;
    await tick();
    const q = round.question;
    if (q) host?.querySelector(`[data-question="${q.id}"]`)?.scrollIntoView?.({ block: "nearest" });
    if (lineBeforeMove) await focusAnswer();
    else host?.focus();
  }

  function answered(r: WriteResult) {
    if (r === "done") {
      notice = null;
      expanded = null;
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
    expand: () => {
      const q = round.question;
      if (!q || q.state === "open") return false;
      expanded = q.id;
      return true;
    },
    notice: (text) => (notice = text),
    report: (e) => report(e),
    carryingOn: () => carryingOn,
    sendAnswers: () => {
      if (sendDisabled) report(`Send answers: ${sendDisabled}`);
      else if (onsendanswers) onsendanswers();
      else report("Send answers needs the agent runner");
    },
    pick: (n) => {
      const q = round.questions[round.index];
      return !!q && !!cards[q.id]?.pick(n);
    },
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

  /** A key while the form (not an answer box) has focus; true if taken. <cr> on an answered question opens it up, as `l` does. */
  export function key(e: KeyboardEvent): boolean {
    const q = round.question;
    if (e.key === "Enter" && !e.ctrlKey && !e.metaKey && !e.altKey && q && q.state !== "open") return controls.run("expand");
    return keys.normal(e);
  }

  /** An answered question folds to one line unless it is opened up in hand. */
  const folded = (q: (typeof round.questions)[number], i: number) => q.state !== "open" && !(i === round.index && expanded === q.id);
  /** Every question is answered: the bar shows. */
  const allAnswered = $derived(round.questions.length > 0 && round.open === 0);
  /** `**Q2 — Which database?**` as `Which database?`. */
  const plain = (text: string) => text.replace(/\*\*/g, "").replace(/^Q\d+\s*[—–-]\s*/, "");
  /** What an answered question's line says: "accepted", or "your answer: …". */
  const answerOf = (q: (typeof round.questions)[number]) => (q.state === "accepted" ? "accepted" : `your answer: ${q.answer ?? ""}`);

  /** Makes question `i` the one in hand (a click on its card); another question folds what was opened up. */
  function take(i: number) {
    if (i !== round.index) expanded = null;
    round.index = i;
  }

  /** A right-click on a question: it is taken in hand, and its menu opens at the pointer. */
  let menu = $state<{ x: number; y: number } | null>(null);
  function questionMenu(e: MouseEvent, i: number) {
    // The answer box keeps the browser's own menu (cut, copy, paste).
    if ((e.target as HTMLElement | null)?.closest("textarea, input")) return;
    e.preventDefault();
    take(i);
    menu = { x: e.clientX, y: e.clientY };
  }
</script>

<section
  class="grill-form h-full overflow-y-auto px-8 py-6 focus:outline-none"
  aria-label="Grill round"
  tabindex="-1"
  data-testid="grill-form"
  bind:this={host}
>
  <header class="mx-auto mb-5 flex max-w-[720px] flex-wrap items-center gap-3">
    <FlameIcon size={14} strokeWidth={1.5} class="text-[var(--chips-priority-2)]" aria-hidden="true" />
    <h2 class="pane-title">{name}</h2>
    <span class="pill" data-testid="grill-status" title="The round's status">
      <span class="dot" style:--dot={view.status === "answered" ? "var(--chips-done)" : "var(--chips-awaiting-you)"}></span>{view.status === "answered" ? "Answered" : columnWord(view.status)}
    </span>
    <span class="grill-progress" aria-hidden="true"><span style:width="{round.questions.length ? ((round.questions.length - round.open) / round.questions.length) * 100 : 0}%"></span></span>
    <span class="text-xs text-chrome-muted" data-testid="grill-counts">
      {round.questions.length - round.open} answered · {round.open} open
    </span>
    <button
      class="btn btn-quiet btn-sm ml-auto"
      title="Copies what continues the grill in Claude Code"
      onclick={() => controls.run("copy-next")}
    >
      Copy next <kbd aria-hidden="true">gn</kbd>
    </button>
  </header>
  {#if allAnswered}
    <div class="card grill-bar mx-auto mb-3 flex max-w-[720px] items-center gap-3" role="status" aria-label="Round answered">
      <CheckIcon size={14} strokeWidth={2} class="shrink-0 text-[var(--chips-done)]" aria-hidden="true" />
      <span class="text-[13px] font-medium">{round.questions.length}/{round.questions.length} answered</span>
      {#if carryingOn}
        <span class="text-[13px] text-chrome-muted">· Sent: the agent is carrying on</span>
      {:else if onsendanswers}
        <span class="ml-auto" title={sendDisabled ?? "The plan's agent session continues the grill with your answers"}>
          <button class="btn btn-primary btn-sm" disabled={!!sendDisabled} onclick={() => controls.run("send-answers")}>
            <PlayIcon size={11} strokeWidth={2} aria-hidden="true" />Send answers <kbd aria-hidden="true">{grillKeysOf("send-answers")}</kbd>
          </button>
        </span>
      {/if}
    </div>
  {/if}
  {#if notice}
    <p class="mx-auto mb-3 max-w-[720px] text-xs text-chrome-muted" data-testid="grill-notice">{notice}</p>
  {/if}
  {#if !round.questions.length}
    <p class="empty-state mx-auto max-w-[720px]">No questions yet. They are the round's top-level task lines.</p>
  {/if}
  <ol class="mx-auto max-w-[720px] space-y-3">
    {#each round.questions as q, i (q.id)}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
      <li
        class={["card grill-card", folded(q, i) ? "grill-card-folded" : "p-5", i === round.index && "grill-card-current", q.state !== "open" && "opacity-80"]}
        onclick={() => take(i)}
        onfocusin={() => take(i)}
        oncontextmenu={(e) => questionMenu(e, i)}
      >
        {#if folded(q, i)}
          <article
            class="contents"
            aria-label="Question {q.id}"
            aria-current={i === round.index ? "true" : undefined}
            data-question={q.id}
            data-state={q.state}
            data-collapsed="true"
          >
            <button
              type="button"
              class="grill-folded"
              data-action="grill.expand"
              title="Open it up (l, <cr>)"
              onclick={() => {
                take(i);
                controls.run("expand");
              }}
            >
              <CheckIcon size={14} strokeWidth={2} class="shrink-0 text-[var(--chips-done)]" aria-hidden="true" />
              <span class="shrink-0 font-mono text-[11px] text-chrome-muted">{q.id}</span>
              <span class="min-w-0 truncate font-medium text-chrome-fg">{plain(q.text)}</span>
              <span class="ml-auto min-w-0 shrink truncate text-chrome-muted">· {answerOf(q)}</span>
            </button>
          </article>
        {:else}
        <GrillQuestion
          bind:this={cards[q.id]}
          question={q}
          total={round.questions.length}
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
        {/if}
      </li>
    {/each}
  </ol>
  <footer class="mx-auto mt-4 flex max-w-[720px] flex-wrap gap-x-4 gap-y-1 text-[11px] text-chrome-muted" aria-label="Grill keys">
    <KeyHints hints={GRILL_NAV_HINTS} />
  </footer>
  {#if menu && round.questions[round.index]}
    <ContextMenu
      label="Question menu: {round.questions[round.index].id}"
      items={grillMenu(round.questions[round.index], (a) => controls.run(a))}
      x={menu.x}
      y={menu.y}
      onclose={() => {
        menu = null;
        host?.focus();
      }}
    />
  {/if}
</section>

<script lang="ts">
  // A grill round opened from the Board: it fills BOARD's main area (the
  // Board hidden until <esc> goes back), one question of the round at a
  // time with its suggestion and notes, and an answer box. The keys are the grill keys
  // (`../grill/keys.ts`), shared with WRITE's grill form: on the answer box
  // <c-s> or Enter saves, <c-y> accepts the suggestion, <c-c> asks Claude to
  // rephrase, <c-n>/<c-p> move, <esc> leaves it; off it ]q [q move, i goes
  // back to the answer box, o reopens, gn copies "next", <esc> closes the
  // split. Writes go through slate-core (`GrillRound`). Once every
  // question is answered it offers Send answers, or says the agent is
  // carrying on while the run for the round's plan is live.
  import { onMount, tick } from "svelte";
  import { api, type Card } from "../api";
  import { grillControls } from "../grill/controls";
  import GrillQuestion from "../grill/GrillQuestion.svelte";
  import { GRILL_NAV_HINTS, grillKeysOf } from "../grill/keys";
  import KeyHints from "../KeyHints.svelte";
  import ContextMenu from "../ContextMenu.svelte";
  import { grillMenu } from "../grill/menu";
  import { pressFrom } from "../press";
  import { GrillRound } from "../grill/round.svelte";
  import { message } from "../pageSession.svelte";
  import { pageName } from "./board";
  import { footerHints } from "../keymap";
  import CheckIcon from "@lucide/svelte/icons/check";
  import FlameIcon from "@lucide/svelte/icons/flame";
  import PlayIcon from "@lucide/svelte/icons/play";
  import { type AgentStore, NOT_CONNECTED } from "../agent/agents.svelte";
  import { frontmatterFields } from "../frontmatter";

  /** `**Q2 — Which database?**` as `Which database?`, for the rail. */
  const railText = (text: string) => text.replace(/\*\*/g, "").replace(/^Q\d+\s*[—–-]\s*/, "");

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
    /**
     * The window's agent runner: given, an answered round stays open to
     * offer Send answers (<c-cr>), disabled while no agent is set up, or says
     * the agent is carrying on while the run for its plan or `page:` is live.
     */
    agents?: AgentStore;
  }

  let { space, root, pages, card, onclose, onanswered, report, coreEdit, agents }: Props = $props();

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
  /** The round's `page:` (a round about an Inbox page), read when it opens. */
  let roundPage = $state<string | null>(null);
  const allAnswered = $derived(round.questions.length > 0 && round.open === 0);
  const carryingOn = $derived(!!agents?.carryingOn(space, card.path, roundPage));
  const sendDisabled = $derived(agents?.connected === false ? NOT_CONNECTED : null);

  onMount(async () => {
    try {
      round.set(await api.grillQuestions(space, card.path));
      roundPage = frontmatterFields(await api.readPage(space, card.path)).page?.value || null;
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

  /** A right-click on a question: it is taken in hand, and its menu opens at the pointer. */
  let menu = $state<{ x: number; y: number } | null>(null);
  function questionMenu(e: MouseEvent, i: number) {
    // The answer box keeps the browser's own menu (cut, copy, paste).
    if ((e.target as HTMLElement | null)?.closest("textarea, input")) return;
    e.preventDefault();
    round.index = i;
    menu = { x: e.clientX, y: e.clientY };
  }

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
      if (r === "done" && carryingOn) host?.focus();
      else if (r === "done" && agents) {
        notice = "Every question is answered: Send answers (<c-cr>) lets the agent continue";
        host?.focus();
      } else if (r === "done") onclose(`${pageName(card.path)} answered`);
      else if (r === "written") void focus();
    },
    reopened: () => void focus(),
    focusAnswer: () => void focus(),
    focusView: () => host?.focus(),
    leave: () => onclose(),
    notice: (text) => (notice = text),
    report: (e) => report(e),
    carryingOn: () => carryingOn,
    sendAnswers: () => {
      if (sendDisabled) return report(`Send answers: ${sendDisabled}`);
      if (!agents) return report("Send answers needs the agent runner");
      void agents.sendAnswers(space, card.path);
      onclose("Answers sent: the agent picks up the round");
    },
    pick: (n) => view?.pick(n) ?? false,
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

  /** A key in normal mode (the split has focus, not the answer box); true if taken. 1–9 pick an option. */
  export function key(e: KeyboardEvent): boolean {
    if (!e.ctrlKey && !e.metaKey && !e.altKey && /^[1-9]$/.test(e.key) && view?.pick(Number(e.key))) return true;
    return keys.normal(e);
  }
</script>

<section
  aria-label="Grill answers"
  tabindex="-1"
  data-full="true"
  class="flex min-h-0 flex-1 flex-col focus:outline-none"
  bind:this={host}
>
  <header class="flex h-12 shrink-0 items-center gap-3 border-b border-chrome-border px-5">
    <FlameIcon size={14} strokeWidth={1.5} class="text-[var(--chips-priority-2)]" aria-hidden="true" />
    <span class="text-[13px] font-semibold" data-testid="grill-title">{card.title}</span>
    <span class="truncate text-xs text-chrome-muted">{card.group ?? ""}</span>
    {#if notice}<span class="text-xs text-chrome-muted" data-testid="grill-notice">{notice}</span>{/if}
    <span class="ml-auto flex items-center gap-3">
      {#if allAnswered && carryingOn}
        <span class="text-xs text-chrome-muted" role="status" aria-label="Round answered">Sent: the agent is carrying on</span>
      {:else if allAnswered && agents}
        <span title={sendDisabled ?? "The plan's agent session continues the grill with your answers"}>
          <button class="btn btn-primary btn-sm" disabled={!!sendDisabled} onclick={() => controls.run("send-answers")}><PlayIcon size={11} strokeWidth={2} aria-hidden="true" />Send answers <kbd aria-hidden="true">{grillKeysOf("send-answers")}</kbd></button>
        </span>
      {/if}
      <span class="grill-progress" aria-hidden="true"><span style:width="{round.questions.length ? ((round.questions.length - round.open) / round.questions.length) * 100 : 0}%"></span></span>
      <span class="font-mono text-[11px] text-chrome-muted" data-testid="grill-counts">
        <span class="sr-only">{round.questions.length - round.open} answered · {round.open} open</span>
        <span aria-hidden="true">{round.questions.length - round.open}/{round.questions.length}</span>
      </span>
      <button type="button" class="btn btn-quiet btn-sm ml-3" onclick={(e) => pressFrom(e.currentTarget, "<esc>")}>Back to the Board <kbd>&lt;esc&gt;</kbd></button>
    </span>
  </header>
  <div class="flex min-h-0 flex-1">
    <nav aria-label="Questions" class="w-[260px] shrink-0 overflow-y-auto border-r border-chrome-border p-2">
      <ol class="space-y-0.5">
        {#each round.questions as q, i (q.id)}
          <li>
            <button
              class="grill-rail-item"
              aria-current={i === round.index ? "true" : undefined}
              onclick={() => {
                round.index = i;
                void focus();
              }}
              oncontextmenu={(e) => questionMenu(e, i)}
            >
              <span class="font-mono text-[11px] text-chrome-muted">{q.id}</span>
              <span class="min-w-0">
                <span class="block truncate text-[13px] font-medium">{railText(q.text)}</span>
                <span class="block truncate text-[11px] text-chrome-muted">
                  {q.state === "open" ? "open" : q.state === "accepted" ? (q.suggestion ?? "accepted") : q.answer}
                </span>
              </span>
              {#if q.state === "open"}
                <span class="dot justify-self-center" style:--dot="var(--color-chrome-muted)" aria-label="open"></span>
              {:else}
                <CheckIcon size={14} strokeWidth={2} class="text-[var(--chips-done)]" aria-label="answered" />
              {/if}
            </button>
          </li>
        {/each}
      </ol>
    </nav>
    {#if question}
      <div class="min-h-0 flex-1 overflow-y-auto px-16 py-12" role="presentation" oncontextmenu={(e) => questionMenu(e, round.index)}>
        <div class="max-w-[720px]">
          <GrillQuestion
            bind:this={view}
            {question}
            total={round.questions.length}
            draft={round.drafts[question.id] ?? ""}
            ondraft={(text) => (round.drafts[question.id] = text)}
            onlinekey={(e) => keys.line(e)}
            onaccept={() => controls.run("accept")}
            onsave={() => controls.run("save")}
            onskip={() => controls.run("next")}
            onreopen={() => controls.run("reopen")}
            onrephrase={() => controls.run("rephrase")}
          />
        </div>
      </div>
    {/if}
  </div>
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
  <footer class="hint-footer" aria-label="Grill keys">
    <KeyHints hints={footerHints([...GRILL_NAV_HINTS, ["<esc>", "back to the Board"]], 7)} />
  </footer>
</section>

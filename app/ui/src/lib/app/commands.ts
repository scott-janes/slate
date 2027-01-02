// The window's commands that aren't moves of its own: running an agent on
// the open Page, the palette's run and window commands, the weekly review,
// REVIEW's entry points and saving a pasted image.
import { formatPage } from "../format";
import { tick } from "svelte";
import { api, type AgentKind, type RunMode, type TicketRun } from "../api";
import { base64Of } from "../images";
import { message } from "../pageSession.svelte";
import { windowCommands } from "../picker/commands";
import { fuzzySource } from "../picker/source";
import type { Command } from "../picker/sources";
import { leaderKeysOf } from "./menus";
import { fileToProject, openSwitcher } from "./overlays";
import type { AppWindow } from "./window.svelte";
import { heldReason } from "../plan/guard";

/**
 * SPC t w (and INSIGHTS' Weekly review): writes this week's review page
 * through the core, never over one that is there, and opens it in WRITE.
 */
export async function weeklyReview(w: AppWindow) {
  const name = w.space?.name;
  if (!name) return;
  try {
    const review = await api.weeklyReview(name);
    if (review.created) await w.reloadSpace();
    await w.openFromView(review.path);
    w.toasts.info(review.created ? `Wrote this week's review: ${review.path}` : `This week's review is already there: opened it as it is`);
  } catch (e) {
    w.toasts.error(message(e));
  }
}

/** SPC =, the WRITE header's Format: the open Page tidied by prettier (`lib/format.ts`), as one edit. */
export async function formatOpenPage(w: AppWindow) {
  const editor = w.editorPane;
  if (!w.session.page || !editor) {
    w.toasts.info("Format works on the Page open in WRITE: open one first");
    return;
  }
  try {
    const before = editor.text();
    const tidy = await formatPage(before);
    if (editor.text() !== before) return; // Typed on meanwhile: the next Format tidies that.
    if (!editor.applyText(tidy)) w.toasts.info("Already formatted");
  } catch (e) {
    w.toasts.error(`Couldn't format: ${message(e)}`);
  }
}

/** SPC g d: REVIEW's diff side by side or inline (in REVIEW): the code review that is open, else the Pages'. */
export function toggleInline(w: AppWindow) {
  if (w.mode !== "review") {
    void w.setMode("review");
    return;
  }
  if (w.codeShown) w.code.split = !w.code.split;
  else w.review.inline = !w.review.inline;
}

/** SPC g v: the code review that is open in its next style. */
export function nextStyle(w: AppWindow) {
  if (w.mode === "review" && w.codeShown) w.code.styles.next();
  else w.toasts.info("This goes from Diff to Hunks to Tour in a code review: open one first");
}

/** SPC g g: the Space's full log, in REVIEW's sidebar. */
export async function showHistory(w: AppWindow) {
  await w.setMode("review");
  w.sidebarOpen = true;
  await tick();
  w.sidebar?.showSource("history");
  void tick().then(() => w.sidebar?.focus());
}

/** The Board's review action: REVIEW on that Page. */
export async function reviewPage(w: AppWindow, path: string) {
  w.code.close();
  await w.setMode("review");
  await w.review.select(path);
}

/** The code review of a built ticket or plan (its card's action, its row in REVIEW's sidebar): REVIEW on that, its keys at hand. */
export async function reviewCode(w: AppWindow, path: string) {
  w.review.showing = null;
  w.review.comparing = null;
  const opened = w.code.open(path);
  await w.setMode("review");
  w.viewHost?.focus();
  await opened;
}

/**
 * A plan card's Review first: REVIEW on the first pending change of a spec
 * or ticket in that plan (what the review gate holds it for), else on
 * REVIEW's own first.
 */
export async function reviewPlan(w: AppWindow, plan: string) {
  const space = w.space?.name;
  const entries = space ? await api.reviewList(space).catch(() => []) : [];
  const held = entries.find((e) => e.state === "pending" && e.plan === plan && e.path !== plan);
  if (held) return reviewPage(w, held.path);
  w.code.close();
  await w.setMode("review");
}

/** A pasted or dropped image: saved beside the open Page through the core; its link, or null (and why). */
export async function saveImage(w: AppWindow, file: File): Promise<string | null> {
  const name = w.space?.name;
  const path = w.session.page?.path;
  if (!name || !path) return null;
  const subtype = file.type.replace(/^image\//, "").toLowerCase();
  const ext = subtype === "jpeg" ? "jpg" : subtype;
  try {
    const link = await api.saveImage(name, path, ext, await base64Of(file));
    w.toasts.error(null);
    return link;
  } catch (e) {
    w.toasts.error(message(e));
    return null;
  }
}

/**
 * Runs the open Page's next sw step with `agent` (else the default), in
 * `mode` (else the step's): SPC a a, ⌘↵, SPC a s, the header's Run button.
 * Refused (saying why) while the in-progress guard holds it, unless
 * `anyway` (Build anyway).
 */
export async function runAgent(w: AppWindow, agent: AgentKind | null, mode: RunMode | null = null, anyway = false) {
  // In BOARD, SPC a a, ⌘↵ and SPC a s run the Board's selected card (R), not the Page last open in WRITE.
  if (w.mode === "plan" && mode === null) {
    if (w.modeView?.runSelected?.(agent)) return;
    w.toasts.error("Select a card to run it");
    return;
  }
  const name = w.space?.name;
  const path = w.session.page?.path;
  if (!name || !path) {
    w.toasts.error("Open a Page to run an agent on it");
    return;
  }
  const held = anyway ? null : heldReason(w.openStep?.guard);
  if (held) {
    w.toasts.error(held);
    return;
  }
  // On a plan whose Ticket Run Plan is parallel or continuous, Run is that run (as the Run button says).
  if (!anyway && mode === null && (path === "plan.md" || path.endsWith("/plan.md"))) {
    const run = await api.ticketRunPlan(name, path).catch(() => null);
    if (run && run.mode !== "one") return runPlan(w, agent, run);
  }
  // A first run gives the Page (or its plan) a `uid:`: through coreEdit, so
  // the open Page shows it in place instead of conflicting on the next save.
  await w.session.coreEdit([path], () => w.agents.run(name, path, agent, mode, anyway));
}

/** Run on a plan whose Ticket Run Plan is parallel or continuous ("Run 3 in parallel", "Run 4 in order"): what `runAgent` does there. */
async function runPlan(w: AppWindow, agent: AgentKind | null, run: TicketRun) {
  const name = w.space?.name;
  const path = w.session.page?.path;
  if (!name || !path) return;
  await w.session.flush();
  await w.agents.runPlan(name, path, agent, run);
}

/** Run with options… (SPC a o, the Run button's ▾, WRITE's ⋯): on a plan, opens the modal at its best run. */
export async function runOptions(w: AppWindow) {
  const name = w.space?.name;
  const path = w.session.page?.path;
  if (!name || !path || !(path === "plan.md" || path.endsWith("/plan.md"))) return void w.toasts.error("Open a plan to run it with options");
  await w.session.flush();
  try {
    w.runOptions = { space: name, path, options: await api.ticketRunOptions(name, path) };
  } catch (e) {
    w.toasts.error(message(e));
  }
}

/** Build in a worktree (the Run button's ▾): the open ticket in its own worktree, terminal and session. */
export async function runWorktree(w: AppWindow) {
  const name = w.space?.name;
  const path = w.session.page?.path;
  if (!name || !path) return void w.toasts.error("Open a ticket to build it in a worktree");
  // The ticket gets a `uid:` for its own session: through coreEdit, as a run's plan does.
  await w.session.coreEdit([path], () => w.agents.runWorktree(name, path));
}

/** SPC a s: pick the agent (a Telescope list), then run. */
export function pickAgent(w: AppWindow) {
  w.showPicker(
    fuzzySource({
      title: "Run with",
      noun: "agents",
      placeholder: "Agent",
      items: () => [
        { id: "claude", text: "Claude Code", detail: "claude" },
        { id: "opencode", text: "OpenCode", detail: "opencode" },
        { id: "t3", text: "T3 Code", detail: "t3" },
      ],
      open: (item) => void runAgent(w, item.id as AgentKind),
    }),
  );
}

export function toggleAgentPanel(w: AppWindow) {
  w.agents.open = !w.agents.open;
  void tick().then(() => (w.agents.open ? w.agentPanel?.focus() : w.focusMain()));
}

/** The palette's run commands: the Run button's label (slate-core's) with SPC a a's keys, and the plan's Sessions. */
function runCommands(w: AppWindow): Command[] {
  const keys = leaderKeysOf(w, "agent-run");
  const list: Command[] = [];
  // In BOARD the Run names (and runs) the Board's selection, else the open Page's step.
  const step = w.mode === "plan" ? (w.modeView?.selectedRun?.() ?? null) : (w.openStep?.label ?? null);
  if (step)
    list.push({
      id: "run-next-step",
      label: `Run ▸ ${step}`,
      keys: keys ? [keys] : [],
      ready: true,
      run: () => void runAgent(w, null),
    });
  const page = w.session.page?.path;
  const space = w.space;
  if (space && page && /(^|\/)plan\.md$/.test(page))
    list.push({ id: "plan-sessions", label: "Sessions of this plan", keys: [], ready: true, run: () => w.agents.openSessions(space.name, page) });
  return list;
}

/** The palette's commands beyond the leader and global actions. */
export function extraCommands(w: AppWindow): Command[] {
  return [
    ...runCommands(w),
    ...windowCommands({
      openKeybindings: () => void w.openSettings("keybindings", false),
      fileToProject: () => fileToProject(w, w.session.page?.path ?? null),
      openSwitcher: () => openSwitcher(w),
      toggleFrontmatter: () => (w.showFrontmatter = !w.showFrontmatter),
      newPage: () => w.pickers.newPage(),
      page: () => w.session.page?.path ?? null,
      files: w.files,
      runGrill: (action) => w.mode === "write" && !!w.info.grillRound && !!w.grillForm?.run(action),
      ask: (next) => w.ask(next),
      closePrompt: () => w.closePrompt(),
      report: (e) => w.toasts.error(e),
    }),
  ];
}

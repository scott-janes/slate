// Rough stand-ins for slate-core's rules over the fake's Pages (the real
// ones are tested in Rust): grill questions, Cards, Page cards, the next
// step, Jira, pipelines and stacks, the Board's linked cards, frontmatter edits.
import { type AgentKind, type Card, type NextStep, type PageAction, type PageColumn, type Pipeline, type Question, type StackTicket, type Stage, type StageId, type WaveIssue } from "../lib/api";
import { agentShort } from "../lib/agent/names";
import { attributesOf, titleOf } from "../lib/chips";
import { FAKE_TODAY } from "./defaults";

export function front(text: string, key: string): string | null {
  const m = /^---\n([\s\S]*?)\n---/.exec(text);
  const line = m?.[1].split("\n").find((l) => l.startsWith(`${key}:`));
  return line ? line.slice(key.length + 1).trim() : null;
}

/**
 * The line after the last one that carries on the bullet on line `at`: those
 * indented deeper, up to a blank line; under a note, up to a deeper bullet;
 * under a suggestion, up to one with a key of its own.
 */
export function bulletEnd(lines: string[], at: number): number {
  const indent = (l: string) => l.length - l.trimStart().length;
  const key = /^\s+[-*+] +(suggestion|answer):/.exec(lines[at])?.[1];
  const stop = key === "answer" ? /^(?!)/ : key ? /^\s+[-*+] +(answer|rephrase|why|options):/ : /^\s+[-*+] /;
  let end = at + 1;
  while (end < lines.length && lines[end].trim() && indent(lines[end]) > indent(lines[at]) && !stop.test(lines[end])) end++;
  return end;
}

/** The grill questions of a round's text: its top-level task lines and their nested bullets. */
export function fakeQuestions(text: string): Question[] {
  const lines = text.split("\n");
  const out: Question[] = [];
  lines.forEach((line, i) => {
    const m = /^[-*+] \[( |x|X)\] (.*)$/.exec(line);
    if (!m) return;
    const q: Question = {
      id: /^\*\*Q(\d+)/.exec(m[2]) ? `Q${/^\*\*Q(\d+)/.exec(m[2])![1]}` : `Q${out.length + 1}`,
      text: m[2],
      state: "open",
      suggestion: null,
      answer: "",
      notes: [],
      rephrase: false,
      line: i + 1,
    };
    for (let j = i + 1; j < lines.length && /^\s+\S/.test(lines[j]); j++) {
      const bullet = /^\s+[-*+] +(.*)$/.exec(lines[j]);
      if (!bullet) continue;
      const end = bulletEnd(lines, j);
      const c = [bullet[1], ...lines.slice(j + 1, end)].map((l) => l.trim()).join("\n");
      if (c.startsWith("suggestion:")) q.suggestion = c.slice(11).trim() || null;
      else if (c.startsWith("answer:")) q.answer = c.slice(7).trim();
      else if (c.startsWith("rephrase:")) q.rephrase = true;
      else q.notes.push(c.trim());
      j = end - 1;
    }
    if (m[1] !== " ") q.state = q.answer ? "answered" : "accepted";
    out.push(q);
  });
  return out;
}

/** The day after the fake's today. */
export const FAKE_TOMORROW = "2026-12-25";

/** Rough stand-in for the core's Card parsing (tested in Rust): every Card of a Page. */
export function fakeCards(space: string, path: string, text: string): Card[] {
  const type = front(text, "type");
  const project = /^[Pp]rojects\/([^/]+)\//.exec(path)?.[1] ?? front(text, "project");
  const kind = type === "grill-round" ? "grill" : type;
  const lines = text.split("\n");
  const cards: Card[] = [];
  if (type === "grill-round") {
    const questions = fakeQuestions(text);
    const open = questions.filter((q) => q.state === "open").length;
    const status = front(text, "status") ?? (questions.length && !open ? "answered" : "awaiting-you");
    const number = /(?:^|\/)round-(\d+)\.md$/.exec(path)?.[1];
    const heading = number
      ? `round ${Number(number)}`
      : (lines.find((l) => l.startsWith("# "))?.slice(2).trim() ?? path.replace(/\.md$/, ""));
    const statusLine = lines.findIndex((l) => l.startsWith("status:"));
    cards.push({
      id: `${path}:${statusLine + 1}:round`,
      space,
      path,
      line: statusLine + 1,
      title: `${heading}: ${open} of ${questions.length} open`,
      done: status === "answered",
      status,
      project,
      kind,
      agent: "claude",
      priority: null,
      done_date: front(text, "done"),
      due: null,
      group: null,
      personal: false,
      round: { open, total: questions.length },
    });
  }
  const todoList = path === "todo.md";
  let group: string | null = null;
  lines.forEach((line, i) => {
    if (todoList && /^#{1,6} /.test(line)) group = line.replace(/^#+ /, "").trim();
    if (type === "grill-round" && /^[-*+] /.test(line)) return;
    const task = /^\s*[-*+] \[( |x|X)\]/.exec(line);
    if (!task) return;
    const attrs = Object.fromEntries(attributesOf(line).map((a) => [a.key, a.value]));
    if (todoList) attrs.status ??= "todo";
    if (!attrs.status) return;
    const text = line.replace(/^\s*[-*+] \[.\] ?/, "");
    cards.push({
      id: `${path}:${i + 1}:${line}`,
      space,
      path,
      line: i + 1,
      title: titleOf(text),
      done: task[1] !== " ",
      status: attrs.status,
      project: attrs.project ?? project,
      kind: attrs.kind ?? kind,
      agent: attrs.agent ?? "claude",
      priority: /^[123]$/.test(attrs.priority ?? "") ? (Number(attrs.priority) as 1 | 2 | 3) : null,
      done_date: attrs.done ?? null,
      due: attrs.due ?? null,
      group: todoList ? group : null,
      personal: todoList || attrs.status === "todo",
      round: null,
    });
  });
  return cards;
}

export const byPriority = (a: Card, b: Card) => (a.priority ?? 9) - (b.priority ?? 9);

/** The core's old `state:` table (status.rs, tested in Rust): the column an old word reads as. */
const OLD_COLUMNS: Record<string, PageColumn> = {
  draft: "awaiting-you",
  review: "awaiting-you",
  grilling: "doing",
  grilled: "todo",
  specced: "todo",
  ready: "todo",
  todo: "todo",
  doing: "doing",
  "in-progress": "doing",
  active: "doing",
  blocked: "blocked",
  paused: "blocked",
  done: "done",
  moved: "done",
};
const COLUMN_NAMES = ["awaiting-you", "todo", "doing", "blocked", "done"];
const STAGE_WORDS = ["draft", "grilling", "grilled", "specced", "ready", "moved"];

/** Rough stand-in for the core's `status::read`: a Page's column (from `status:`, else an old `state:`) and stage. */
export function fakeStatus(path: string, text: string): { column: PageColumn; named: boolean; stage: string | null } {
  const type = front(text, "type");
  const kind = type ?? (path === "plan.md" || path.endsWith("/plan.md") ? "plan" : null);
  const status = front(text, "status");
  const card = ["plan", "spec", "ticket", "grill-round"].includes(kind ?? "") || status !== null;
  const oldStatus = status && !COLUMN_NAMES.includes(status) && status !== "answered" && OLD_COLUMNS[status] ? status : null;
  const old = front(text, "state") ?? oldStatus;
  const oldColumn = old && card ? (OLD_COLUMNS[old] ?? "todo") : undefined;
  const oldStage =
    old === null ? null : !card ? old : kind === "plan" && old === "ready" ? "specced" : STAGE_WORDS.includes(old) || !OLD_COLUMNS[old] ? old : null;
  const read = (v: string | null) => (v === "answered" ? "done" : v && COLUMN_NAMES.includes(v) ? (v as PageColumn) : v ? OLD_COLUMNS[v] : undefined);
  const column = read(status) ?? oldColumn;
  return { column: column ?? "todo", named: !!column, stage: front(text, "stage") ?? oldStage };
}

/** Rough stand-in for the core's `status::migrate`: an old `state:` line becomes `status:`/`stage:` where it stood. */
export function fakeMigrate(path: string, text: string): string {
  if (front(text, "state") === null) return text;
  const { column, named, stage } = fakeStatus(path, text);
  const lines = [
    ...(front(text, "status") === null && named ? [`status: ${column}`] : []),
    ...(front(text, "stage") === null && stage ? [`stage: ${stage}`] : []),
  ];
  return text.replace(/^state:.*\n/m, lines.map((l) => `${l}\n`).join(""));
}

/** Rough stand-in for the core's `status::label`: a Page's stage, else its status word. */
export function fakeLabel(path: string, text: string): string | null {
  const read = fakeStatus(path, text);
  return read.stage ?? (read.named ? read.column : front(text, "status"));
}

/** Rough stand-in for the core's Page cards (tested in Rust): the Page card a Page is, if any. */
export function fakePageCard(space: string, path: string, text: string): Card | null {
  if (path === "todo.md") return null;
  const type = front(text, "type");
  const status = front(text, "status");
  const planMd = path === "plan.md" || path.endsWith("/plan.md");
  if (!["plan", "spec", "ticket", "grill-round"].includes(type ?? "") && !(planMd && !type) && !status) return null;
  const questions = type === "grill-round" ? fakeQuestions(text) : null;
  const roundStatus = questions ? (status ?? (questions.length && questions.every((q) => q.state !== "open") ? "answered" : "awaiting-you")) : status;
  const read = fakeStatus(path, text);
  const column: PageColumn = questions ? (roundStatus === "answered" ? "done" : ((roundStatus as PageColumn) ?? "todo")) : read.column;
  const stage = read.stage;
  const lines = text.split("\n");
  const tasks = lines.filter((l) => /^\s*[-*+] \[( |x|X)\]/.test(l));
  const progress = questions
    ? { open: questions.filter((q) => q.state === "open").length, total: questions.length }
    : { open: tasks.filter((l) => /\[ \]/.test(l)).length, total: tasks.length };
  const priority = front(text, "priority");
  const kind = type === "grill-round" ? "grill" : (type ?? (planMd ? "plan" : null));
  const title = lines.find((l) => l.startsWith("# "))?.slice(2).trim() ?? path.slice(path.lastIndexOf("/") + 1, -3);
  const stem = path.slice(path.lastIndexOf("/") + 1, -3);
  const ticketId = kind === "ticket" ? (front(text, "id") ?? /^(TICK-\d+)/.exec(stem)?.[1] ?? null) : null;
  const action: PageAction | null =
    column !== "awaiting-you"
      ? null
      : kind === "grill"
        ? { kind: "answer", label: `Answer ${progress.open} question${progress.open === 1 ? "" : "s"}` }
        : kind === "spec" && stage !== "ready"
          ? { kind: "approve", label: "Approve spec" }
          : kind === "ticket"
            ? { kind: "review", label: `Review ${ticketId ?? title}` }
            : kind === "plan"
              ? { kind: "open", label: "Review plan" }
              : { kind: "open", label: "Open page" };
  return {
    id: path,
    space,
    path,
    line: 1,
    title,
    done: column === "done",
    // The Board's line-Card column id: Doing is `in-progress` there.
    status: column === "doing" ? "in-progress" : column,
    project: /^[Pp]rojects\/([^/]+)\//.exec(path)?.[1] ?? front(text, "project"),
    kind,
    agent: front(text, "agent") ?? "claude",
    priority: /^[123]$/.test(priority ?? "") ? (Number(priority) as 1 | 2 | 3) : null,
    done_date: front(text, "done"),
    due: null,
    group: null,
    personal: false,
    round: questions ? progress : null,
    page: {
      column,
      type,
      status,
      stage,
      progress,
      action,
      plan: front(text, "plan"),
      plan_title: null,
      tickets: null,
      rolled_up: false,
      jira: kind === "plan" ? fakeJira(text) : null,
      // slate-core's linked_page_cards: no step beside a human action, except a draft plan's (Grill).
      run:
        (action && !(kind === "plan" && stage === "draft")) || column === "done" || kind === "grill"
          ? null
          : fakeRunLabel(fakeNextStep(path, text)),
      since: front(text, "since"),
      age_days: fakeAgeDays(front(text, "since")),
      blocked_reason: column === "blocked" ? front(text, "blocked_reason") : null,
      building: column === "doing" ? (front(text, "building")?.replace(/ \S*$/, "") ?? null) : null,
    },
  };
}

/** Days from `since` to the fake's today (slate-core also falls back to the file's last change; not faked). */
function fakeAgeDays(since: string | null): number | null {
  if (!since) return null;
  return Math.round((Date.parse(FAKE_TODAY) - Date.parse(since)) / 86_400_000);
}

/** Rough stand-in for slate-core's `next_step` (Copy for agent's mapping, tested in Rust), or null when the Page has none. */
export function fakeNextStep(path: string, text: string, agent: AgentKind = "claude"): NextStep | null {
  const type = front(text, "type");
  const read = fakeStatus(path, text);
  // The size rule (a grilled plan's size: small builds, anything else is specced) is a copy for the UI tests;
  // the real one is slate-core's next_step, tested in core/tests/for_claude.rs and core/tests/run_labels.rs.
  const grilled = front(text, "size") === "small" ? "build" : "spec";
  const plan =
    type === "plan" && read.column !== "done"
      ? ({ draft: "grill", grilling: "grill", grilled, specced: "tickets" } as Record<string, string>)[read.stage ?? ""]
      : undefined;
  const byType: Record<string, string> = { "grill-round": "grill", spec: "tickets", ticket: "build", handoff: "pickup" };
  const command = plan ?? (type === "plan" ? undefined : byType[type ?? ""]) ?? (/^[Ii]nbox\//.test(path) ? "triage" : null);
  if (!command) return null;
  const step = ({ grill: "Grill", spec: "Write spec", build: "Build", tickets: "Make tickets", pickup: "Pick up", triage: "Triage" } as Record<string, string>)[command];
  const stem = path.slice(path.lastIndexOf("/") + 1, -3);
  const ticket = type === "ticket" ? (front(text, "id") ?? /^(TICK-\d+)/.exec(stem)?.[1] ?? null) : null;
  return {
    command,
    step,
    label: ticket ? `${step} ${ticket}` : `${step} with ${agentShort(agent)}`,
    agent,
    // T3 Code has no terminal mode: slate always runs it headless (OpenCode is always a terminal).
    mode: agent === "t3" ? "headless" : agent === "opencode" || command === "build" || command === "pickup" ? "terminal" : "headless",
  };
}

/** A Page card's run label, as the core's `PageCard::run_label`: the step, with a ticket's id on its Build. */
const fakeRunLabel = (next: NextStep | null) => (next ? (next.label.startsWith(`${next.step} TICK-`) ? next.label : next.step) : null);

/** Rough stand-in for the core's Jira badge (tested in Rust): `ticket:`, `ticket_type:` and the first link in `## Ticket`. */
export function fakeJira(text: string) {
  const key = front(text, "ticket");
  if (!key) return null;
  const section = /\n## Ticket\n([\s\S]*?)(\n## |$)/.exec(text)?.[1] ?? "";
  return { key, type: front(text, "ticket_type"), url: /(https?:\/\/[^\s)>\]]+)/.exec(section)?.[1] ?? null };
}

/** The `plan.md` of the deepest plan folder holding `path`, among `here`'s Pages. */
function fakePlanOf(here: Record<string, string>, path: string): string | null {
  let folder = path.slice(0, Math.max(0, path.lastIndexOf("/")));
  for (;;) {
    const plan = folder ? `${folder}/plan.md` : "plan.md";
    if (plan in here) return plan;
    if (!folder) return null;
    folder = folder.slice(0, Math.max(0, folder.lastIndexOf("/")));
  }
}

/** A plan's Pages as the core sorts them (rough stand-in; the rules are tested in Rust). */
function fakePlanParts(here: Record<string, string>, path: string) {
  const plan = fakePlanOf(here, path);
  if (!plan) throw `\`${path}\` isn't in a plan (a folder holding a plan.md)`;
  const folder = plan.slice(0, -"plan.md".length);
  const stem = (p: string) => p.slice(p.lastIndexOf("/") + 1, -3);
  const heading = (p: string) => here[p].split("\n").find((l) => l.startsWith("# "))?.slice(2).trim() ?? stem(p);
  const parts = Object.keys(here)
    .filter((p) => p.startsWith(folder) && p !== plan && fakePlanOf(here, p) === plan)
    .sort()
    .flatMap((p) => {
      const type = front(here[p], "type");
      const inside = p.slice(folder.length);
      const part =
        type === "grill-round"
          ? "round"
          : type === "ticket" || (!type && inside.startsWith("tickets/"))
            ? "ticket"
            : type === "spec" || (!type && inside.startsWith("spec/"))
              ? "spec"
              : type === "review" || (!type && inside.startsWith("reviews/"))
                ? "review"
                : null;
      if (!part) return [];
      const id = front(here[p], "id") ?? /^(TICK-\d+)/.exec(stem(p))?.[1] ?? stem(p);
      return [{ path: p, part, title: heading(p), stem: stem(p), id, state: fakeLabel(p, here[p]), column: fakeStatus(p, here[p]).column }];
    });
  return { plan, parts, title: heading(plan) };
}

/** Rough stand-in for the core's pipeline (tested in Rust). */
export function fakePipeline(here: Record<string, string>, path: string): Pipeline {
  const { plan, parts, title } = fakePlanParts(here, path);
  const items: Record<StageId, Stage["items"]> = { idea: [], grill: [], spec: [], tickets: [], build: [], check: [], done: [] };
  const planState = fakeLabel(plan, here[plan]);
  items.idea.push({ path: plan, title, label: title, state: planState, open: null });
  for (const p of parts) {
    const open = (t: string) => t.split("\n").filter((l) => /^\s*[-*+] \[ \]/.test(l)).length;
    if (p.part === "round") {
      const qs = fakeQuestions(here[p.path]);
      const o = qs.filter((q) => q.state === "open").length;
      items.grill.push({ path: p.path, title: p.title, label: p.stem, state: front(here[p.path], "status") ?? (o ? "awaiting-you" : "answered"), open: o });
    } else if (p.part === "spec") items.spec.push({ path: p.path, title: p.title, label: p.stem, state: p.state, open: null });
    else if (p.part === "review") items.check.push({ path: p.path, title: p.title, label: p.stem, state: p.state, open: open(here[p.path]) });
    else {
      const stage: StageId = p.column === "done" ? "done" : ["doing", "awaiting-you"].includes(p.column) ? "build" : "tickets";
      items[stage].push({ path: p.path, title: p.title, label: p.id, state: p.state, open: null });
    }
  }
  const ids: StageId[] = ["idea", "grill", "spec", "tickets", "build", "check", "done"];
  const later = (i: number) => ids.slice(i + 1).some((id) => items[id].length);
  const stages: Stage[] = ids.map((id, i) => {
    const has = items[id].length > 0;
    const state: Stage["state"] =
      id === "idea"
        ? later(i) ? "done" : "active"
        : !has
          ? later(i) ? "skipped" : "waiting"
          : id === "grill" || id === "check"
            ? items[id].some((x) => (x.open ?? 0) > 0) ? "active" : "done"
            : "active";
    return { id, label: id.charAt(0).toUpperCase() + id.slice(1), state, items: items[id] };
  });
  const total = items.tickets.length + items.build.length + items.done.length;
  return { plan, title, state: planState, jira: fakeJira(here[plan]), stages, tickets: total ? { done: items.done.length, total } : null };
}

/** Rough stand-in for slate-core's waves (tested in Rust): each open ticket's wave, or why it has none. */
export function fakeWaves(tickets: { id: string; done: boolean; blocked_by: string[] }[]): Map<string, { wave: number | null; wave_issue: WaveIssue | null }> {
  const byId = new Map(tickets.map((t) => [t.id, t]));
  const out = new Map<string, { wave: number | null; wave_issue: WaveIssue | null }>();
  const visit = (id: string, path: string[]): { wave: number | null; wave_issue: WaveIssue | null } => {
    const known = out.get(id);
    if (known) return known;
    const at = path.indexOf(id);
    if (at >= 0) return { wave: null, wave_issue: { kind: "cycle", ids: path.slice(at).sort() } };
    const t = byId.get(id)!;
    // As the core: a loop first, then a missing blocker, then waiting on a ticket with no wave.
    const missing = t.blocked_by.filter((b) => !byId.has(b));
    let high = 0;
    const waits: string[] = [];
    let cycle: WaveIssue | null = null;
    for (const b of t.blocked_by.filter((b) => byId.has(b) && !byId.get(b)!.done)) {
      const w = visit(b, [...path, id]);
      if (w.wave !== null) high = Math.max(high, w.wave);
      else if (w.wave_issue?.kind === "cycle" && w.wave_issue.ids.includes(id)) cycle = w.wave_issue;
      else waits.push(b);
    }
    const r: { wave: number | null; wave_issue: WaveIssue | null } = cycle
      ? { wave: null, wave_issue: cycle }
      : missing.length
        ? { wave: null, wave_issue: { kind: "missing", ids: missing.sort() } }
        : waits.length
          ? { wave: null, wave_issue: { kind: "waits", ids: waits.sort() } }
          : { wave: high + 1, wave_issue: null };
    if (!path.length || r.wave_issue?.kind !== "cycle") out.set(id, r);
    return r;
  };
  for (const t of tickets) if (!t.done) out.set(t.id, visit(t.id, []));
  return out;
}

/** Rough stand-in for the core's stack (tested in Rust): each ticket after its `blocked_by`. */
export function fakeStack(here: Record<string, string>, path: string): StackTicket[] {
  const tickets = fakePlanParts(here, path).parts.filter((p) => p.part === "ticket");
  const list = (p: string) =>
    (front(here[p], "blocked_by") ?? "").replace(/[[\]]/g, "").split(",").map((x) => x.trim()).filter(Boolean);
  const byId = new Map(tickets.map((t) => [t.id, t]));
  const depth = new Map<string, number>();
  const out: StackTicket[] = [];
  const visit = (t: (typeof tickets)[number], seen: Set<string>) => {
    if (depth.has(t.id) || seen.has(t.id)) return;
    seen.add(t.id);
    let d = 0;
    for (const b of list(t.path)) {
      const bt = byId.get(b);
      if (!bt) continue;
      visit(bt, seen);
      d = Math.max(d, (depth.get(b) ?? -1) + 1);
    }
    depth.set(t.id, d);
    const blockers = list(t.path);
    out.push({
      path: t.path,
      id: t.id,
      title: t.title,
      state: t.state,
      column: fakeStatus(t.path, here[t.path]).column,
      branch: front(here[t.path], "branch"),
      blocked_by: blockers.filter((b) => byId.has(b)),
      missing: blockers.filter((b) => !byId.has(b)),
      depth: d,
      wave: null,
      wave_issue: null,
    });
  };
  for (const t of tickets) visit(t, new Set());
  const waves = fakeWaves(tickets.map((t) => ({ id: t.id, done: fakeStatus(t.path, here[t.path]).column === "done", blocked_by: list(t.path) })));
  for (const t of out) Object.assign(t, waves.get(t.id) ?? { wave: null, wave_issue: null });
  return out;
}

/** The fake's This week: since Monday (its today is Thursday 2026-12-24), todos and Page cards alike. */
export const DONE_SINCE = "2026-12-21";

/** Whether `_config.md`'s row of project `slug` says `on` under `Code review` (slate-core's `project_row`). */
function codeReviewOn(map: string, slug: string | null): boolean {
  const rows = map.split("\n").filter((l) => l.startsWith("|")).map((l) => l.split("|").slice(1, -1).map((c) => c.trim()));
  const [at, name] = ["Code review", "Slug"].map((h) => rows[0]?.indexOf(h) ?? -1);
  return rows.some((r) => r[name] === slug && r[at]?.toLowerCase() === "on");
}

/**
 * Rough stand-in for the core's Board rule (tested in Rust): every Page card
 * of a Space, linked to its plan (`plan:` naming a plan folder, else the
 * plan folder it is in), grill rounds titled after it, plans counting their
 * tickets, and rolled-up ones marked.
 */
export function fakeLinkedCards(space: string, here: Record<string, string>): Card[] {
  const cards = Object.keys(here)
    .sort()
    .flatMap((path) => fakePageCard(space, path, here[path]) ?? []);
  const plans = cards.filter((c) => c.path === "plan.md" || c.path.endsWith("/plan.md"));
  // A built ticket or plan (`review_head:`) of a project with Code review on.
  for (const c of cards) {
    if (!["ticket", "plan"].includes(c.kind ?? "") || c.page!.column !== "awaiting-you" || !front(here[c.path], "review_head")) continue;
    if (!codeReviewOn(here["_config.md"] ?? "", c.project)) continue;
    c.page!.action = { kind: "code-review", label: c.kind === "plan" ? "Review the code" : `Review ${c.title.split(":")[0]}'s code` };
  }
  const folder = (p: Card) => p.path.slice(0, -"plan.md".length);
  const seen: Record<string, number> = {};
  for (const c of cards) {
    const key = c.page!.plan;
    c.page!.plan = null;
    if (!["ticket", "grill", "spec"].includes(c.kind ?? "") || plans.includes(c)) continue;
    const plan =
      plans.find((p) => key && folder(p).replace(/\/$/, "").split("/").pop() === key) ??
      plans.filter((p) => c.path.startsWith(folder(p))).sort((a, b) => b.path.length - a.path.length)[0];
    if (!plan) continue;
    c.page!.plan = plan.path;
    c.page!.plan_title = plan.title;
    if (c.kind === "grill") {
      seen[plan.path] = (seen[plan.path] ?? 0) + 1;
      const n = front(here[c.path], "round") ?? /(\d+)\.md$/.exec(c.path)?.[1];
      c.title = `Grill: ${plan.title} #${n ? Number(n) : seen[plan.path]}`;
      c.page!.rolled_up = c.done && plan.done;
    }
    if (c.kind === "ticket" || c.kind === "spec") c.page!.rolled_up = c.page!.column === "todo" || c.page!.column === "done";
    if (c.kind === "ticket") {
      const r = (plan.page!.tickets ??= { open: 0, total: 0, tickets: [] });
      r.total++;
      if (!c.done) r.open++;
      const stem = c.path.slice(c.path.lastIndexOf("/") + 1, -3);
      r.tickets.push({
        path: c.path,
        id: front(here[c.path], "id") ?? /^(TICK-\d+)/.exec(stem)?.[1] ?? c.title,
        title: c.title,
        stage: c.page!.stage,
        column: c.page!.column,
        group: "next",
        priority: c.priority ?? null,
        blocked_by: ids(front(here[c.path], "blocked_by")),
        wave: null,
        wave_issue: null,
      });
    }
  }
  // Rough stand-in for slate-core's rollup.rs (tested in Rust): open blockers, groups, then priority and id.
  for (const plan of plans) {
    const r = plan.page!.tickets;
    if (!r) continue;
    const open = new Set(r.tickets.filter((t) => t.column !== "done").map((t) => t.id));
    const waves = fakeWaves(r.tickets.map((t) => ({ id: t.id, done: t.column === "done", blocked_by: t.blocked_by })));
    for (const t of r.tickets) {
      Object.assign(t, waves.get(t.id) ?? { wave: null, wave_issue: null });
      t.blocked_by = t.blocked_by.filter((b) => open.has(b));
      t.group =
        t.column === "doing" ? "doing"
        : t.column === "awaiting-you" ? "awaiting-you"
        : t.column === "done" ? "done"
        : t.column === "todo" && !t.blocked_by.length ? "next"
        : "blocked";
    }
    const order = ["doing", "awaiting-you", "next", "blocked", "done"];
    const num = (id: string) => Number(/(\d+)$/.exec(id)?.[1] ?? Infinity);
    r.tickets.sort((a, b) => order.indexOf(a.group) - order.indexOf(b.group) || (a.priority ?? 9) - (b.priority ?? 9) || num(a.id) - num(b.id) || a.id.localeCompare(b.id));
  }
  // The folder outranks the stage (slate-core's for_claude): a plan with tickets builds (a specced one without makes them), their spec has no step.
  for (const c of cards) {
    const plan = c.page!.plan ? cards.find((p) => p.path === c.page!.plan) : plans.includes(c) ? c : null;
    if (!plan?.page!.tickets?.total || !c.page!.run) continue;
    if (c === plan) {
      // Its Build names the lowest-numbered ready ticket (the build takes them in order).
      const num = (id: string) => Number(/(\d+)$/.exec(id)?.[1] ?? Infinity);
      const next = c.page!.tickets!.tickets.filter((t) => t.group === "next").sort((a, b) => num(a.id) - num(b.id))[0];
      c.page!.run = next ? `Build ${next.id}` : "Build";
    }
    if (c.kind === "spec") c.page!.run = null;
  }
  // slate-core's linked_page_cards: a plan whose spec is its own card (not rolled up) has no step yet.
  for (const plan of plans) {
    if (plan.page!.run === "Make tickets" && cards.some((c) => c.kind === "spec" && !c.page!.rolled_up && c.page!.plan === plan.path)) plan.page!.run = null;
  }
  return cards;
}

/** A frontmatter list (`[TICK-001, TICK-002]`) as its items. */
const ids = (value: string | null): string[] => (value ?? "").replace(/[[\]]/g, "").split(",").map((x) => x.trim()).filter(Boolean);

/** Sets frontmatter `key: value` in a Page's text, or adds it last (as the core does). */
export function setFront(text: string, key: string, value: string): string {
  const m = /^---\n([\s\S]*?\n)?---\n/.exec(text);
  if (!m) return `---\n${key}: ${value}\n---\n${text}`;
  const body = m[1] ?? "";
  const re = new RegExp(`^${key}:.*$`, "m");
  const next = re.test(body) ? body.replace(re, `${key}: ${value}`) : `${body}${key}: ${value}\n`;
  return `---\n${next}---\n${text.slice(m[0].length)}`;
}

export function removeFront(text: string, key: string): string {
  const m = /^---\n([\s\S]*?\n)?---\n/.exec(text);
  if (!m) return text;
  const body = (m[1] ?? "").replace(new RegExp(`^${key}:.*\n`, "m"), "");
  return `---\n${body}---\n${text.slice(m[0].length)}`;
}

/** Sets `[key: value]` on a line, in place or at the end (as the core does). */
export function setAttr(line: string, key: string, value: string): string {
  const re = new RegExp(`\\[${key}: [^\\]]*\\]`);
  return re.test(line) ? line.replace(re, `[${key}: ${value}]`) : `${line} [${key}: ${value}]`;
}

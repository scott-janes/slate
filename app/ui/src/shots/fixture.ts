// The screenshot harness's Space (`make shots`): a chalk-like Space with
// plans, specs, tickets, grill rounds, todos and notes, so every screen has
// realistic content to show. Not used by the tests.
import type { AgentRun, AgentSessionInfo, InsightItem, Insights, LiveSession, Presence, PrStatus, RepoStatus, TranscriptTurn } from "../lib/api";
import type { FakeOptions } from "../test-fakes";
import { emptyInsights, spaceInfo } from "../test-fakes";

const V1 = "projects/slate/plans/2026-12-24-v1";
const REPORTS = "projects/budget-app/plans/2026-12-15-reports";
const BACKUPS = "projects/homelab/plans/2026-11-30-backups";

/** A ticket in Board column `status` (`status:`: awaiting-you, todo, doing, blocked or done). */
const ticket = (title: string, status: string, more = "", criteria = ["[ ] Works", "[ ] Tested"]) =>
  `---\ntype: ticket\nstatus: ${status}\n${more}---\n# ${title}\n\n## Acceptance\n${criteria.map((c) => `- ${c}`).join("\n")}\n`;

export const PAGES: Record<string, string> = {
  "todo.md":
    "# Today\n\n- [ ] Call the bank\n- [ ] Book dentist\n- [ ] Review TICK-011 themes [priority: 1]\n- [x] Renew domain [done: 2026-12-24]\n- [ ] Order birthday gift [due: 2026-12-27]\n",
  "inbox/csv-import.md":
    "---\ntype: plan\nstatus: awaiting-you\nstage: draft\ncreated: 2026-12-24\n---\n# CSV import\n\n## Goal\nImport bank CSVs with a preview before saving.\n\n## Tasks\n- [ ] Parse Monzo\n- [ ] Column mapping step\n- [ ] Duplicate detection\n- [ ] Preview table\n",
  "inbox/pricing-page-idea.md": "# Pricing page idea\n\nThree tiers, annual discount.\n",
  "inbox/reading-list-sync.md": "# Reading list sync\n\nSync the reading list from Safari.\n",
  "inbox/cards.md": "- [ ] Reply to Sam about the API [status: awaiting-you]\n",
  "notes/meeting-2026-12-23.md": "# Meeting 2026-12-23\n\n- Agreed the Board columns.\n- Next: TICK-009.\n",
  "_config.md": "# Project map\n\n| Repo path | Slug | Base branch | Flow | Review gate | Code review | Notes |\n|---|---|---|---|---|---|---|\n| ~/git/slate | slate | main | trunk |  | on |  |\n",
  "README.md": "# chalk\n\nNotes, plans and the work done with Claude.\n",
  "projects/budget-app/plans/2026-12-02-budgets/plan.md":
    "---\ntype: plan\nstatus: done\ndone: 2026-12-22\n---\n# Budgets\n\n- [x] Categories\n- [x] Monthly view\n",
  [`${REPORTS}/plan.md`]:
    "---\ntype: plan\nstatus: doing\nticket: BUD-88\nticket_type: Story\n---\n# Spending reports\n\n## Ticket\n\n[BUD-88](https://acme.atlassian.net/browse/BUD-88) · Story · In Progress\n\n- [x] Grill it\n- [ ] Build it\n- [ ] Ship it\n",
  [`${REPORTS}/tickets/TICK-004-monthly-report.md`]: ticket("TICK-004 Monthly report", "doing", "priority: 2\n", ["[x] Totals", "[ ] Chart"]),
  [`${REPORTS}/tickets/TICK-005-export-pdf.md`]: ticket("TICK-005 Export PDF", "todo", "", ["[ ] Export"]),
  "projects/homelab/plans/2026-12-20-dns/plan.md":
    "---\ntype: plan\nstatus: todo\nstage: grilled\nsize: small\n---\n# Pi-hole DNS\n\n## Decisions\n\n- One Pi-hole on the NAS (lite)\n",
  "projects/budget-app/plans/2026-12-21-recurring/plan.md":
    "---\ntype: plan\nstatus: todo\nstage: grilled\nsize: large\n---\n# Recurring payments\n\n## Decisions\n\n- Detect, then confirm ([[round-01]])\n",
  [`${BACKUPS}/plan.md`]: "---\ntype: plan\nstatus: doing\n---\n# Restic backups\n\n- [ ] Nightly job\n- [ ] Restore drill\n",
  [`${BACKUPS}/grill/round-01.md`]:
    "---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill round 1\n\n- [ ] **Q1 — Where do backups go?**\n  - suggestion: B2, with a local copy on the NAS.\n  - answer:\n",
  [`${V1}/plan.md`]:
    "---\ntype: plan\nstatus: doing\n---\n# slate v1 plan\n\nGoal: one window per Space; Claude edits over MCP.\n\n## Tasks\n- [ ] Build TICK-009 [status: in-progress] [priority: 1]\n- [ ] Wire MCP diff [status: blocked]\n- [ ] Board filters [status: todo] [agent: claude]\n- [x] Harpoon pins [status: done] [done: 2026-12-22]\n\n## Flow\n```mermaid\nflowchart LR\n  Inbox --> Plan --> Board\n```\n\n## Open questions\n- Sync model? see [[round-02]]\n- Card ids: ulid or slug?\n\n```ts\nconst card = parseCard(line);\n```\n",
  [`${V1}/spec/SPEC-001.md`]: "---\ntype: spec\nstatus: awaiting-you\nstage: draft\npriority: 1\n---\n# CSV import spec\n\n- [ ] Signed off\n",
  [`${V1}/grill/round-01.md`]:
    "---\ntype: grill-round\nstatus: answered\ndone: 2026-12-23\n---\n# Grill round 1\n\n- [x] **Q1 — Which project?**\n  - suggestion: slate\n  - answer: slate\n",
  [`${V1}/grill/round-02.md`]:
    "---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill round 2\n\n- [x] **Q1 — Card ids: slugs or numbers?**\n  - suggestion: Slugs. They survive renames and read well in links.\n  - why: numbers collide across plans\n  - answer: slugs\n- [ ] **Q2 — How are done dates stored?**\n  - suggestion: ISO dates in frontmatter (`done: 2026-12-24`).\n  - why: they sort as text and diff cleanly\n  - options: ISO dates in frontmatter | Inline [done: …] tags | Git history only\n  - answer:\n- [ ] **Q3 — How many Board columns?**\n  - suggestion: Five: awaiting you, to do, doing, blocked, done.\n  - answer:\n- [ ] **Q4 — Does the Board show Pages with no project?**\n  - suggestion: Yes, as a toggle in Filters.\n  - answer:\n",
  [`${V1}/tickets/TICK-007-picker.md`]: ticket("TICK-007 Picker", "done", "done: 2026-12-22\nblocked_by: []\nbranch: slate/picker\n", ["[x] Float", "[x] Preview"]),
  [`${V1}/tickets/TICK-009-board-filters.md`]: ticket("TICK-009 Board filters", "doing", "priority: 1\nblocked_by: [TICK-007]\nbranch: slate/board-filters\n", [
    "[x] Project",
    "[x] Kind",
    "[x] Agent",
    "[ ] Unfiled",
    "[ ] Saved views",
  ]),
  [`${V1}/tickets/TICK-011-themes.md`]: ticket("TICK-011 Themes", "awaiting-you", "id: TICK-011\nblocked_by: [TICK-009]\nbranch: slate/themes\nreview_base: 3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c\nreview_head: a1b2c3d4e5f60718293a4b5c6d7e8f9012345678\n", ["[x] Moon", "[ ] Light"]),
  [`${V1}/tickets/TICK-013-lualine-counts.md`]: ticket("TICK-013 Lualine counts", "todo", "blocked_by: [TICK-009]\nbranch: slate/lualine\n", [
    "[ ] Open",
    "[ ] Awaiting",
    "[ ] Blocked",
    "[ ] Line",
  ]),
  [`${V1}/reviews/2026-12-23-milestone-1.md`]:
    "---\ntype: review\n---\n# Review — milestone 1\n\n- [x] Fix: picker keeps its query\n- [ ] Fix: filters forget the project\n",
  [`${V1}/reviews/2026-12-23-themes.md`]:
    "---\ntype: review\nticket: TICK-011\nstatus: done\ndone: 2026-12-23\nhard: 0\nsoft: 2\n---\n# Review: TICK-011: Themes\n",
  [`${V1}/tickets/TICK-014-mcp-server.md`]: ticket("TICK-014 MCP server", "blocked", "blocked_by: [TICK-013, TICK-021]\nbranch: slate/mcp\n", ["[ ] stdio"]),
};

/** `many=1`: a busy plan, a dozen tickets each in To do and Doing (the compact Board's shot). */
const POLISH = "projects/slate/plans/2026-12-25-polish";
const POLISH_TITLES = ["Toasts", "Fonts", "Icons", "Focus rings", "Scrollbars", "Empty states", "Tooltips", "Menus", "Dialogs", "Tabs", "Badges", "Kbd hints", "Spacing"];
export const MANY_PAGES: Record<string, string> = Object.fromEntries(
  POLISH_TITLES.flatMap((t, i) => [
    [`${POLISH}/tickets/TICK-${100 + i}.md`, ticket(`TICK-${100 + i} ${t}`, "doing", i === 2 ? "priority: 1\n" : "", ["[x] Draft", "[ ] Ship"])],
    [`${POLISH}/tickets/TICK-${200 + i}.md`, ticket(`TICK-${200 + i} ${t} polish`, "todo")],
  ]),
);

/** `big=1`: slate v1 as the plan-card review saw it (TICK-038): 37 tickets, 31 done, one doing, two next, three blocked in a chain. */
const BIG = "projects/slate/plans/2026-12-26-v1";
const DONE_TITLES = [
  "Space format", "Pages", "Wiki links", "Search", "Picker", "Sidebar", "Board", "Today", "Grill form", "Review", "Themes",
  "History", "Pins", "Templates", "Capture", "Filing", "Insights", "Semantic search", "MCP server", "Copy for Claude", "Pipeline",
  "Stack", "Repo status", "Agents", "Sessions", "Run buttons", "Notifications", "Settings", "Action registry", "Bench", "Install",
];
const bigTicket = (n: number, title: string, front: string) =>
  `---\ntype: ticket\nid: TICK-0${String(n).padStart(2, "0")}\n${front}---\n# TICK-0${String(n).padStart(2, "0")}: ${title}\n`;
export const BIG_PAGES: Record<string, string> = {
  [`${BIG}/plan.md`]: "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# Plan — slate v1\n\nThe app, the MCP server and the skills.\n",
  [`${BIG}/spec/SPEC-001.md`]: "---\ntype: spec\nstatus: done\nstage: ready\ndone: 2026-12-24\n---\n# SPEC-001 — slate v1\n",
  ...Object.fromEntries(DONE_TITLES.map((t, i) => [`${BIG}/tickets/TICK-0${String(i + 1).padStart(2, "0")}.md`, bigTicket(i + 1, t, "status: done\ndone: 2026-12-24\n")])),
  [`${BIG}/tickets/TICK-032.md`]: bigTicket(32, "One status: status: is the column, stage: the lifecycle", "status: doing\n"),
  [`${BIG}/tickets/TICK-033.md`]: bigTicket(33, "Layout pass (Priya)", "status: todo\nblocked_by: [TICK-036]\n"),
  [`${BIG}/tickets/TICK-034.md`]: bigTicket(34, "Frontmatter pills", "status: todo\nblocked_by: [TICK-033]\n"),
  [`${BIG}/tickets/TICK-035.md`]: bigTicket(35, "Quieter Board header", "status: todo\nblocked_by: [TICK-034]\n"),
  [`${BIG}/tickets/TICK-036.md`]: bigTicket(36, "Fewer nouns: card, task, Space", "status: todo\npriority: 1\n"),
  [`${BIG}/tickets/TICK-037.md`]: bigTicket(37, "Guide rewrite", "status: todo\n"),
};

const minutes = (n: number) => n * 60;
const NOW_S = Math.floor(Date.now() / 1000);
const repoStatus = (branch: string, more: Partial<RepoStatus>): RepoStatus => ({
  repo: "/Users/me/git/personal/slate",
  flow: "stacked",
  base: "main",
  branch,
  exists: true,
  checked_out: false,
  ahead: 0,
  behind: 0,
  dirty: 0,
  last_commit: null,
  commits: [],
  pr: null,
  ...more,
});
const pr = (number: number, state: PrStatus["state"], checks: PrStatus["checks"]): PrStatus => ({
  number,
  state,
  url: `https://github.com/scottjanes/slate/pull/${number}`,
  checks,
});
const last = (short: string, subject: string, ago: number) => ({ short, subject, time: NOW_S - ago });

export const OPTIONS: FakeOptions = {
  spaces: [
    spaceInfo("chalk", { default: true, path: "/Users/me/chalk" }),
    spaceInfo("work", { path: "/Users/me/work" }),
  ],
  spacePages: {
    work: { "todo.md": "# Today\n\n- [ ] Prep standup\n" },
  },
  git: {
    branch: "main",
    uncommitted: 3,
    pages: [
      { path: `${V1}/plan.md`, status: "modified" },
      { path: `${V1}/grill/round-02.md`, status: "new" },
      { path: `${V1}/tickets/TICK-009-board-filters.md`, status: "modified" },
    ],
  },
  repo: {
    [`${V1}/tickets/TICK-007-picker.md`]: repoStatus("slate/picker", { ahead: 4, last_commit: last("c2aeea7", "TICK-007: preview pane", minutes(60 * 30)), pr: pr(41, "merged", "passing") }),
    [`${V1}/tickets/TICK-009-board-filters.md`]: repoStatus("slate/board-filters", {
      ahead: 3,
      behind: 1,
      dirty: 2,
      checked_out: true,
      last_commit: last("a5bed79", "TICK-009: kind filter", minutes(14)),
      pr: pr(44, "open", "pending"),
    }),
    [`${V1}/tickets/TICK-011-themes.md`]: repoStatus("slate/themes", { ahead: 2, last_commit: last("fac3038", "TICK-011: light theme", minutes(180)), pr: pr(45, "open", "failing") }),
    [`${V1}/tickets/TICK-013-lualine-counts.md`]: repoStatus("slate/lualine", { exists: false }),
    [`${V1}/tickets/TICK-014-mcp-server.md`]: repoStatus("slate/mcp", { ahead: 1, last_commit: last("9e1d2c4", "TICK-014: stdio server", minutes(60 * 6)), pr: pr(46, "draft", "none") }),
    [`${REPORTS}/tickets/TICK-004-monthly-report.md`]: repoStatus("main", {
      flow: "trunk",
      checked_out: true,
      commits: [last("7b40e0c", "TICK-004: chart", minutes(40)), last("32be794", "TICK-004: totals", minutes(60 * 20))],
      last_commit: last("7b40e0c", "TICK-004: chart", minutes(40)),
    }),
  },
  pins: { chalk: [`${V1}/plan.md`, `${V1}/tickets/TICK-009-board-filters.md`, "todo.md", `${V1}/spec/SPEC-001.md`] },
  ages: {
    [`${V1}/grill/round-02.md`]: minutes(31),
    "inbox/csv-import.md": minutes(120),
    [`${V1}/tickets/TICK-009-board-filters.md`]: minutes(14),
    [`${V1}/spec/SPEC-001.md`]: minutes(60 * 26),
    "notes/meeting-2026-12-23.md": minutes(60 * 30),
    [`${V1}/plan.md`]: minutes(60 * 50),
    "README.md": minutes(60 * 80),
  },
};

const NOW = Math.floor(Date.now() / 1000);
const PLAN_BEFORE = PAGES[`${V1}/plan.md`]
  .replace("- [ ] Build TICK-009 [status: in-progress] [priority: 1]", "- [ ] Build TICK-009 [status: todo]")
  .replace("- [ ] Wire MCP diff [status: blocked]", "- [ ] Wire MCP diff")
  .replace("- [ ] Board filters [status: todo] [agent: claude]\n", "")
  .replace("Inbox --> Plan --> Board", "Inbox --> Board");
const commit = (short: string, by: "you" | "claude", subject: string, ago: number) => ({
  hash: `${short}${"0".repeat(33)}`,
  short,
  by,
  author: "Scott Janes",
  subject,
  time: NOW - ago,
});
const done = (added: number, removed: number, state: "accepted" | "reverted" = "accepted") => ({ state, added, removed });

/** REVIEW's history: what Claude changed, what was reviewed, the plan's commits and blame. */
OPTIONS.history = {
  heads: { [`${V1}/plan.md`]: PLAN_BEFORE },
  commits: {
    [`${V1}/plan.md`]: [
      commit("a5bed79", "you", "Add per-project TESTING.md profile", minutes(62)),
      commit("fac3038", "claude", "slate (claude): Package skills as the sw plugin", minutes(60 * 30)),
      commit("c2aeea7", "you", "slate: plan-folder refactor, triage skill", minutes(60 * 75)),
    ],
  },
  blame: {
    [`${V1}/plan.md`]: [{ line: 12, by: "claude", who: "Claude", time: NOW - minutes(14), short: "fac3038" }],
  },
  review: {
    [`${V1}/plan.md`]: { base: PLAN_BEFORE, by: "claude", who: "Claude", time: NOW - minutes(2) },
    [`${V1}/tickets/TICK-009-board-filters.md`]: {
      base: PAGES[`${V1}/tickets/TICK-009-board-filters.md`].replace("- [x] Agent\n", "").replace("[x] Kind", "[ ] Kind"),
      by: "claude",
      who: "Claude",
      time: NOW - minutes(14),
    },
    [`${V1}/grill/round-02.md`]: { base: "", by: "claude", who: "Claude", time: NOW - minutes(31) },
    [`${V1}/spec/SPEC-001.md`]: { base: "", by: "claude", who: "Claude", time: NOW - minutes(60), reviewed: done(3, 1) },
    "todo.md": { base: PAGES["todo.md"].replace("- [ ] Book dentist\n", ""), by: "outside", who: "Scott Janes", time: NOW - minutes(120) },
    [`${V1}/tickets/TICK-013-lualine-counts.md`]: { base: "", by: "claude", who: "Claude", time: NOW - minutes(180) },
    [`${V1}/tickets/TICK-007-picker.md`]: { base: "", by: "claude", who: "Claude", time: NOW - minutes(60 * 26), reviewed: done(40, 12) },
    "README.md": { base: "", by: "outside", who: "Scott Janes", time: NOW - minutes(60 * 27), reviewed: done(1, 5, "reverted") },
    [`${V1}/tickets/TICK-011-themes.md`]: { base: "", by: "claude", who: "Claude", time: NOW - minutes(60 * 28), reviewed: done(7, 2) },
  },
};

/** TICK-011's code review: a theme added, the picker of themes changed. */
const THEMES_BEFORE = `import { dark } from "./themes/dark";

export interface Theme {
  name: string;
  colors: Record<string, string>;
}

const THEMES: Theme[] = [dark];

/** The theme called \`name\`, else the first. */
export function themeOf(name: string): Theme {
  return THEMES.find((t) => t.name === name) ?? THEMES[0];
}

export function names(): string[] {
  return THEMES.map((t) => t.name);
}

/** Sets a theme's colours as CSS variables. */
export function applyTheme(theme: Theme, root: HTMLElement) {
  for (const [key, value] of Object.entries(theme.colors)) {
    root.style.setProperty(key, value);
  }
}
`;
OPTIONS.codeReviews = {
  [`${V1}/tickets/TICK-011-themes.md`]: [
    {
      path: "ui/src/themes.ts",
      base: THEMES_BEFORE,
      head: THEMES_BEFORE.replace('import { dark } from "./themes/dark";\n', 'import { dark } from "./themes/dark";\nimport { moon } from "./themes/moon";\n')
        .replace("[dark];", "[dark, moon];")
        .replace("    root.style.setProperty(key, value);\n", "    root.style.setProperty(`--${key}`, value);\n"),
    },
    { path: "ui/src/themes/moon.ts", head: 'import type { Theme } from "../themes";\n\nexport const moon: Theme = {\n  name: "moon",\n  colors: { bg: "#222436", fg: "#c8d3f5", accent: "#82aaff" },\n};\n' },
    { path: "ui/assets/moon.png", no_text: "binary" },
    { path: "ui/src/palette.ts", old_path: "ui/src/colors.ts", base: "export const MUTED = 0.6;\nexport const LOUD = 1;\n", head: "export const MUTED = 0.55;\nexport const LOUD = 1;\n" },
    { path: "ui/src/legacy-theme.ts", base: 'export const legacy = {\n  bg: "black",\n};\n' },
  ],
};
const THEMES_HEAD = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";
/** It is in its second round: the agent has put two dashes before the variables' names since. */
const THEMES_LAST = "99aa88bb77cc66dd55ee44ff33a1b2c3d4e5f607";
OPTIONS.codeRounds = {
  [`${V1}/tickets/TICK-011-themes.md`]: {
    since: THEMES_LAST,
    files: OPTIONS.codeReviews[`${V1}/tickets/TICK-011-themes.md`]
      .filter((f) => f.path === "ui/src/themes.ts")
      .map((f) => ({ ...f, base: f.head!.replace("`--${key}`", "key") })),
  },
};
/** Its commits: one for each criterion, then what the user asked for. */
const [themes, moon, icon, palette, legacy] = OPTIONS.codeReviews[`${V1}/tickets/TICK-011-themes.md`];
const THEMES_FIRST = OPTIONS.codeRounds[`${V1}/tickets/TICK-011-themes.md`].files![0].base!;
OPTIONS.codeCommits = {
  [`${V1}/tickets/TICK-011-themes.md`]: [
    { sha: "5d41402abc4b2a76b9719d911017c592aaaabbbb", subject: "TICK-011: Moon is a theme", files: [moon, icon, { ...themes, head: THEMES_FIRST }] },
    { sha: THEMES_LAST, subject: "TICK-011: Muted text reads at 4.5:1, and the old theme is gone", files: [palette, legacy] },
    { sha: THEMES_HEAD, subject: "TICK-011: Two dashes before a variable's name", files: [{ ...themes, base: THEMES_FIRST }] },
  ],
};
/** What its build wrote of it; the old theme's file is in no step. */
OPTIONS.codeTours = {
  [`${V1}/tickets/TICK-011-themes.md`]: [
    {
      title: "Moon is a theme like any other",
      text: "The picker reads `THEMES`, so a theme that is in the list is in the picker, and nothing else has to know its name.\n\n- `moon.ts` holds only colours, as `dark.ts` does.\n- Its icon is drawn by hand: the set the others come from has none.\n\nI didn't load it on demand. It is 300 bytes, and the first theme would flash at start.",
      refs: [{ text: "ui/src/themes.ts:1-9", state: "changed" }, { text: "ui/src/themes/moon.ts", state: "here" }, { text: "ui/assets/moon.png", state: "here" }],
      hunks: ["ui/src/themes.ts", "ui/src/themes/moon.ts", "ui/assets/moon.png"],
    },
    {
      title: "Muted text can be read",
      text: "At 0.6 muted text was 4.1:1 on moon's background, under the 4.5:1 the ticket asks for. `MUTED` is now 0.55, for every theme.",
      unsure: "On the light theme this is a little darker than it was. I measured it, but didn't look at every screen.",
      refs: [{ text: "ui/src/palette.ts", state: "here" }],
      hunks: ["ui/src/palette.ts"],
    },
  ],
};
/** What is said about it: on a line, on a file, on all of it, one settled, and one on a line that was fixed since. */
OPTIONS.codeComments = {
  [`${V1}/tickets/TICK-011-themes.md`]: {
    comments: [
      {
        text: "Does every theme have to be in the first chunk?\nMoon is only needed once it is picked.",
        location: { path: "ui/src/themes.ts", line: 9, old: false },
        quote: "const THEMES: Theme[] = [dark, moon];",
        at: THEMES_HEAD,
        replies: [
          { by: "claude", text: "They are 300 bytes each. Loading them later would flash the first theme at start." },
          { by: "you", text: "Fair. Leave it, with a line saying so." },
        ],
      },
      { text: "Why the two dashes?", location: { path: "ui/src/themes.ts", line: 23, old: false }, at: THEMES_HEAD, resolved: true, replies: [{ by: "claude", text: "CSS variables need them." }] },
      {
        text: "A CSS variable's name starts with two dashes.",
        location: { path: "ui/src/themes.ts", line: 23, old: false },
        quote: "    root.style.setProperty(key, value);",
        at: THEMES_LAST,
        now: { location: { path: "ui/src/themes.ts", line: 23, old: false }, state: "outdated" },
        replies: [{ by: "claude", text: "They have them now. Should `root` be optional too?" }],
      },
      { text: "NBD: this could be called muted.ts now.", location: { path: "ui/src/palette.ts", line: null, old: false }, at: THEMES_HEAD },
      { text: "Is there a theme for printing?", at: THEMES_HEAD },
      { text: "check: soft: `palette.ts` only mutes one colour now, so its name says too much.", location: { path: "ui/src/palette.ts", line: null, old: false }, at: THEMES_HEAD },
      {
        text: "check: soft: The list and the type both name every theme. Derive one from the other.",
        location: { path: "ui/src/themes.ts", line: 9, old: false },
        quote: "const THEMES: Theme[] = [dark, moon];",
        at: THEMES_HEAD,
      },
    ],
    viewed: ["ui/src/themes/moon.ts"],
  },
};

/** INSIGHTS' sample numbers (the ModeInsights artboard's), scaled a little by the range. */
OPTIONS.insights = (days: number, space: string | null): Insights => {
  const out = emptyInsights(days, space ? [space] : ["chalk", "work"]);
  const pattern = [4, 0, 1, 5, 3, 6, 2, 4, 0, 0, 7, 3, 5, 2];
  out.throughput.days.forEach((d, i) => (d.count = pattern[(i + 14 - (days % 14)) % 14]));
  const total = out.throughput.days.reduce((n, d) => n + d.count, 0);
  const best = out.throughput.days.reduce((b, d) => (d.count > b.count ? d : b));
  const item = (path: string, title: string, detail: string, line: number | null = null): InsightItem => ({ space: "chalk", path, line, title, detail });
  const t = (name: string) => `${V1}/tickets/${name}.md`;
  out.throughput = {
    ...out.throughput,
    total,
    per_day: Math.round((total / days) * 10) / 10,
    best,
    items: [
      item(t("TICK-007-picker"), "TICK-007 Picker", "Dec 22"),
      item(`${V1}/plan.md`, "Harpoon pins", "Dec 22", 11),
      item("projects/budget-app/plans/2026-12-02-budgets/plan.md", "Budgets", "Dec 22"),
    ],
  };
  out.cycle = {
    ...out.cycle,
    count: 14,
    median: 2.4,
    p90: 6.1,
    weeks: out.cycle.weeks.map((w, i) => ({ ...w, median: [3.8, 3.4, 3.6, 3.0, 2.7, 2.4][i], count: 3 })),
    earlier: 3.8,
    change_pct: -37,
    items: [item(t("TICK-007-picker"), "TICK-007 Picker", "6.1d"), item(t("TICK-009-board-filters"), "TICK-009 Board filters", "2.4d")],
  };
  out.grill = {
    rounds: 11,
    closed: 9,
    open_rounds: 2,
    questions: 47,
    answered: 41,
    accepted: 29,
    avg_hours: 3.2,
    items: [item(`${V1}/grill/round-02.md`, "Grill: slate v1 plan #2", "3 open"), item(`${V1}/grill/round-01.md`, "Grill: slate v1 plan #1", "answered 2026-12-23")],
  };
  out.blocked = {
    groups: [
      { reason: "waiting on the API key", count: 2, none: false },
      { reason: "needs a design", count: 1, none: false },
    ],
    items: [
      item(`${REPORTS}/tickets/TICK-005-export-pdf.md`, "TICK-005 Export PDF", "waiting on the API key"),
      item(`${BACKUPS}/plan.md`, "Restic backups", "waiting on the API key"),
      item(t("TICK-013-lualine-counts"), "TICK-013 Lualine counts", "needs a design"),
    ],
  };
  out.stale = {
    days: 7,
    items: [
      item(`${REPORTS}/tickets/TICK-005-export-pdf.md`, "TICK-005 Export PDF", "19d"),
      item(`${BACKUPS}/plan.md`, "Restic backups", "12d"),
      item("inbox/cards.md", "Reply to Sam about the API", "9d", 1),
      item(t("TICK-013-lualine-counts"), "TICK-013 Lualine counts", "8d"),
    ],
  };
  const row = (project: string, open: number, in_progress: number, blocked: number, done: number) => ({ project, open, in_progress, blocked, done });
  out.projects = {
    rows: [row("budget-app", 5, 2, 0, 11), row("homelab", 4, 1, 0, 7), row("slate", 9, 3, 1, 18), row("no project", 0, 0, 0, 6)],
    total: row("total", 18, 6, 1, 42),
    items: [],
  };
  return out;
};

const T0 = Date.UTC(2026, 11, 24, 9, 12) / 1000;

/** The Agent panel shot's earlier runs (`agents=1`). */
export const AGENT_HISTORY: AgentRun[] = [
  {
    id: 1,
    space: "chalk",
    page: `${V1}/plan.md`,
    plan: `${V1}/plan.md`,
    agent: "claude",
    mode: "headless",
    command: `cd ~/git/personal/slate && claude -p --input-format stream-json --output-format stream-json --verbose --session-id 0f8e2c1a-… --allowedTools mcp__slate,Read,Grep,Glob --permission-prompts none`,
    prompt: `/sw:grill "/Users/me/chalk/${V1}/plan.md"`,
    session: "0f8e2c1a-5b7d-4c1e-9a3f-2d6b8e1c4f70",
    started: T0,
    ended: T0 + 94,
    exit_code: 0,
    pages: [`${V1}/grill/round-01.md`, `${V1}/plan.md`],
    running: false,
  },
  {
    id: 2,
    space: "chalk",
    page: `${V1}/tickets/TICK-009-board-filters.md`,
    plan: `${V1}/plan.md`,
    agent: "claude",
    mode: "terminal",
    command: `open -na Ghostty --args --working-directory=~/git/personal/slate -e claude --resume 0f8e2c1a-… '/sw:build …'`,
    prompt: `/sw:build "/Users/me/chalk/${V1}/tickets/TICK-009-board-filters.md"`,
    session: "0f8e2c1a-5b7d-4c1e-9a3f-2d6b8e1c4f70",
    started: T0 + 1800,
    ended: T0 + 1800,
    exit_code: 0,
    pages: [],
    running: false,
  },
];

/** What the running agent says in the Agent panel shot (stream-json lines). */
export const AGENT_OUTPUT: string[] = [
  { type: "system", subtype: "init", session_id: "0f8e2c1a-5b7d", model: "claude-opus" },
  { type: "assistant", message: { content: [{ type: "text", text: "Reading the plan and round 1's answers." }] } },
  { type: "assistant", message: { content: [{ type: "tool_use", name: "mcp__slate__read", input: { path: `${V1}/plan.md` } }] } },
  { type: "assistant", message: { content: [{ type: "tool_use", name: "mcp__slate__read", input: { path: `${V1}/grill/round-01.md` } }] } },
  {
    type: "assistant",
    message: { content: [{ type: "text", text: "Round 1 settled ids and columns. Round 2 asks about done dates, the Board's columns and Unfiled Pages." }] },
  },
  { type: "assistant", message: { content: [{ type: "tool_use", name: "mcp__slate__write", input: { path: `${V1}/grill/round-02.md` } }] } },
  { type: "assistant", message: { content: [{ type: "tool_use", name: "mcp__slate__wait_for_answers", input: { path: `${V1}/grill/round-02.md` } }] } },
].map((m) => JSON.stringify(m));

/** Agent sessions writing Pages (`presence=1`). */
export const PRESENCE: Presence[] = [
  { id: "s1", client: "claude-code", last_seen: T0 + 3600, pages: [{ space: "chalk", path: `${V1}/grill/round-02.md`, at: T0 + 3600 }, { space: "chalk", path: `${V1}/plan.md`, at: T0 + 3500 }] },
];

/** The v1 plan's sessions (`sessions=1`): the Sessions view, its chip and the Agents tab. */
const S1 = "0f8e2c1a-5b7d-4c1e-9a3f-2d6b8e1c4f70";
const S0 = "7c41d9e2-08ab-4f3e-b1d5-9e2a6c3f1b88";
export const SESSION_ID = S1;

export const SESSIONS: Record<string, Omit<AgentSessionInfo, "current">[]> = {
  [`${V1}/plan.md`]: [
    {
      agent: "claude",
      id: S1,
      started: T0,
      last_active: NOW - minutes(12),
      live: true,
      run_count: 3,
      pages: [`${V1}/grill/round-01.md`, `${V1}/plan.md`, `${V1}/grill/round-02.md`],
      runs: [
        {
          ...AGENT_HISTORY[0],
          id: 3,
          prompt: `/sw:grill "/Users/me/chalk/${V1}/plan.md"`,
          command: "(message to the live session)",
          started: NOW - minutes(14),
          ended: NOW - minutes(12),
          pages: [`${V1}/grill/round-02.md`],
        },
        AGENT_HISTORY[1],
        AGENT_HISTORY[0],
      ],
      transcript: true,
    },
    {
      agent: "opencode",
      id: S0,
      started: T0 - minutes(60 * 26),
      last_active: T0 - minutes(60 * 25),
      live: false,
      run_count: 1,
      pages: [`${V1}/plan.md`],
      runs: [
        {
          ...AGENT_HISTORY[0],
          id: 0,
          agent: "opencode",
          session: S0,
          command: `cd ~/git/personal/slate && opencode run --session ${S0} --format json 'Read the skill at …/grill/SKILL.md …'`,
          started: T0 - minutes(60 * 26),
          ended: T0 - minutes(60 * 25),
          exit_code: 1,
          pages: [`${V1}/plan.md`],
        },
      ],
      transcript: false,
    },
  ],
};

export const TRANSCRIPTS: Record<string, TranscriptTurn[]> = {
  [S1]: [
    { role: "user", text: `/sw:grill "/Users/me/chalk/${V1}/plan.md"`, target: null, at: null },
    { role: "assistant", text: "Reading the plan and round 1's answers.", target: null, at: null },
    { role: "tool", text: "mcp__slate__read", target: `${V1}/plan.md`, at: null },
    { role: "assistant", text: "Round 1 settled ids and columns. Round 2 asks about done dates, the Board's columns and Unfiled Pages.", target: null, at: null },
    { role: "tool", text: "mcp__slate__write", target: `${V1}/grill/round-02.md`, at: null },
    { role: "tool", text: "mcp__slate__wait_for_answers", target: null, at: null },
  ],
};

export const LIVE: LiveSession[] = [
  { id: S1, agent: "Claude", plan: `${V1}/plan.md`, plan_title: "slate v1 plan", pages: [`${V1}/grill/round-02.md`], last_seen: NOW - minutes(2) },
  { id: "b7e0", agent: "Claude", plan: `${REPORTS}/plan.md`, plan_title: "Spending reports", pages: [`${REPORTS}/tickets/TICK-004-monthly-report.md`], last_seen: NOW - minutes(9) },
];

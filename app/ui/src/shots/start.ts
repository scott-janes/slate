// The "Start here" shots' Space (`make shots`, `ONLY=30-start`): a fresh
// `chalk`, as Help's Start here walks it, one stage per `start=` value.
// Not used by the tests.
import type { RunPlace } from "../lib/api";
import type { FakeOptions } from "../test-fakes";
import { spaceInfo } from "../test-fakes";

const IDEA = "Word count in the status bar";
const INBOX_PLAN = `inbox/${IDEA}.md`;
const PLAN_DIR = "projects/my-app/plans/2026-12-25-word-count";

const plan = (front: string, body: string) => `---\ntype: plan\n${front}created: 2026-12-25\n---\n# ${IDEA}\n\n${body}`;
const PROBLEM = "## Problem\n\nShow how many words the open Page has in the status bar, so I can tell how long a note is.\n";

/** Each stage's Pages: 0 the folder missing, 1 empty, 2 the plan made, 3 its first round, 4 grilled, 5 built and checked. */
export const START_PAGES: Record<string, string>[] = [
  {},
  { "todo.md": "# Today\n\n" },
  {
    "todo.md": `# Today\n\n- [x] [[inbox/${IDEA}]] [done: 2026-12-25]\n`,
    [INBOX_PLAN]: plan("status: awaiting-you\nstage: draft\n", PROBLEM),
  },
  {
    "todo.md": `# Today\n\n- [x] [[${PLAN_DIR}/plan]] [done: 2026-12-25]\n`,
    [`${PLAN_DIR}/plan.md`]: plan("status: doing\nstage: grilling\nproject: my-app\n", PROBLEM),
    [`${PLAN_DIR}/grill/round-01.md`]:
      "---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill round 1\n\n" +
      "- [ ] **Q1 — Count words or characters?**\n  - suggestion: Words only: it is what you check a note's length by.\n  - why: characters are noise for prose\n  - answer:\n" +
      "- [ ] **Q2 — Where in the status bar?**\n  - suggestion: Right side, before the line and column.\n  - options: Right, before line:col | Left, after the mode | Only in zen\n  - answer:\n" +
      "- [ ] **Q3 — Count the frontmatter?**\n  - suggestion: No: only the text you wrote.\n  - answer:\n",
  },
  {
    "todo.md": `# Today\n\n- [x] [[${PLAN_DIR}/plan]] [done: 2026-12-25]\n`,
    [`${PLAN_DIR}/plan.md`]: plan(
      "status: todo\nstage: grilled\nsize: small\nproject: my-app\n",
      `${PROBLEM}\n## Decisions\n\n- Words only, right of the status bar, no frontmatter ([[round-01]])\n`,
    ),
    [`${PLAN_DIR}/grill/round-01.md`]: "---\ntype: grill-round\nstatus: answered\ndone: 2026-12-25\n---\n# Grill round 1\n\n- [x] **Q1 — Count words or characters?**\n  - answer: words\n",
  },
  {
    "todo.md": `# Today\n\n- [x] [[${PLAN_DIR}/plan]] [done: 2026-12-25]\n- [ ] Word count: hide it in zen\n`,
    [`${PLAN_DIR}/plan.md`]: plan("status: done\ndone: 2026-12-25\nstage: grilled\nsize: small\nproject: my-app\n", `${PROBLEM}\n## Outcome\n\nThe status bar counts words.\n`),
    [`${PLAN_DIR}/reviews/2026-12-25-word-count.md`]:
      "---\ntype: review\nstatus: awaiting-you\n---\n# Review: word count\n\n## Fixes\n\n- [ ] Fix: count words in a selection too\n- [ ] Fix: the count flickers while typing\n",
  },
];

/** Where each stage opens: the mode, and the Page WRITE shows. */
export const START_AT: { mode: FakeOptions["mode"]; page?: string }[] = [
  { mode: "today" },
  { mode: "today" },
  { mode: "write", page: INBOX_PLAN },
  { mode: "write", page: `${PLAN_DIR}/grill/round-01.md` },
  { mode: "plan" },
  { mode: "today" },
];

/** A run on the new plan asks for its project first (no projects yet). */
const ASK_PROJECT: RunPlace = { cwd: null, project: null, need: "project", projects: [] };

/** The fake backend's options for stage `n`: `chalk` (missing at 0), nothing connected yet. */
export function startOptions(n: number): FakeOptions {
  return {
    spaces: [spaceInfo("chalk", { default: true, path: "/Users/you/chalk", exists: n > 0 })],
    connected: { claude: { mcp: false, skills: false } },
    runPlace: n === 2 ? ASK_PROJECT : undefined,
    ...START_AT[n],
  };
}

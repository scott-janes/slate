// REVIEW: Pages changed outside slate since you last reviewed them, with
// time, +/- and state; side by side by default (SPC g d inline); `]c` `[c`
// walk hunks, `ga` accepts one, `gr` reverts one (through the core, as your
// change), `gA` accepts the file, `]g` the next Page; History underneath
// (show a commit, restore it); git init for a Space that isn't a repo; Push
// only with a remote. The core's rules are tested in Rust against real git;
// here `invoke` is faked.
import { EditorView } from "@codemirror/view";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import type { Commit } from "./lib/api";
import { type FakeOptions, fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const PLAN = "plans/v1/plan.md";
const TICKET = "plans/v1/TICK-009.md";
const BEFORE = "## Tasks\n- [ ] Build TICK-009 [status: todo]\n- [ ] Wire MCP diff\n- [x] Harpoon pins\n\nInbox --> Board\n";
const CLAUDES =
  "## Tasks\n- [ ] Build TICK-009 [status: in-progress]\n- [ ] Wire MCP diff\n- [ ] Board filters\n- [x] Harpoon pins\n\nInbox --> Plan --> Board\n";
const now = Math.floor(Date.now() / 1000);
const GIT = { branch: "main", uncommitted: 0, pages: [] };

const commit = (hash: string, by: Commit["by"], subject: string, ago: number): Commit => ({
  hash: `${hash}000000000000000000000000000000000`,
  short: hash,
  by,
  author: "Scott",
  subject,
  time: now - ago,
});

const START = commit("a5bed79", "you", "slate: 3 pages", 3600);

function setup(options: FakeOptions = {}) {
  const backend = fakeBackend(
    { [PLAN]: CLAUDES, [TICKET]: "# TICK-009\n\nmore\n", "notes.md": "mine\n" },
    {
      mode: "review",
      git: GIT,
      history: {
        heads: { [PLAN]: BEFORE, "notes.md": "mine\n" },
        commits: {
          [PLAN]: [commit("fac3038", "claude", "slate (claude): 1 page", 120), START],
          [TICKET]: [commit("b1b1b1b", "claude", "slate (claude): 1 page", 14 * 60)],
        },
        texts: { [`${START.hash}:${PLAN}`]: BEFORE, [`fac3038000000000000000000000000000000000:${PLAN}`]: CLAUDES },
        review: {
          [PLAN]: { base: BEFORE, by: "claude", who: "Claude", time: now - 120 },
          [TICKET]: { base: "# TICK-009\n", by: "claude", who: "Claude", time: now - 14 * 60 },
        },
      },
      ...options,
    },
  );
  render(App);
  return backend;
}

const review = () => screen.getByRole("region", { name: "Review" });
const diff = () => screen.getByTestId("diff");
const float = () => screen.queryByRole("note", { name: "Hunk keys" });
const changed = () =>
  Array.from(document.querySelectorAll<HTMLElement>("[data-kind=changed]")).map((r) => [
    r.dataset.path,
    r.dataset.state,
    r.textContent?.replace(/\s+/g, " ").trim(),
  ]);
const appStatus = () => screen.getByTestId("status-review");

async function ready() {
  await waitFor(() => expect(float()).toHaveTextContent("hunk 1/3"));
}

describe("REVIEW", () => {
  it("groups the Changed list by plan, then Other for Pages in no plan", async () => {
    setup({
      history: {
        heads: { [PLAN]: BEFORE, "notes.md": "mine\n" },
        review: {
          [PLAN]: { base: BEFORE, by: "claude", who: "Claude", time: now - 120 },
          "notes.md": { base: "old\n", by: "outside", who: "outside slate", time: now - 60 },
          [TICKET]: { base: "# TICK-009\n", by: "claude", who: "Claude", time: now - 14 * 60 },
        },
      },
    });
    await waitFor(() => expect(changed()).toHaveLength(3));

    const lists = within(screen.getByRole("complementary", { name: "Sidebar" })).getAllByRole("list");
    const grouped = lists.map((l) => [l.getAttribute("aria-label"), Array.from(l.querySelectorAll<HTMLElement>("[data-kind=changed]")).map((r) => r.dataset.path)]);
    expect(grouped.filter(([, paths]) => (paths as string[]).length)).toEqual([
      ["v1 · 2 pending", [PLAN, TICKET]],
      ["Other · 1 pending", ["notes.md"]],
    ]);
  });

  it("a Page reviewed on another computer is no longer pending once a sync brings that", async () => {
    const backend = setup();
    await ready();

    backend.history.review![PLAN].base = CLAUDES;
    await backend.committed();

    await waitFor(() => expect(changed().map(([path, state]) => [path, state])).toEqual([
      [PLAN, "accepted"],
      [TICKET, "pending"],
    ]));
  });

  it("lists the Pages changed outside slate with their age, +/- and state, and shows the newest side by side", async () => {
    setup();
    await ready();

    expect(changed()).toEqual([
      [PLAN, "pending", "plan.md 2m +3 -2"],
      [TICKET, "pending", "TICK-009.md 14m +2 -0"],
    ]);
    expect(screen.getByText("v1 · 2 pending")).toBeInTheDocument();
    expect(within(review()).getByTestId("review-byline")).toHaveTextContent("Claude via MCP · 2m ago");
    expect(within(review()).getByTestId("review-counts")).toHaveTextContent("+3 -2");
    expect(diff()).toHaveAttribute("data-layout", "side-by-side");
    const before = within(diff()).getByRole("group", { name: "Before" });
    const after = within(diff()).getByRole("group", { name: "After" });
    expect(before).toHaveTextContent("HEAD a5bed79");
    expect(after).toHaveTextContent("working tree");
    // Word highlights: only the words that changed.
    expect(Array.from(before.querySelectorAll(".del .word")).map((w) => w.textContent)).toEqual(["todo"]);
    expect(Array.from(after.querySelectorAll(".add .word")).map((w) => w.textContent)).toEqual(["in-progress", "Plan --> "]);
    expect(appStatus()).toHaveTextContent("2 pending");
    expect(appStatus()).toHaveTextContent("file 1/2");
    expect(appStatus()).toHaveTextContent("hunk 1/3");
  });

  it("]c and [c walk the hunks; the float names the one in hand and its keys", async () => {
    setup();
    await ready();

    await userEvent.keyboard("]c");
    expect(float()).toHaveTextContent("hunk 2/3");
    expect(float()).toHaveTextContent("]c next [c prev ga accept gr revert gA accept file");
    await userEvent.keyboard("]c]c");
    expect(float()).toHaveTextContent("hunk 3/3");
    await userEvent.keyboard("[[c");
    expect(float()).toHaveTextContent("hunk 2/3");
    expect(diff().querySelector("[data-current-hunk]")).toHaveAttribute("data-hunk", "1");
    expect(appStatus()).toHaveTextContent("hunk 2/3");
  });

  it("ga accepts the hunk in hand: what you reviewed takes it, the Page is untouched", async () => {
    const backend = setup();
    await ready();

    await userEvent.keyboard("]cga");

    await waitFor(() => expect(float()).toHaveTextContent("hunk 2/2"));
    expect(backend.of("review_accept").map((c) => c.args)).toEqual([{ space: "notes", path: PLAN, hunk: 1 }]);
    expect(backend.pages[PLAN]).toBe(CLAUDES);
    expect(within(review()).getByTestId("review-counts")).toHaveTextContent("+2 -2");
  });

  it("gr reverts the hunk in hand through the core, as your change", async () => {
    const backend = setup();
    await ready();

    await userEvent.keyboard("]c]cgr");

    await waitFor(() => expect(float()).toHaveTextContent("hunk 2/2"));
    expect(backend.of("review_revert").map((c) => c.args)).toEqual([{ space: "notes", path: PLAN, hunk: 2, reviewed: CLAUDES }]);
    expect(backend.pages[PLAN]).toBe(CLAUDES.replace("Inbox --> Plan --> Board", "Inbox --> Board"));
  });

  it("gr after a newer edit to the Page is refused and writes nothing", async () => {
    const backend = setup();
    await ready();
    const newer = `${CLAUDES}one more line\n`;
    backend.pages[PLAN] = newer;

    await userEvent.keyboard("gr");

    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("changed on disk since it was read"));
    expect(backend.of("review_revert").map((c) => c.args.reviewed)).toEqual([CLAUDES]);
    expect(backend.pages[PLAN]).toBe(newer);
  });

  it("a ticket in review has one action, Mark done (gm), through set_page; gd does nothing there", async () => {
    const IN_REVIEW = "---\ntype: ticket\nstate: review\n---\n# TICK-009\n\nmore\n";
    const backend = setup();
    backend.pages[TICKET] = IN_REVIEW;
    await ready();
    expect(within(review()).queryByRole("button", { name: /Mark done/ })).toBeNull();

    await userEvent.keyboard("]g");
    await waitFor(() => expect(within(review()).getByTitle(TICKET)).toBeInTheDocument());
    const group = within(review()).getByRole("group", { name: "Ticket in review" });
    expect(within(group).getAllByRole("button").map((b) => b.textContent?.trim())).toEqual(["Mark done gm"]);

    await userEvent.keyboard("gd");
    expect(backend.of("set_page")).toEqual([]);
    await userEvent.click(within(group).getByRole("button", { name: /Mark done/ }));
    await waitFor(() => expect(backend.of("set_page").map((c) => c.args)).toEqual([{ space: "notes", path: TICKET, edit: { done: true } }]));
    expect(backend.pages[TICKET]).toContain("status: done");

    backend.outside({ [TICKET]: IN_REVIEW });
    await waitFor(() => expect(within(review()).getByRole("button", { name: /Mark done/ })).toBeInTheDocument());
    await userEvent.keyboard("gm");
    await waitFor(() => expect(backend.of("set_page")).toHaveLength(2));
    expect(backend.of("set_page").at(-1)?.args.edit).toEqual({ done: true });
  });

  it("reverting every hunk marks the Page reverted and moves on to the next pending one", async () => {
    const backend = setup();
    await ready();

    await userEvent.keyboard("grgrgr");

    await waitFor(() => expect(changed()[0]).toEqual([PLAN, "reverted", "plan.md 2m +3 -2"]));
    expect(backend.pages[PLAN]).toBe(BEFORE);
    await waitFor(() => expect(within(review()).getByTitle(TICKET)).toBeInTheDocument());
    expect(appStatus()).toHaveTextContent("1 pending");
    expect(appStatus()).toHaveTextContent("1 reverted");
  });

  it("gA accepts the whole file and ]g goes to the next Page", async () => {
    const backend = setup();
    await ready();

    await userEvent.keyboard("gA");

    await waitFor(() => expect(changed()[0]).toEqual([PLAN, "accepted", "plan.md 2m +3 -2"]));
    expect(backend.of("review_accept").map((c) => c.args.hunk)).toEqual([null]);
    await waitFor(() => expect(within(review()).getByTitle(TICKET)).toBeInTheDocument());
    await userEvent.keyboard("]g");
    await waitFor(() => expect(within(review()).getByTitle(PLAN)).toBeInTheDocument());
    expect(appStatus()).toHaveTextContent("file 1/2");
  });

  it("SPC g d toggles the diff inline and back", async () => {
    setup();
    await ready();

    await userEvent.keyboard(" gd");
    expect(diff()).toHaveAttribute("data-layout", "inline");
    const rows = Array.from(diff().querySelectorAll(".diff-row.del, .diff-row.add")).map((r) => r.textContent?.replace(/\s+/g, " ").trim());
    expect(rows.slice(0, 2)).toEqual(["2 - - [ ] Build TICK-009 [status: todo]", "2 + - [ ] Build TICK-009 [status: in-progress]"]);
    expect(float()).toHaveTextContent("hunk 1/3");

    await userEvent.keyboard(" gd");
    expect(diff()).toHaveAttribute("data-layout", "side-by-side");
  });

  it("the sidebar's Changed list: <cr> diffs a Page, ga accepts it, A accepts every pending one", async () => {
    const backend = setup();
    await ready();
    const row = (path: string) => document.querySelector<HTMLElement>(`[data-kind=changed][data-path="${path}"]`)!;

    await userEvent.click(row(TICKET));
    await waitFor(() => expect(within(review()).getByTitle(TICKET)).toBeInTheDocument());
    row(TICKET).focus();
    await userEvent.keyboard("ga");
    await waitFor(() => expect(row(TICKET)).toHaveAttribute("data-state", "accepted"));

    row(PLAN).focus();
    await userEvent.keyboard("A");
    await waitFor(() => expect(row(PLAN)).toHaveAttribute("data-state", "accepted"));
    expect(backend.of("review_accept").map((c) => [c.args.path, c.args.hunk])).toEqual([
      [TICKET, null],
      [PLAN, null],
    ]);
  });

  it("History under the diff lists the Page's commits; a click shows one, R restores it as a new commit", async () => {
    const backend = setup();
    await ready();
    const history = screen.getByRole("region", { name: "History" });
    expect(Array.from(history.querySelectorAll("[data-commit]")).map((r) => r.textContent?.replace(/\s+/g, " ").trim())).toEqual([
      "fac3038 Claude slate (claude): 1 page 2m",
      "a5bed79 you slate: 3 pages 1h",
    ]);

    await userEvent.click(history.querySelector(`[data-commit="${START.hash}"]`)!);
    await waitFor(() => expect(within(review()).getByTestId("review-byline")).toHaveTextContent("a5bed79 · you · slate: 3 pages"));
    expect(float()).toBeNull();

    screen.getByTestId("diff").closest<HTMLElement>("[data-pane=view]")!.focus();
    await userEvent.keyboard("R");
    await waitFor(() => expect(backend.of("restore_page").map((c) => c.args)).toEqual([{ space: "notes", path: PLAN, hash: START.hash }]));
    expect(backend.pages[PLAN]).toBe(BEFORE);
    expect(await screen.findByRole("status", { name: "Notice" })).toHaveTextContent(`Restored ${PLAN}`);
  });

  it("<esc> goes back from a shown commit to the review", async () => {
    setup();
    await ready();
    await userEvent.click(screen.getByRole("region", { name: "History" }).querySelector(`[data-commit="${START.hash}"]`)!);
    await waitFor(() => expect(float()).toBeNull());
    screen.getByTestId("diff").closest<HTMLElement>("[data-pane=view]")!.focus();

    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(float()).toHaveTextContent("hunk 1/3"));
  });

  it("SPC g g shows the Space's full log in the sidebar; Push is there only with a remote", async () => {
    const backend = setup({ history: { commits: { [PLAN]: [START] }, remote: true } });
    await waitFor(() => expect(screen.getByRole("region", { name: "Review" })).toBeInTheDocument());

    await userEvent.keyboard(" gg");

    await waitFor(() => expect(screen.getByRole("tab", { name: "History", selected: true })).toBeInTheDocument());
    const log = screen.getByRole("list", { name: "History" });
    await waitFor(() => expect(log).toHaveTextContent("a5bed79 you slate: 3 pages"));
    await userEvent.click(screen.getByRole("button", { name: /Push/ }));
    expect(backend.of("push")).toHaveLength(1);
  });

  it("Sync (S, or the branch menu) pulls then pushes, and the status bar says how far ahead/behind", async () => {
    const backend = setup({
      history: { commits: { [PLAN]: [START] }, remote: true, upstream: true, ahead: 2, behind: 1 },
    });
    await waitFor(() => expect(screen.getByRole("region", { name: "Review" })).toBeInTheDocument());

    // The status bar badge: ↑2 ↓1.
    await waitFor(() => expect(screen.getByTestId("status-sync")).toHaveTextContent(/↑2\s*↓1/));

    // History's Sync button runs `sync` (not `push`).
    await userEvent.keyboard(" gg");
    await userEvent.click(await screen.findByRole("button", { name: "Sync S" }));
    expect(backend.of("sync")).toHaveLength(1);
    await waitFor(() => expect(screen.queryByTestId("status-sync")).not.toBeInTheDocument());
  });

  it("Sync saves what is typed first, so it goes too", async () => {
    const backend = fakeBackend({ "a.md": "# A\n" }, { page: "a.md", history: { remote: true, upstream: true } });
    render(App);
    const editor = () => document.querySelector<HTMLElement>(".cm-content");
    await waitFor(() => expect(editor()).toHaveTextContent("# A"));
    editor()!.focus();
    await userEvent.keyboard("onew{Escape}");

    await userEvent.keyboard(" gs");

    await waitFor(() => expect(backend.of("sync")).toHaveLength(1));
    const order = backend.calls.map((c) => c.cmd).filter((c) => c === "save_page" || c === "sync");
    expect(order).toEqual(["save_page", "sync"]);
  });

  it("SPC g s syncs from anywhere", async () => {
    const backend = setup({ history: { commits: { [PLAN]: [START] }, remote: true, upstream: true, ahead: 1 } });
    await waitFor(() => expect(screen.getByRole("region", { name: "Review" })).toBeInTheDocument());

    await userEvent.keyboard(" gs");
    await waitFor(() => expect(backend.of("sync")).toHaveLength(1));
  });

  it("SPC g s and the branch menu's Sync work from WRITE, before REVIEW was ever opened", async () => {
    const backend = setup({ mode: "write", history: { remote: true, upstream: true, ahead: 1 } });
    await waitFor(() => expect(screen.getByTestId("status-sync")).toBeInTheDocument());

    await userEvent.click(screen.getByTestId("status-sync"));
    const item = within(screen.getByRole("menu", { name: "History" })).getByRole("menuitem", { name: /^Sync/ });
    expect(item).not.toHaveAttribute("aria-disabled", "true");
    await userEvent.keyboard("{Escape}");

    await userEvent.keyboard(" gs");
    await waitFor(() => expect(backend.of("sync")).toHaveLength(1));
    await waitFor(() => expect(screen.queryByTestId("status-sync")).not.toBeInTheDocument());
  });

  it("the branch menu has Sync, greyed out without a remote", async () => {
    const plain = setup({ history: { commits: { [PLAN]: [START] } } });
    await waitFor(() => expect(screen.getByRole("region", { name: "Review" })).toBeInTheDocument());

    await userEvent.click(await screen.findByRole("button", { name: /branch main/ }));
    const item = within(screen.getByRole("menu", { name: "History" })).getByRole("menuitem", { name: /^Sync/ });
    expect(item).toHaveAttribute("aria-disabled", "true");
    expect(plain.of("sync")).toHaveLength(0);
  });

  it("without a remote there is no Push", async () => {
    setup();
    await ready();
    await userEvent.keyboard(" gg");
    await waitFor(() => expect(screen.getByRole("tab", { name: "History", selected: true })).toBeInTheDocument());
    expect(screen.queryByRole("button", { name: /Push/ })).toBeNull();
  });

  it("a Space that isn't a git repository is offered git init", async () => {
    const backend = setup({ git: null });

    const offer = await screen.findByRole("region", { name: "Not a git repository" });
    await userEvent.click(within(offer).getByRole("button", { name: /git init/ }));

    expect(backend.of("git_init")).toHaveLength(1);
    await waitFor(() => expect(screen.queryByRole("region", { name: "Not a git repository" })).toBeNull());
  });

  it("follows slate's commits and outside changes", async () => {
    const backend = setup();
    await ready();
    backend.history.review!["notes.md"] = { base: "mine\n", by: "outside", who: "outside slate", time: now };

    await backend.outside({ "notes.md": "mine\nby vim\n" });

    // A Page in no plan lists under Other, after the plans.
    await waitFor(() => expect(changed().at(-1)).toEqual(["notes.md", "pending", "notes.md 0m +1 -0"]));
  });
});

describe("gitsigns in WRITE", () => {
  const editorView = () => EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;

  it("the open Page gets gutter marks against its last commit, and Claude's lines a dim blame on the cursor line", async () => {
    setup({
      mode: "write",
      page: PLAN,
      history: {
        heads: { [PLAN]: BEFORE },
        blame: { [PLAN]: [{ line: 2, by: "claude", who: "Claude", time: now - 14 * 60, short: "fac3038" }] },
      },
    });
    await waitFor(() => expect(document.querySelectorAll(".cm-gitsigns [data-sign]").length).toBe(3));
    expect(Array.from(document.querySelectorAll<HTMLElement>(".cm-gitsigns [data-sign]")).map((m) => m.dataset.sign)).toEqual([
      "changed",
      "added",
      "changed",
    ]);

    editorView().dispatch({ selection: { anchor: editorView().state.doc.line(2).from } });
    await waitFor(() => expect(screen.getByTestId("blame")).toHaveTextContent("Claude, 14m ago"));
  });

  it("follow a commit: the marks clear once slate committed the Page", async () => {
    const backend = setup({ mode: "write", page: PLAN, history: { heads: { [PLAN]: BEFORE } } });
    await waitFor(() => expect(document.querySelectorAll(".cm-gitsigns [data-sign]").length).toBe(3));

    backend.history.heads![PLAN] = CLAUDES;
    await backend.committed();

    await waitFor(() => expect(document.querySelectorAll(".cm-gitsigns [data-sign]").length).toBe(0));
  });
});

describe("REVIEW by mouse: each click does what its key does", () => {
  it("the header's Next hunk and Accept do ]c and ga; Revert does gr", async () => {
    const backend = setup();
    await ready();

    await userEvent.click(within(review()).getByRole("button", { name: "Next hunk" }));
    await waitFor(() => expect(float()).toHaveTextContent("hunk 2/3"));
    await userEvent.click(within(review()).getByRole("button", { name: /^Accept ga/ }));

    await waitFor(() => expect(float()).toHaveTextContent("hunk 2/2"));
    expect(backend.of("review_accept").map((c) => c.args)).toEqual([{ space: "notes", path: PLAN, hunk: 1 }]);
    await userEvent.click(within(review()).getByRole("button", { name: /^Revert gr/ }));
    await waitFor(() => expect(backend.of("review_revert").map((c) => c.args.hunk)).toEqual([1]));
  });

  it("Inline / Side by side switch the layout as SPC g d does", async () => {
    setup();
    await ready();

    await userEvent.click(within(review()).getByRole("button", { name: "Inline" }));
    expect(diff()).toHaveAttribute("data-layout", "inline");
    await userEvent.keyboard(" gd");
    expect(diff()).toHaveAttribute("data-layout", "side-by-side");
    expect(within(review()).getByRole("button", { name: "Side by side" })).toHaveAttribute("aria-pressed", "true");
  });

  it("a right-click on a hunk takes it in hand and its menu's Revert reverts it, as gr does", async () => {
    const backend = setup();
    await ready();

    const third = diff().querySelector<HTMLElement>('[data-hunk="2"]')!;
    fireEvent.contextMenu(third, { clientX: 200, clientY: 200 });
    const menu = screen.getByRole("menu", { name: "Hunk menu: hunk 3" });
    expect(within(menu).getAllByRole("menuitem").map((i) => i.textContent?.replace(/\s+/g, " ").trim())).toEqual([
      "Accept hunk ga",
      "Revert hunk gr",
      "Accept file gA",
      "Next hunk ]c",
      "Previous hunk [c",
    ]);
    await userEvent.click(within(menu).getByRole("menuitem", { name: /Revert hunk/ }));

    await waitFor(() => expect(backend.of("review_revert").map((c) => c.args)).toEqual([{ space: "notes", path: PLAN, hunk: 2, reviewed: CLAUDES }]));
  });
});

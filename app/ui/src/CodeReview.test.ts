// Code reviews in REVIEW: a built ticket (or plan) of a project with Code
// review on is a Code row under its plan, and its card's action opens it
// instead of the Page: the changed files and their inline diffs, walked
// with `]c` `[c` `]f` `[f` or the buttons. What waits, and what git says
// changed, is slate-core's (tested in Rust on real repositories); here
// `invoke` is faked.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { type FakeCodeFile, type FakeOptions, diffSettings, fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const PLAN = "projects/app/plans/2026-12-24-auth/plan.md";
const TICKET = "projects/app/plans/2026-12-24-auth/tickets/TICK-001-login.md";
const SMALL = "projects/app/plans/2026-12-26-typo/plan.md";
const BASE = "3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c";
const HEAD = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";

const config = (codeReview: string) => `| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/app | app | ${codeReview} |\n`;
const ticket = (head = HEAD) =>
  `---\ntype: ticket\nid: TICK-001\nstatus: awaiting-you\nreview_base: ${BASE}\nreview_head: ${head}\n---\n# TICK-001: Login\n`;

const lines = (n: number, name = "line") => Array.from({ length: n }, (_, i) => `${name} ${i + 1}\n`);
const LOGIN = lines(40);
const LOGIN_NOW = [...LOGIN.slice(0, 1), "line two\n", ...LOGIN.slice(2, 29), "extra\n", ...LOGIN.slice(29)];
const FILES: FakeCodeFile[] = [
  { path: "src/login.ts", base: LOGIN.join(""), head: LOGIN_NOW.join("") },
  { path: "src/logo.png", no_text: "binary" },
  { path: "src/session.ts", old_path: "src/cookie.ts", base: "a\nb\n", head: "a\nc\n" },
  { path: "src/gone.ts", base: "x\ny\n" },
  { path: "<img src=x onerror=alert(1)>.md", head: "<b>bold</b>\n" },
];

function setup(options: FakeOptions & { codeReview?: string } = {}) {
  const backend = fakeBackend(
    {
      "_config.md": config(options.codeReview ?? "on"),
      [PLAN]: "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# Auth\n",
      [TICKET]: ticket(),
      [SMALL]: `---\ntype: plan\nsize: small\nstatus: awaiting-you\nreview_base: ${BASE}\nreview_head: ${HEAD}\n---\n# Fix the typo\n`,
    },
    { mode: "review", settings: diffSettings(), git: { branch: "main", uncommitted: 0, pages: [] }, codeReviews: { [TICKET]: FILES, [SMALL]: [] }, ...options },
  );
  render(App);
  return backend;
}

const sidebar = () => screen.getByRole("complementary", { name: "Sidebar" });
const codeRow = (path: string) => sidebar().querySelector<HTMLElement>(`[data-kind=code][data-path="${path}"]`);
const view = () => screen.findByRole("region", { name: "Code review" });
const section = (path: string) => screen.getByRole("region", { name: path });
const rowsOf = (path: string) =>
  Array.from(section(path).querySelectorAll<HTMLElement>(".code-row")).map((r) =>
    [...r.querySelectorAll(".code-n, .code-mark, .code-text")].map((c) => c.textContent?.trim()).join("|"),
  );
const status = () => screen.getByTestId("status-review");
const current = () => screen.getByRole("navigation", { name: "Changed files" }).querySelector("[aria-current=true] .code-name")?.textContent;

async function opened(options: FakeOptions = {}) {
  const backend = setup(options);
  await waitFor(() => expect(codeRow(TICKET)).not.toBeNull());
  await userEvent.click(codeRow(TICKET)!);
  await view();
  await screen.findByRole("region", { name: "src/login.ts" });
  return backend;
}

describe("code reviews in REVIEW's list", () => {
  it("a built ticket and a built plan are Code rows, each under its plan", async () => {
    setup();
    await waitFor(() => expect(codeRow(TICKET)).not.toBeNull());

    expect(codeRow(TICKET)).toHaveTextContent("TICK-001: Login Code");
    expect(codeRow(TICKET)!.closest("ul")).toHaveAccessibleName("Auth");
    expect(codeRow(SMALL)!.closest("ul")).toHaveAccessibleName("Fix the typo");
  });

  it("are listed in a Space without git too", async () => {
    setup({ git: null });
    await waitFor(() => expect(codeRow(TICKET)).not.toBeNull());
    expect(await screen.findByRole("region", { name: "Not a git repository" })).toBeInTheDocument();

    await userEvent.click(codeRow(TICKET)!);
    expect(await view()).toHaveTextContent("TICK-001: Login");
  });

  it("there are none with Code review off", async () => {
    setup({ codeReview: "off" });
    await screen.findAllByText("Nothing changed outside slate this week.");
    expect(sidebar().querySelector("[data-kind=code]")).toBeNull();
  });
});

describe("the Code view", () => {
  it("shows the changed files and an inline diff of each, only the lines around a change", async () => {
    await opened();

    expect(screen.getByTestId("code-range")).toHaveTextContent("3f9c2d1..a1b2c3d");
    expect(screen.getByTestId("code-counts")).toHaveTextContent("+4 -4");
    const files = within(screen.getByRole("navigation", { name: "Changed files" })).getAllByRole("button");
    expect(files.map((f) => f.textContent?.replace(/\s+/g, " ").trim())).toEqual([
      "M login.ts src +2 -1",
      "M logo.png src",
      "R session.ts src +1 -1",
      "D gone.ts src +0 -2",
      "A <img src=x onerror=alert(1)>.md +1 -0",
    ]);
    expect(rowsOf("src/login.ts")).toEqual([
      "1|1||line 1",
      "2||-|line 2",
      "|2|+|line two",
      "3|3||line 3",
      "4|4||line 4",
      "5|5||line 5",
      "27|27||line 27",
      "28|28||line 28",
      "29|29||line 29",
      "|30|+|extra",
      "30|31||line 30",
      "31|32||line 31",
      "32|33||line 32",
    ]);
    expect(Array.from(section("src/login.ts").querySelectorAll(".word")).map((w) => w.textContent)).toEqual(["2", "two"]);
    expect(section("src/session.ts")).toHaveTextContent("src/cookie.ts → src/session.ts");
    expect(section("src/logo.png")).toHaveTextContent("A binary file");
  });

  it("shows more: one gap, the whole file, a folded file", async () => {
    await opened();

    await userEvent.click(within(section("src/login.ts")).getByRole("button", { name: "Show 21 unchanged lines" }));
    expect(rowsOf("src/login.ts")).toHaveLength(34);
    await userEvent.click(within(section("src/login.ts")).getByRole("button", { name: "Whole file" }));
    expect(rowsOf("src/login.ts")).toHaveLength(42);
    await userEvent.click(within(section("src/login.ts")).getByRole("button", { name: "Only the changes" }));
    expect(rowsOf("src/login.ts")).toHaveLength(34);

    // A deleted file's text isn't worth the room until asked for.
    expect(rowsOf("src/gone.ts")).toEqual([]);
    await userEvent.click(within(section("src/gone.ts")).getByRole("button", { name: "Show" }));
    expect(rowsOf("src/gone.ts")).toEqual(["1||-|x", "2||-|y"]);
  });

  it("draws what a repository holds as text, never as HTML", async () => {
    await opened();

    expect(rowsOf("<img src=x onerror=alert(1)>.md")).toEqual(["|1|+|<b>bold</b>"]);
    expect((await view()).querySelector("img, b")).toBeNull();
  });

  it("a very large diff starts folded", async () => {
    await opened({ settings: diffSettings({ large_in_tour: false }), codeReviews: { [TICKET]: [...FILES.slice(0, 1), { path: "data.json", head: lines(601).join("") }] } });

    expect(section("data.json")).toHaveTextContent("A large diff: 601 changed lines.");
    expect(rowsOf("data.json")).toEqual([]);
    await userEvent.keyboard("]c]c");
    await waitFor(() => expect(rowsOf("data.json")).toHaveLength(601));
  });

  it("]c [c walk the hunks over every file, ]f [f the files; the buttons press them", async () => {
    await opened();
    expect(status()).toHaveTextContent("file 1/5");
    expect(status()).toHaveTextContent("hunk 1/2");

    await userEvent.keyboard("]c");
    expect(status()).toHaveTextContent("hunk 2/2");
    await userEvent.keyboard("]c");
    expect(current()).toBe("session.ts");
    await userEvent.keyboard("]c");
    expect(current()).toBe("gone.ts");
    expect(rowsOf("src/gone.ts")).toHaveLength(2);
    await userEvent.keyboard("[[c[[c");
    expect(current()).toBe("login.ts");
    expect(status()).toHaveTextContent("hunk 2/2");

    await userEvent.keyboard("]f");
    expect(current()).toBe("logo.png");
    await userEvent.keyboard("[[f[[f");
    expect(current()).toBe("login.ts");

    await userEvent.click(screen.getByRole("button", { name: "Next file" }));
    await userEvent.click(screen.getByRole("button", { name: "Next hunk" }));
    expect(current()).toBe("session.ts");
    await userEvent.click(screen.getByRole("button", { name: "Previous hunk" }));
    await userEvent.click(screen.getByRole("button", { name: "Previous file" }));
    expect(current()).toBe("login.ts");
  });

  it("<esc> and a changed Page go back to the Pages; Open ticket opens it in WRITE", async () => {
    await opened();
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("region", { name: "Code review" })).toBeNull();

    await userEvent.click(codeRow(TICKET)!);
    await userEvent.click(await screen.findByRole("button", { name: "Open ticket" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Close Page" })).toBeInTheDocument());
  });

  it("says when it can't be opened, and tries again", async () => {
    const backend = setup();
    backend.fail("code_review", "commit 3f9c2d1 isn't in ~/git/app on this computer");
    await waitFor(() => expect(codeRow(TICKET)).not.toBeNull());
    await userEvent.click(codeRow(TICKET)!);
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("commit 3f9c2d1 isn't in ~/git/app"));

    backend.fail("code_review", null);
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("region", { name: "src/login.ts" })).toBeInTheDocument();
  });

  it("reads again when a build moves the commits, and closes once the ticket no longer waits", async () => {
    const backend = await opened();

    await backend.outside({ [TICKET]: ticket("b".repeat(40)) });
    await waitFor(() => expect(screen.getByTestId("code-range")).toHaveTextContent("3f9c2d1..bbbbbbb"));

    await backend.outside({ [TICKET]: ticket().replace("awaiting-you", "done") });
    await waitFor(() => expect(screen.queryByRole("region", { name: "Code review" })).toBeNull());
    expect(await screen.findByText("TICK-001: Login isn't waiting for a code review any more")).toBeInTheDocument();
    expect(codeRow(TICKET)).toBeNull();
  });
});

describe("a card waiting for its code review", () => {
  const card = (title: string) =>
    waitFor(() => {
      const found = [...document.querySelectorAll<HTMLElement>("[data-card]")].find((c) => c.querySelector("[data-card-title]")?.textContent?.includes(title));
      if (!found) throw new Error(`no card ${title}`);
      return found;
    });

  it("on the Board, its action opens the code review instead of the Page", async () => {
    const backend = setup({ mode: "plan" });
    const login = await card("Login");
    expect(login).toHaveTextContent("Review TICK-001's code");

    await userEvent.click(login);

    expect(await view()).toHaveTextContent("TICK-001: Login");
    await screen.findByRole("region", { name: "src/login.ts" });
    expect(backend.of("code_review").map((c) => c.args)).toEqual([{ space: "notes", path: TICKET, whole: false }]);
    expect(backend.of("review_diff")).toEqual([]);
  });

  it("with Code review off, it opens the Page's review as before", async () => {
    const backend = setup({ mode: "plan", codeReview: "off" });
    const login = await card("Login");
    expect(login).toHaveTextContent("Review TICK-001");
    expect(login).not.toHaveTextContent("code");

    await userEvent.click(login);

    await waitFor(() => expect(backend.of("review_diff").map((c) => c.args.path)).toContain(TICKET));
    expect(backend.of("code_review")).toEqual([]);
  });

  it("in TODAY, <cr> opens the code review", async () => {
    setup({ mode: "today" });
    await userEvent.click(await screen.findByText("TICK-001: Login"));
    expect(await view()).toHaveTextContent("TICK-001: Login");
  });
});

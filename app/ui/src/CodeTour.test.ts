// The Tour of a code review: a step at a time, what its build wrote beside the
// changes it is about. Its comments, range and hunk in hand are Diff's and
// Hunks' too, and Hunks follows its order. Reading the steps and finding their
// changes is slate-core's (tested in Rust); here `invoke` is faked.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { emit } from "@tauri-apps/api/event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { CODE_TOUR_EVENT, type Settings } from "./lib/api";
import { type FakeCodeFile, type FakeComment, type FakeOptions, type FakeTourStep, defaultAgents, diffSettings, fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const TICKET = "projects/app/plans/2026-12-24-auth/tickets/TICK-001-login.md";
const BASE = "3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c";
const LAST = "99aa88bb77cc66dd55ee44ff33a1b2c3d4e5f607";
const HEAD = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";

const lines = Array.from({ length: 60 }, (_, i) => `line ${i + 1}\n`);
/** `lines` with some of them (by number) another text. */
const login = (more: Record<number, string>) => lines.map((l, i) => more[i + 1] ?? l).join("");
const NOW = { 2: "two\n", 40: "forty\n" };
const LOGIN = "src/login.ts";
const TEST = "src/login.test.ts";
const FILES: FakeCodeFile[] = [
  { path: "README.md", base: "a\n", head: "b\n" },
  { path: TEST, head: "test\n" },
  { path: LOGIN, base: login({}), head: login(NOW) },
];
const STEPS: FakeTourStep[] = [
  { title: "Forty comes first", text: "The `forty` line is\nwhat the rest needs.", unsure: "Is forty enough?", hunks: [`${LOGIN}#1`] },
  {
    title: "Then two",
    text: "See <b>this</b> ![x](https://example.com/x.png)",
    refs: [
      { text: "src/login.ts:2", state: "changed" },
      { text: "src/old.ts:1-4", state: "gone" },
      { text: "src/login.ts:40", state: "here" },
    ],
    hunks: [LOGIN],
  },
  { title: "Tests", text: "One test.", hunks: [TEST] },
];

function setup(options: FakeOptions = {}, comments: FakeComment[] = []) {
  const backend = fakeBackend(
    {
      "_config.md": "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/app | app | on |\n",
      "projects/app/plans/2026-12-24-auth/plan.md": "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# Auth\n",
      [TICKET]: `---\ntype: ticket\nid: TICK-001\nstatus: awaiting-you\nreview_base: ${BASE}\nreview_head: ${HEAD}\n---\n# TICK-001: Login\n`,
    },
    {
      mode: "review",
      settings: diffSettings({ open_in: "tour" }),
      codeReviews: { [TICKET]: FILES },
      codeComments: { [TICKET]: { comments } },
      codeTours: { [TICKET]: STEPS },
      ...options,
    },
  );
  render(App);
  return backend;
}
const codeRow = () => screen.getByRole("complementary", { name: "Sidebar" }).querySelector<HTMLElement>("[data-kind=code]");
async function open() {
  await userEvent.click(await waitFor(() => codeRow() ?? Promise.reject(new Error("no Code row"))));
  await screen.findByTestId("code-range");
}
async function opened(options: FakeOptions = {}, comments: FakeComment[] = []) {
  const backend = setup(options, comments);
  await open();
  return backend;
}

const styles = () => within(screen.getByRole("group", { name: "Style" })).getAllByRole("button");
const pressed = () => styles().filter((b) => b.getAttribute("aria-pressed") === "true").map((b) => b.textContent);
const title = () => screen.getByRole("heading", { level: 2, name: /./ }).textContent;
const says = () => screen.getByRole("region", { name: "What this step says" });
const at = () => screen.getByTestId("tour-at").textContent;
const steps = () => within(screen.getByRole("navigation", { name: "Steps" })).getAllByRole("button");
const key = (name: RegExp) => within(screen.getByRole("toolbar", { name: "This step" })).getByRole("button", { name });
/** The files that show, as their regions are called. */
const shown = () => [...document.querySelectorAll("[data-hunk]")].map((f) => f.getAttribute("aria-label"));
const inHand = () => document.querySelector("[data-in-hand] .code-text")?.textContent?.trim();
const summary = () => screen.getByRole("region", { name: "Summary" });
const counts = () => within(summary()).getAllByRole("listitem").slice(0, 5).map((l) => l.textContent?.replace(/\s+/g, " ").trim());
const save = (field: HTMLElement) => fireEvent.keyDown(field, { key: "Enter", metaKey: true });
const strip = () => within(screen.getByRole("navigation", { name: "Hunks" })).getAllByRole("button").map((b) => b.getAttribute("aria-label"));
const NONE = "This change has no tour: here it is in Hunks";

describe("the Tour", () => {
  it("steps with j and k, and with the buttons, to what no step has and the summary", async () => {
    await opened();
    expect(pressed()).toEqual(["Tour"]);
    expect([title(), at(), shown()]).toEqual(["Forty comes first", "1 of 3", ["src/login.ts, line 40"]]);
    expect(key(/^Previous/)).toBeDisabled();

    await userEvent.keyboard("j");
    // Both hunks of the file, under one header.
    expect([title(), at(), shown()]).toEqual(["Then two", "2 of 3", [LOGIN]]);
    await userEvent.keyboard("k");
    expect(title()).toBe("Forty comes first");
    await userEvent.keyboard("k");
    expect(title()).toBe("Forty comes first");

    await userEvent.click(key(/^Next/));
    await userEvent.click(key(/^Next/));
    expect([title(), at(), shown()]).toEqual(["Tests", "3 of 3", ["src/login.test.ts, line 1"]]);
    await userEvent.click(key(/^Next/));
    expect([title(), at(), shown()]).toEqual(["Not in the tour", "Not in the tour", ["README.md, line 1"]]);
    await userEvent.click(key(/^Previous/));
    expect(title()).toBe("Tests");

    await userEvent.keyboard("jj");
    expect(counts()).toEqual(["0 fine", "0 with a comment of yours", "0 skipped", "4 looked at in the Tour", "0 not looked at"]);
    await userEvent.keyboard("j");
    expect(summary()).toBeInTheDocument();
    await userEvent.keyboard("k");
    expect(title()).toBe("Not in the tour");

    expect(steps().map((b) => b.getAttribute("aria-label"))).toEqual(["Step 1: Forty comes first", "Step 2: Then two", "Step 3: Tests", "Not in the tour: 1"]);
    await userEvent.click(steps()[1]);
    expect(title()).toBe("Then two");
    expect(steps()[1]).toHaveAttribute("aria-current", "step");
  });

  it("shows what a step says as text, its doubt apart, and which of its lines changed since", async () => {
    await opened();
    expect(says()).toHaveTextContent("The forty line is what the rest needs.");
    expect(within(says()).getByText("forty").tagName).toBe("CODE");
    expect(within(says()).getByRole("note", { name: "Unsure" })).toHaveTextContent("Is forty enough?");

    await userEvent.keyboard("j");
    expect(says()).toHaveTextContent("See <b>this</b> ![x](https://example.com/x.png)");
    expect(says().querySelector("b, img, a")).toBeNull();
    expect(within(says()).queryByRole("note")).toBeNull();
    expect(within(within(says()).getByRole("list", { name: "Changed since" })).getAllByRole("listitem").map((l) => l.textContent)).toEqual([
      "src/login.ts:2 changed since this step was written",
      "src/old.ts:1-4 isn't there any more",
    ]);
  });

  it("a comment made in it shows in Diff and in Hunks too", async () => {
    const backend = await opened();
    await userEvent.keyboard("{ArrowDown}c");
    const field = await screen.findByRole("textbox", { name: "Comment on line 40 of src/login.ts" });
    await userEvent.keyboard("Why forty?");
    await save(field);
    const thread = () => screen.findByRole("article", { name: "Comment: Why forty?" });
    await thread();
    // The step stays: there may be more to say of it.
    expect(title()).toBe("Forty comes first");
    expect(backend.of("edit_code_review").map((c) => c.args.edit)).toEqual([
      { kind: "comment", location: { path: LOGIN, line: 40, old: false }, quote: "forty", at: HEAD, text: "Why forty?" },
    ]);

    await userEvent.keyboard("1");
    expect(within(screen.getByRole("region", { name: LOGIN })).getByRole("article")).toBe(await thread());
    expect(inHand()).toBe("forty");
    await userEvent.keyboard("2");
    expect(shown()).toEqual(["src/login.ts, line 40"]);
    expect(await thread()).toBeInTheDocument();
  });

  it("the arrows and a click take a line, ]c [c the hunks of the step, n a nit on it", async () => {
    await opened();
    await userEvent.keyboard("j");
    expect(inHand()).toBe("line 2");
    await userEvent.keyboard("]c");
    expect(inHand()).toBe("line 40");
    await userEvent.keyboard("]c");
    expect([inHand(), title()]).toEqual(["line 40", "Then two"]);
    // From the lines around one hunk to those around the other.
    await userEvent.keyboard("[[c{ArrowDown}{ArrowDown}{ArrowDown}{ArrowDown}{ArrowDown}");
    expect(inHand()).toBe("line 37");
    await userEvent.keyboard("{ArrowUp}");
    expect(inHand()).toBe("line 5");
    await userEvent.click([...document.querySelectorAll<HTMLElement>("[data-hunk] .code-row")][2]);
    expect([inHand(), title()]).toEqual(["two", "Then two"]);
    await userEvent.click(key(/^Nit/));
    expect(await screen.findByRole("textbox", { name: "Comment on line 2 of src/login.ts" })).toHaveValue("NBD: ");
  });

  it("keeps the hunk in hand over the styles, and what it showed counts as looked at in Hunks", async () => {
    await opened();
    await userEvent.keyboard("j2");
    expect(strip()).toEqual([
      "src/login.ts, line 40: looked at in the Tour",
      "src/login.ts, line 2: looked at in the Tour",
      "src/login.test.ts, line 1: not looked at",
      "README.md, line 1: not looked at",
    ]);
    expect(shown()).toEqual(["src/login.ts, line 2"]);
    await userEvent.keyboard("]c3");
    expect([title(), shown()]).toEqual(["Tests", ["src/login.test.ts, line 1"]]);
    await userEvent.keyboard(" gv");
    expect(pressed()).toEqual(["Diff"]);
    expect(inHand()).toBe("test");
  });

  it("is about the whole change: not by commit, which it says", async () => {
    await opened();
    expect(screen.getByRole("button", { name: "By commit" })).toBeDisabled();
    await userEvent.keyboard("gc");
    expect(await screen.findByText(/^The Tour is about the whole change/)).toBeInTheDocument();
    expect(pressed()).toEqual(["Tour"]);
  });

  it("since your last review passes over the steps with nothing new, which are still there to open", async () => {
    const fresh: FakeCodeFile[] = [{ path: TEST, head: "test\n" }];
    await opened({ codeRounds: { [TICKET]: { since: LAST, files: fresh } }, codeTours: { [TICKET]: [STEPS[0], { ...STEPS[1], refs: [] }, STEPS[2]] } });
    expect([title(), at()]).toEqual(["Tests", "3 of 3"]);
    expect(steps()[0]).toHaveAccessibleName("Step 1: Forty comes first (nothing new)");
    await userEvent.keyboard("k");
    expect(title()).toBe("Tests");
    await userEvent.click(steps()[0]);
    expect(title()).toBe("Forty comes first");
    expect(screen.getByText("Nothing in this step has changed since your last review.")).toBeInTheDocument();
    // No line is in hand there, so there is nothing to comment on.
    expect(key(/^Comment/)).toBeDisabled();
    await userEvent.keyboard("c");
    expect(screen.queryByRole("textbox", { name: /Comment on/ })).toBeNull();
    await userEvent.keyboard("j");
    expect(title()).toBe("Tests");
  });

  it("with nothing changed says so", async () => {
    await opened({ codeReviews: { [TICKET]: [] } });
    expect(await screen.findByText("Nothing changed between these commits.")).toBeInTheDocument();
    await userEvent.keyboard("jkc]c]f");
    expect(screen.getByText("Nothing changed between these commits.")).toBeInTheDocument();
  });

  it("ends the review as the other styles do", async () => {
    const backend = await opened();
    await userEvent.click(screen.getByRole("button", { name: "Summary" }));
    await userEvent.click(within(summary()).getByRole("button", { name: /^Approve/ }));
    await waitFor(() => expect(backend.of("approve_code_review")).toHaveLength(1));
  });
});

describe("Hunks, with a tour", () => {
  it("follows the order of its steps, each hunk once under its step, then what is in none", async () => {
    await opened({ settings: diffSettings({ open_in: "hunks" }) });
    expect(strip().map((l) => l!.split(": ")[0])).toEqual(["src/login.ts, line 40", "src/login.ts, line 2", "src/login.test.ts, line 1", "README.md, line 1"]);
    expect(shown()).toEqual(["src/login.ts, line 40"]);
    expect(screen.getByText("Step 1: Forty comes first")).toBeInTheDocument();
    await userEvent.keyboard("]c");
    expect(screen.getByText("Step 2: Then two")).toBeInTheDocument();
    await userEvent.keyboard("]c]c");
    expect(shown()).toEqual(["README.md, line 1"]);
    expect(screen.queryByText(/^Step \d/)).toBeNull();
  });
});

describe("Open in Tour when a change is over so many lines", () => {
  // FILES: 2 added and 2 removed, 1 added, 1 and 1.
  const over = (large: number, more: FakeOptions = {}) => opened({ settings: diffSettings({ large }), ...more });

  it("opens a bigger one in Tour, whatever the others open in", async () => {
    await over(6);
    expect(pressed()).toEqual(["Tour"]);
    await userEvent.keyboard("1{Escape}");
    await open();
    expect(pressed()).toEqual(["Tour"]);
  });

  it("leaves one of just so many lines, and every one with it off, as it was", async () => {
    await over(7);
    expect(pressed()).toEqual(["Diff"]);
  });

  it("is a setting that can be off", async () => {
    await opened({ settings: diffSettings({ large: 1, large_in_tour: false }) });
    expect(pressed()).toEqual(["Diff"]);
  });

  it("with no tour opens it in Hunks, and says why", async () => {
    await over(6, { codeTours: {} });
    expect(pressed()).toEqual(["Hunks"]);
    expect(await screen.findByText(NONE)).toBeInTheDocument();
  });
});

describe("the Tour, written by another model", () => {
  type Tours = NonNullable<FakeOptions["codeTours"]>;
  type Runs = NonNullable<FakeOptions["codeTourRuns"]>;
  const WHY = "Claude Code's limit is reached";
  const writes = (more: Partial<Settings["code_review"]> = {}) => {
    const settings = diffSettings({ open_in: "tour", ...more });
    settings.agents = { ...defaultAgents(), steps: { tour: { agent: "claude", model: "haiku" } } };
    return settings;
  };
  /** What the app's event says: it was asked for, or ended. */
  const told = () => emit(CODE_TOUR_EVENT, { space: "notes", path: TICKET });
  const button = () => screen.getByRole("button", { name: "Write the tour" });
  const quiet = () => screen.queryByText("The tour is being written");

  it("opens in Hunks while it is being written, and takes it in without moving", async () => {
    const [codeTours, codeTourRuns] = [{}, { [TICKET]: { writing: true, run: 1 } }] as [Tours, Runs];
    const backend = await opened({ settings: writes(), codeTours, codeTourRuns });
    expect(pressed()).toEqual(["Hunks"]);
    expect(quiet()).toBeInTheDocument();
    expect(screen.queryByText(NONE)).toBeNull();
    await userEvent.keyboard("]cc");
    await userEvent.type(await screen.findByRole("textbox"), "Half a");
    const before = inHand();

    codeTours[TICKET] = STEPS;
    delete codeTourRuns[TICKET];
    await told();
    await backend.outside({ "projects/app/plans/2026-12-24-auth/reviews/2026-12-24-tick-001-code.md": "x" });
    await waitFor(() => expect(quiet()).toBeNull());
    expect(pressed()).toEqual(["Hunks"]);
    expect(screen.getByRole("textbox")).toHaveValue("Half a");
    expect(inHand()).toBe(before);
    await fireEvent.keyDown(screen.getByRole("textbox"), { key: "Escape" });
    await userEvent.keyboard("3");
    expect(steps()).toHaveLength(4);
  });

  it("with none, Write the tour is in the Tour, which 3 and SPC g v go to", async () => {
    const [codeTours, codeTourRuns]: [Tours, Runs] = [{}, {}];
    const backend = await opened({ settings: writes(), codeTours, codeTourRuns });
    expect(pressed()).toEqual(["Hunks"]);
    expect(await screen.findByText(NONE)).toBeInTheDocument();
    await userEvent.keyboard("3");
    expect(pressed()).toEqual(["Tour"]);
    expect(screen.getByText("This change has no tour yet.")).toBeInTheDocument();
    // Nothing is in hand there, so no key does anything to what doesn't show.
    await userEvent.keyboard("jc]c");
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(screen.getByText("This change has no tour yet.")).toBeInTheDocument();
    await userEvent.keyboard(" gv");
    expect(pressed()).toEqual(["Diff"]);
    await userEvent.keyboard(" gv gv");
    expect(pressed()).toEqual(["Tour"]);

    await userEvent.click(button());
    expect(backend.of("write_code_tour").map((c) => c.args)).toEqual([{ space: "notes", path: TICKET }]);
    expect(button()).toBeDisabled();
    expect(button()).toHaveAttribute("title", "It is being written");

    codeTours[TICKET] = STEPS;
    delete codeTourRuns[TICKET];
    await told();
    await waitFor(() => expect(title()).toBe("Forty comes first"));
  });

  it("a failure opens Hunks with a toast that says why, once, and can be tried again", async () => {
    const codeTourRuns: Runs = { [TICKET]: { failed: WHY, run: 1 } };
    const backend = await opened({ settings: writes(), codeTours: {}, codeTourRuns });
    expect(pressed()).toEqual(["Hunks"]);
    const toast = `No tour: ${WHY}`;
    expect(await screen.findByText(toast)).toBeInTheDocument();
    expect(screen.queryByText(NONE)).toBeNull();

    await userEvent.keyboard("3");
    expect(screen.getByText(`There is no tour: ${WHY}`)).toBeInTheDocument();
    await userEvent.click(button());
    expect(backend.of("write_code_tour")).toHaveLength(1);
    // That fails too, for another reason: said there, in the Tour.
    codeTourRuns[TICKET] = { failed: "it took more than 10 min", run: 2 };
    await told();
    expect(await screen.findByText("No tour: it took more than 10 min")).toBeInTheDocument();
    expect(pressed()).toEqual(["Tour"]);
    expect(button()).toBeEnabled();

    await backend.outside({ [TICKET]: backend.pages[TICKET] });
    await userEvent.keyboard("{Escape}");
    await open();
    expect(screen.getAllByText("No tour: it took more than 10 min")).toHaveLength(1);
  });

  it("a tour that couldn't be brought up to date opens in Hunks too, and is there", async () => {
    const backend = await opened({ settings: writes(), codeTourRuns: { [TICKET]: { failed: WHY, run: 1 } } });
    expect(pressed()).toEqual(["Hunks"]);
    await userEvent.keyboard("3");
    expect(title()).toBe("Forty comes first");
    expect(screen.getByText(`This tour isn't up to date: ${WHY}`)).toBeInTheDocument();
    await userEvent.click(button());
    expect(backend.of("write_code_tour")).toHaveLength(1);
  });

  it("the builder's tour that changes with no new commit is read again, at the step in hand", async () => {
    const codeTours: Tours = { [TICKET]: STEPS };
    const backend = await opened({ codeTours });
    await userEvent.keyboard("j]c");
    const before = inHand();
    codeTours[TICKET] = [STEPS[0], { ...STEPS[1], title: "Then two, again" }, STEPS[2]];
    await backend.outside({ "projects/app/plans/2026-12-24-auth/reviews/2026-12-24-tick-001-code.md": "x" });
    await waitFor(() => expect(title()).toBe("Then two, again"));
    expect([at(), inHand()]).toEqual(["2 of 3", before]);
    // With the builder writing them, nothing is asked of another model.
    expect(backend.of("code_tour")).toHaveLength(0);
  });

  it("with builds not asked for tours it is as if none were set", async () => {
    await opened({ settings: writes({ tour: false }), codeTours: {} });
    await userEvent.keyboard("3");
    expect(pressed()).toEqual(["Hunks"]);
  });
});

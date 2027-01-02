// WRITE's grill form: a grill round Page previews as a form (accept,
// answer, reopen, the all-answered transition, Copy next, rephrase;
// folding is `GrillFold.test.ts`), the
// raw markdown stays a layout toggle away, and the keys are the grill keys
// shared with BOARD's answer split. Every write goes through the slate-core
// commands (faked here; their effect on files is tested in Rust).
import { EditorView } from "@codemirror/view";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const PLAN = "Projects/slate/plans/v1/plan.md";
const ROUND = "Projects/slate/plans/v1/grill/round-02.md";
const LOOSE = "Notes/grill/questions.md";

const roundText = (status = "awaiting-you") =>
  `---\ntype: grill-round\nstatus: ${status}\n---\n# Grill — round 2\n\n* [x] **Q1 — Card ids?**\n  * suggestion: slugs\n  * answer:\n* [ ] **Q2 — Done dates?**\n  * suggestion: ISO dates\n  * why: they sort\n  * answer:\n* [ ] **Q3 — Columns?**\n  * suggestion: four\n  * answer:\n`;

const pages = (): Record<string, string> => ({
  [PLAN]: "---\ntype: plan\nstate: active\n---\n# Plan — v1\n",
  [ROUND]: roundText(),
  [LOOSE]: "---\ntype: grill-round\nstatus: answered\ndone: 2026-12-20\n---\n* [x] **Q1 — Only?**\n  * suggestion: yes\n  * answer: no\n",
  "a.md": "# Hello\n* [ ] task\n",
});

function editorText(): string {
  return EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!.state.doc.toString();
}

const form = () => screen.getByRole("region", { name: "Grill round" });
const question = (id: string) => within(form()).getByRole("article", { name: `Question ${id}` });
const active = () => form().querySelector("[aria-current=true]")?.getAttribute("data-question");

async function openRound(path = ROUND, options: Parameters<typeof fakeBackend>[1] = {}) {
  const backend = fakeBackend(pages(), { page: path, ...options });
  render(App);
  await screen.findByRole("region", { name: "Grill round" });
  await waitFor(() => expect(editorText()).toContain("type: grill-round"));
  return backend;
}

describe("a grill round in WRITE", () => {
  it("Copy next (gn) is a quiet button: Save and next is the one that stands out", async () => {
    await openRound();

    const copy = within(form()).getByRole("button", { name: /^Copy next/ });
    expect(copy).toHaveClass("btn-quiet");
    expect(copy).not.toHaveClass("btn-secondary");
    expect(within(form()).getAllByRole("button", { name: /^Save and next/ })[0]).toHaveClass("btn-primary");
  });

  it("previews as a form: each question a card with its body, suggestion, notes, Accept and an answer box; ticked ones show their answer", async () => {
    await openRound();

    expect(screen.queryByRole("article", { name: "Preview" })).toBeNull();
    expect(within(form()).getByTestId("grill-status")).toHaveTextContent("Awaiting you");
    expect(within(form()).getByTestId("grill-counts")).toHaveTextContent("1 answered · 2 open");
    const q2 = question("Q2");
    expect(q2).toHaveTextContent("Done dates?");
    // The suggestion and its reason, without their raw labels.
    expect(within(q2).getByTestId("suggestion")).toHaveTextContent("Claude suggests ISO dates they sort");
    expect(within(q2).getByTestId("why")).toHaveTextContent(/^they sort$/);
    expect(q2).not.toHaveTextContent("suggestion:");
    expect(q2).not.toHaveTextContent("why:");
    expect(within(q2).getByRole("button", { name: "Accept suggestion" })).toBeEnabled();
    expect(within(q2).getByRole("textbox", { name: "Answer Q2" })).toBeInTheDocument();
    // An answered question is one line: the question and how it was answered.
    const q1 = question("Q1");
    expect(q1).toHaveAttribute("data-collapsed", "true");
    expect(q1.textContent?.replace(/\s+/g, " ").trim()).toBe("Q1 Card ids? · accepted");
    expect(within(q1).queryByRole("textbox")).toBeNull();
    expect(within(q1).queryByTestId("suggestion")).toBeNull();
    // The first open question is in hand.
    expect(active()).toBe("Q2");
    expect(q2).not.toHaveAttribute("data-collapsed");
  });

  it("a click on a ticked question's line opens it up in hand, with its answer and Reopen; moving on folds it again", async () => {
    await openRound();

    await userEvent.click(within(question("Q1")).getByRole("button", { name: /Card ids\?/ }));

    expect(active()).toBe("Q1");
    expect(question("Q1")).not.toHaveAttribute("data-collapsed");
    expect(within(question("Q1")).getByRole("note")).toHaveTextContent("Suggestion accepted");
    expect(within(question("Q1")).getByRole("button", { name: "Reopen" })).toBeInTheDocument();
    form().focus();
    await userEvent.keyboard("]q");
    expect(active()).toBe("Q2");
    expect(question("Q1")).toHaveAttribute("data-collapsed", "true");
  });

  it("<cr> on an answered question in hand opens it up; o reopens it", async () => {
    const backend = await openRound();
    form().focus();
    await userEvent.keyboard("[[q");
    expect(question("Q1")).toHaveAttribute("data-collapsed", "true");

    await userEvent.keyboard("{Enter}");
    expect(question("Q1")).not.toHaveAttribute("data-collapsed");
    expect(backend.of("reopen_grill")).toEqual([]);
    await userEvent.keyboard("o");

    await waitFor(() => expect(backend.of("reopen_grill").map((c) => c.args.question)).toEqual(["Q1"]));
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Answer Q1" })).toHaveFocus());
  });

  it("1, 2 or 3 off the answer box pick that option of the open question in hand", async () => {
    const options = "* [ ] **Q2 — Done dates?**\n  * suggestion: ISO dates\n  * options: ISO dates | Inline tags | Git history\n  * answer:\n";
    const backend = fakeBackend({ ...pages(), [ROUND]: roundText().replace("* [ ] **Q2 — Done dates?**\n  * suggestion: ISO dates\n  * why: they sort\n  * answer:\n", options) }, { page: ROUND });
    render(App);
    await screen.findByRole("region", { name: "Grill round" });
    await waitFor(() => expect(active()).toBe("Q2"));
    form().focus();

    await userEvent.keyboard("2");

    expect(screen.getByRole("textbox", { name: "Answer Q2" })).toHaveValue("Inline tags");
    expect(backend.of("answer_grill")).toEqual([]);
  });

  it("a suggestion over several lines shows every line, and comes through Accept and Reopen unchanged", async () => {
    const long = "* [ ] **Q2 — Done dates?**\n  * suggestion: five.\n    Standard: Grill, then Build.\n    Quick: never a spec.\n  * why: they\n    sort\n  * options: ISO\n    dates | Inline tags\n  * answer:\n";
    const text = roundText().replace("* [ ] **Q2 — Done dates?**\n  * suggestion: ISO dates\n  * why: they sort\n  * answer:\n", long);
    const backend = fakeBackend({ ...pages(), [ROUND]: text }, { page: ROUND });
    render(App);
    await screen.findByRole("region", { name: "Grill round" });

    const lines = within(question("Q2")).getByText(/^five\./);
    expect(lines.textContent).toBe("five.\nStandard: Grill, then Build.\nQuick: never a spec.");
    expect(lines).toHaveClass("whitespace-pre-line");
    const why = within(question("Q2")).getByTestId("why");
    expect(why.textContent).toBe("they\nsort");
    expect(why).toHaveClass("whitespace-pre-line");
    // An option is one line, wherever the note was wrapped.
    expect(within(question("Q2")).getByRole("button", { name: /ISO dates/ })).toBeInTheDocument();

    await userEvent.click(within(question("Q2")).getByRole("button", { name: "Accept suggestion" }));
    await waitFor(() => expect(backend.pages[ROUND]).toContain(long.replace("[ ]", "[x]")));
    await userEvent.click(within(question("Q2")).getByRole("button", { name: /Done dates/ }));
    expect(within(question("Q2")).getByText(/^five\./).textContent).toContain("\nQuick: never a spec.");
    await userEvent.click(within(question("Q2")).getByRole("button", { name: /Reopen/ }));
    await waitFor(() => expect(backend.pages[ROUND]).toBe(text));
  });

  it("an answer over several lines shows every line, and Reopen clears all of them", async () => {
    const text = roundText().replace("slugs\n  * answer:\n", "slugs\n  * answer: numbers,\n    never reused\n");
    const backend = fakeBackend({ ...pages(), [ROUND]: text }, { page: ROUND });
    render(App);
    await screen.findByRole("region", { name: "Grill round" });

    await userEvent.click(within(question("Q1")).getByRole("button", { name: /Card ids/ }));
    const answer = within(question("Q1")).getByText(/^Answered:/);
    expect(answer.textContent).toBe("Answered: numbers,\nnever reused");
    expect(answer).toHaveClass("whitespace-pre-line");
    await userEvent.click(within(question("Q1")).getByRole("button", { name: /Reopen/ }));
    await waitFor(() => expect(backend.pages[ROUND]).toContain("* [ ] **Q1 — Card ids?**\n  * suggestion: slugs\n  * answer:\n* [ ] **Q2"));
  });

  it("Accept ticks the question through answer_grill and the editor shows the core's write", async () => {
    const backend = await openRound();

    await userEvent.click(within(question("Q2")).getByRole("button", { name: "Accept suggestion" }));

    await waitFor(() => expect(editorText()).toContain("* [x] **Q2 — Done dates?**"));
    expect(backend.of("answer_grill").map((c) => [c.args.path, c.args.question, c.args.answer])).toEqual([
      [ROUND, "Q2", null],
    ]);
    // Answered and no longer in hand: one line saying it was accepted.
    await waitFor(() => expect(question("Q2")).toHaveAttribute("data-collapsed", "true"));
    expect(question("Q2")).toHaveTextContent("· accepted");
    expect(active()).toBe("Q3");
  });

  it("an answer fills answer: then ticks; Enter saves it and the next open question's box takes focus", async () => {
    const backend = await openRound();

    await userEvent.type(within(question("Q2")).getByRole("textbox", { name: "Answer Q2" }), "ISO, always{Enter}");

    await waitFor(() => expect(backend.pages[ROUND]).toContain("  * answer: ISO, always"));
    expect(backend.pages[ROUND]).toContain("* [x] **Q2 — Done dates?**");
    await waitFor(() => expect(editorText()).toContain("  * answer: ISO, always"));
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Answer Q3" })).toHaveFocus());
    expect(question("Q2")).toHaveAttribute("data-collapsed", "true");
    expect(question("Q2")).toHaveTextContent("ISO, always");
  });

  it("Save with an empty answer isn't written", async () => {
    const backend = await openRound();

    await userEvent.click(within(question("Q2")).getByRole("button", { name: "Save and next" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Type an answer first");
    expect(backend.of("answer_grill")).toEqual([]);
  });

  it("when the last question is ticked the round reads answered (status and done set by the core)", async () => {
    const backend = await openRound();

    await userEvent.click(within(question("Q2")).getByRole("button", { name: "Accept suggestion" }));
    await waitFor(() => expect(active()).toBe("Q3"));
    await userEvent.click(within(question("Q3")).getByRole("button", { name: "Accept suggestion" }));

    await waitFor(() => expect(within(form()).getByTestId("grill-status")).toHaveTextContent("Answered"));
    expect(within(form()).getByTestId("grill-counts")).toHaveTextContent("3 answered · 0 open");
    expect(await within(form()).findByRole("status", { name: "Round answered" })).toHaveTextContent("3/3 answered");
    expect(backend.pages[ROUND]).toContain("status: answered\ndone: 2026-12-24");
    await waitFor(() => expect(editorText()).toContain("status: answered\ndone: 2026-12-24"));
  });

  it("Reopen unticks through the core, brings the round back to awaiting-you and the answer back as the draft", async () => {
    const backend = await openRound(LOOSE);
    expect(within(form()).getByTestId("grill-status")).toHaveTextContent("Answered");
    await userEvent.click(within(question("Q1")).getByRole("button", { name: /Only\?/ }));

    await userEvent.click(within(question("Q1")).getByRole("button", { name: "Reopen" }));

    await waitFor(() => expect(screen.getByRole("textbox", { name: "Answer Q1" })).toHaveValue("no"));
    expect(screen.getByRole("textbox", { name: "Answer Q1" })).toHaveFocus();
    expect(backend.of("reopen_grill").map((c) => [c.args.path, c.args.question])).toEqual([[LOOSE, "Q1"]]);
    await waitFor(() => expect(within(form()).getByTestId("grill-status")).toHaveTextContent("Awaiting you"));
    expect(editorText()).toContain("* [ ] **Q1 — Only?**\n  * suggestion: yes\n  * answer:\n");
    expect(editorText()).not.toContain("done:");
  });

  it("Accept after Reopen records the suggestion, not the old answer", async () => {
    const backend = await openRound(LOOSE);
    await userEvent.click(within(question("Q1")).getByRole("button", { name: /Only\?/ }));
    await userEvent.click(within(question("Q1")).getByRole("button", { name: "Reopen" }));
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Answer Q1" })).toHaveValue("no"));

    await userEvent.click(within(question("Q1")).getByRole("button", { name: "Accept suggestion" }));

    await waitFor(() => expect(backend.pages[LOOSE]).toContain("* [x] **Q1 — Only?**\n  * suggestion: yes\n  * answer:\n"));
    expect(backend.of("answer_grill").map((c) => c.args.answer)).toEqual([null]);
  });

  it("<c-c> asks Claude to rephrase: a rephrase line through the core, never a tick; 'rephrase requested' until Claude removes it", async () => {
    const backend = await openRound();
    const box = within(question("Q2")).getByRole("textbox", { name: "Answer Q2" });
    await userEvent.click(box);

    await userEvent.keyboard("{Control>}c{/Control}");

    await waitFor(() => expect(within(question("Q2")).getByTestId("rephrase-requested")).toBeInTheDocument());
    expect(backend.of("rephrase_grill").map((c) => [c.args.path, c.args.question])).toEqual([[ROUND, "Q2"]]);
    expect(backend.pages[ROUND]).toContain("* [ ] **Q2 — Done dates?**");
    expect(backend.pages[ROUND]).toContain("  * rephrase: please");
    expect(backend.of("answer_grill")).toEqual([]);
    expect(within(question("Q2")).getByRole("button", { name: "Ask Claude to rephrase" })).toBeDisabled();

    // Claude rewords it and drops the line.
    await backend.outside({
      [ROUND]: backend.pages[ROUND].replace("Done dates?", "Which date format for Done?").replace("  * rephrase: please\n", ""),
    });

    await waitFor(() => expect(question("Q2")).toHaveTextContent("Which date format for Done?"));
    expect(within(question("Q2")).queryByTestId("rephrase-requested")).toBeNull();
  });

  it("Copy next copies /sw:grill with the plan's slate:// link when the round's plan is known (button or gn)", async () => {
    const backend = await openRound();

    await userEvent.click(within(form()).getByRole("button", { name: /Copy next/ }));

    await waitFor(() =>
      expect(backend.system.clipboard).toMatch(/^\/sw:grill "slate:\/\/notes\/page\/[0-9a-z]{8}"$/),
    );
    expect(within(form()).getByTestId("grill-notice")).toHaveTextContent("Copied: /sw:grill");

    backend.system.clipboard = "";
    form().focus();
    await userEvent.keyboard("gn");
    await waitFor(() =>
      expect(backend.system.clipboard).toMatch(/^\/sw:grill "slate:\/\/notes\/page\/[0-9a-z]{8}"$/),
    );
  });

  it("Copy next copies `next` when the round has no plan beside it", async () => {
    const backend = await openRound(LOOSE);

    await userEvent.click(within(form()).getByRole("button", { name: /Copy next/ }));

    await waitFor(() => expect(backend.system.clipboard).toBe("next"));
  });

  it("the keys: ]q [q move the question in hand, i goes to its answer box, <esc> leaves it, <c-y> accepts, <c-s> saves, o reopens", async () => {
    const backend = await openRound();
    form().focus();

    await userEvent.keyboard("]q");
    expect(active()).toBe("Q3");
    await userEvent.keyboard("]q");
    expect(active()).toBe("Q1");
    await userEvent.keyboard("[[q");
    expect(active()).toBe("Q3");

    await userEvent.keyboard("i");
    expect(screen.getByRole("textbox", { name: "Answer Q3" })).toHaveFocus();
    await userEvent.keyboard("four, fixed{Escape}");
    expect(form()).toHaveFocus();
    await userEvent.keyboard("{Control>}s{/Control}");
    await waitFor(() => expect(backend.pages[ROUND]).toContain("  * answer: four, fixed"));

    // On to Q2, the one still open.
    await waitFor(() => expect(active()).toBe("Q2"));
    form().focus();
    await userEvent.keyboard("{Control>}y{/Control}");
    await waitFor(() => expect(backend.pages[ROUND]).toContain("status: answered"));

    await userEvent.keyboard("[[q");
    expect(active()).toBe("Q1");
    await userEvent.keyboard("o");
    await waitFor(() => expect(backend.of("reopen_grill").map((c) => c.args.question)).toEqual(["Q1"]));
    await waitFor(() => expect(within(form()).getByTestId("grill-status")).toHaveTextContent("Awaiting you"));
  });

  it("fills WRITE full width with the form, the editor hidden until the Raw toggle; the form has the focus", async () => {
    await openRound();
    const raw = screen.getByRole("button", { name: "Raw markdown" });

    expect(screen.getByTestId("editor-pane")).not.toBeVisible();
    expect(form().closest("[data-pane=preview]")).toHaveAttribute("data-full", "true");
    expect(raw).toHaveAttribute("aria-pressed", "false");
    await waitFor(() => expect(form().contains(document.activeElement)).toBe(true));

    await userEvent.click(raw);

    expect(screen.getByTestId("editor-pane")).toBeVisible();
    expect(form()).toBeInTheDocument();
    expect(form().closest("[data-pane=preview]")).not.toHaveAttribute("data-full");
    expect(raw).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(raw);
    expect(screen.getByTestId("editor-pane")).not.toBeVisible();
    // Other Pages keep the editor.
    await userEvent.click(screen.getByRole("button", { name: "a" }));
    await waitFor(() => expect(screen.getByTestId("editor-pane")).toBeVisible());
    expect(screen.queryByRole("button", { name: "Raw markdown" })).toBeNull();
  });

  it("the editor toggle gives the raw markdown, editable with Vim; Preview shows the form again", async () => {
    await openRound();
    const layout = screen.getByRole("group", { name: "Layout" });

    await userEvent.click(within(layout).getByRole("button", { name: "Editor" }));

    await waitFor(() => expect(screen.queryByRole("region", { name: "Grill round" })).toBeNull());
    expect(screen.getByTestId("editor-pane")).toBeVisible();
    expect(editorText()).toContain("* [ ] **Q2 — Done dates?**\n  * suggestion: ISO dates");
    (document.querySelector(".cm-content") as HTMLElement).focus();
    // Vim normal mode: gg (the first body line: the frontmatter is hidden) then x deletes its first character.
    await userEvent.keyboard("ggx");
    expect(editorText()).toContain("---\n Grill — round 2\n");
    await userEvent.keyboard("u");
    expect(editorText()).toBe(roundText());

    await userEvent.click(within(layout).getByRole("button", { name: "Preview" }));
    expect(await screen.findByRole("region", { name: "Grill round" })).toBeInTheDocument();
    expect(screen.getByTestId("editor-pane")).not.toBeVisible();
  });

  it("follows the raw text: a question typed in the editor shows in the form; other Pages keep the plain preview", async () => {
    await openRound();

    const view = EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
    view.dispatch({
      changes: { from: view.state.doc.length, insert: "* [ ] **Q4 — Colours?**\n  * suggestion: theme tokens\n" },
      userEvent: "input.type",
    });

    await waitFor(() => expect(question("Q4")).toHaveTextContent("theme tokens"));

    await userEvent.click(screen.getByRole("button", { name: "a" }));
    expect(await screen.findByRole("article", { name: "Preview" })).toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Grill round" })).toBeNull();
  });
});

describe("a grill question's right-click menu", () => {
  it("takes the question in hand; Accept does what <c-y> does and Rephrase what <c-c> does", async () => {
    const backend = await openRound();

    fireEvent.contextMenu(question("Q3"), { clientX: 100, clientY: 100 });
    expect(active()).toBe("Q3");
    const menu = screen.getByRole("menu", { name: "Question menu: Q3" });
    expect(within(menu).getAllByRole("menuitem").map((i) => i.textContent?.replace(/\s+/g, " ").trim())).toEqual([
      "Accept suggestion <c-y>",
      "Skip ]q",
      "Ask Claude to rephrase <c-c>",
      "Reopen o",
      "Save answer <c-s>",
    ]);
    expect(within(menu).getByRole("menuitem", { name: /Reopen/ })).toHaveAttribute("aria-disabled", "true");
    await userEvent.click(within(menu).getByRole("menuitem", { name: /Accept suggestion/ }));
    await waitFor(() => expect(backend.of("answer_grill").map((c) => [c.args.question, c.args.answer])).toEqual([["Q3", null]]));

    fireEvent.contextMenu(question("Q2"), { clientX: 100, clientY: 100 });
    await userEvent.click(screen.getByRole("menuitem", { name: /rephrase/ }));
    await waitFor(() => expect(backend.of("rephrase_grill").map((c) => c.args.question)).toEqual(["Q2"]));
  });

  it("on a ticked question offers Reopen, as o does", async () => {
    const backend = await openRound();

    fireEvent.contextMenu(question("Q1"));
    await userEvent.click(screen.getByRole("menuitem", { name: /Reopen/ }));

    await waitFor(() => expect(backend.of("reopen_grill").map((c) => c.args.question)).toEqual(["Q1"]));
  });
});

// WRITE's frontmatter pills (TICK-034): the YAML hidden by default, the
// header showing type, status, stage, project and priority as pills; a
// pill's menu changes it (status and priority through the core's
// set_page); the Frontmatter pill, `zf` or the `editor.show_frontmatter`
// setting shows the YAML; TICK-009: the stage and type pills pick from
// their lists, the project pill moves the Page, no in-editor marker, and a
// deep breadcrumb collapses its middle. `invoke` is faked; set_page,
// set_type and set_stage are tested in Rust.
import { EditorView } from "@codemirror/view";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { defaultSettings, fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const TICKET = "plans/v1/tickets/TICK-007.md";
const PLAN = "plans/v1/plan.md";
const SPEC = "projects/slate/plans/v1/spec/SPEC-001.md";
const MOVABLE = "projects/slate/plans/2026-12-24-csv/plan.md";
const pages = (): Record<string, string> => ({
  [TICKET]: "---\ntype: ticket\nid: TICK-007\nstatus: doing\npriority: 2\nproject: slate\nuid: k3f9x2qa\n---\n# Pills\n\nBody\n",
  [PLAN]: "---\ntype: plan\nstage: grilled\n---\n# Plan v1\n",
  [SPEC]: "---\ntype: spec\nstatus: awaiting-you\nstage: draft\n---\n# Spec\n",
  [MOVABLE]: "---\ntype: plan\nstatus: todo\nstage: grilled\nproject: slate\n---\n# CSV\n",
  "projects/budget-app/plans/2026-12-01-x/plan.md": "---\ntype: plan\nproject: budget-app\n---\n# X\n",
});

const view = () => EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
const content = () => document.querySelector(".cm-content") as HTMLElement;
const pills = () => within(screen.getByTestId("frontmatter-pills"));
const labels = () =>
  [...screen.getByTestId("frontmatter-pills").querySelectorAll("[data-pill]")].map((b) => `${b.getAttribute("data-pill")}=${b.textContent?.trim()}`);

async function open(page = TICKET, settings = defaultSettings()) {
  const backend = fakeBackend(pages(), { page, settings });
  render(App);
  await waitFor(() => expect(content()).toHaveTextContent(/# /));
  return backend;
}

describe("frontmatter pills", () => {
  it("hide the YAML and show type, status, project and priority (not uid) in the header", async () => {
    await open();

    expect(content()).not.toHaveTextContent("status: doing");
    expect(labels()).toEqual(["type=ticket", "status=Doing", "project=slate", "priority=P2"]);
    expect(pills().getByRole("button", { name: "Frontmatter" })).toHaveAttribute("aria-pressed", "false");
    expect(view().state.doc.toString()).toBe(pages()[TICKET]);
  });

  it("a ticket's header shows its wave (read only); a plan's shows none", async () => {
    await open();
    const wave = await screen.findByTestId("wave-pill");
    expect(wave).toHaveTextContent("W1");
    expect(wave).toHaveAttribute("title", "Wave 1: can be built side by side with the plan's other wave 1 tickets");
    expect(wave.tagName).toBe("SPAN");
  });

  it("a plan's header shows no wave", async () => {
    await open(PLAN);
    await waitFor(() => expect(labels()).toContain("type=plan"));
    expect(screen.queryByTestId("wave-pill")).toBeNull();
  });

  it("a plan without status or priority shows its stage, To do and No priority", async () => {
    await open(PLAN);
    expect(labels()).toEqual(["type=plan", "status=To do", "stage=grilled", "priority=No priority"]);
  });

  it("the status pill's menu moves the Page through set_page, and the pill follows", async () => {
    const backend = await open();

    await userEvent.click(pills().getByRole("button", { name: "status: Doing" }));
    await userEvent.click(within(await screen.findByRole("menu")).getByRole("menuitem", { name: /Blocked/ }));

    await waitFor(() => expect(labels()).toContain("status=Blocked"));
    expect(backend.of("set_page").map((c) => c.args)).toEqual([{ space: "notes", path: TICKET, edit: { column: "blocked" } }]);
    expect(view().state.doc.toString()).toContain("status: blocked\n");
  });

  it("the priority pill's menu sets the priority through set_page", async () => {
    const backend = await open();

    await userEvent.click(pills().getByRole("button", { name: "priority: P2" }));
    await userEvent.click(within(await screen.findByRole("menu")).getByRole("menuitem", { name: /Priority 1/ }));

    await waitFor(() => expect(labels()).toContain("priority=P1"));
    expect(backend.of("set_page").map((c) => c.args.edit)).toEqual([{ priority: 1 }]);
  });

  it("Edit in frontmatter shows the YAML with the cursor on that key's line", async () => {
    await open();

    await userEvent.click(pills().getByRole("button", { name: "project: slate" }));
    await userEvent.click(within(await screen.findByRole("menu")).getByRole("menuitem", { name: "Edit in frontmatter" }));

    await waitFor(() => expect(content()).toHaveTextContent("project: slate"));
    await waitFor(() => expect(view().state.doc.lineAt(view().state.selection.main.head).number).toBe(6));
    expect(screen.getByRole("button", { name: "Frontmatter" })).toHaveAttribute("aria-pressed", "true");
  });

  it("the Frontmatter pill and zf show and hide the YAML", async () => {
    await open();

    await userEvent.click(screen.getByRole("button", { name: "Frontmatter" }));
    await waitFor(() => expect(content()).toHaveTextContent("status: doing"));
    expect(screen.getByTestId("frontmatter-pills").querySelectorAll("[data-pill]")).toHaveLength(0);

    content().focus();
    await userEvent.keyboard("zf");
    await waitFor(() => expect(content()).not.toHaveTextContent("status: doing"));
    expect(labels()).toHaveLength(4);
  });

  it("editor.show_frontmatter on shows the YAML from the start", async () => {
    const settings = defaultSettings();
    settings.editor.show_frontmatter = true;
    await open(TICKET, settings);

    expect(content()).toHaveTextContent("status: doing");
    expect(screen.getByRole("button", { name: "Frontmatter" })).toHaveAttribute("aria-pressed", "true");
  });

  it("the stage pill picks from the type's lifecycle and writes only stage:", async () => {
    const backend = await open(PLAN);

    await userEvent.click(pills().getByRole("button", { name: "stage: grilled" }));
    const menu = await screen.findByRole("menu");
    expect(within(menu).getAllByRole("menuitem").map((i) => i.textContent?.trim())).toEqual([
      "draft",
      "grilling",
      "grilled",
      "specced",
      "Edit in frontmatter",
    ]);
    expect(within(menu).getByRole("menuitem", { name: "grilled" })).toHaveAttribute("aria-disabled", "true");
    await userEvent.click(within(menu).getByRole("menuitem", { name: "specced" }));

    await waitFor(() => expect(labels()).toContain("stage=specced"));
    expect(backend.of("set_page_stage").map((c) => c.args)).toEqual([{ space: "notes", path: PLAN, stage: "specced" }]);
    expect(view().state.doc.toString()).toBe("---\ntype: plan\nstage: specced\n---\n# Plan v1\n");
  });

  it("hides the stage pill while the stage is the default, draft", async () => {
    await open(SPEC);
    expect(labels()).toEqual(["type=spec", "status=Awaiting you", "priority=No priority"]);
  });

  it("the type pill picks plan, spec, ticket or note and writes only type:", async () => {
    const backend = await open(PLAN);

    await userEvent.click(pills().getByRole("button", { name: "type: plan" }));
    const menu = await screen.findByRole("menu");
    expect(within(menu).getAllByRole("menuitem").map((i) => i.textContent?.trim())).toEqual(["plan", "spec", "ticket", "note", "Edit in frontmatter"]);
    await userEvent.click(within(menu).getByRole("menuitem", { name: "note" }));

    await waitFor(() => expect(labels()[0]).toBe("type=note"));
    expect(backend.of("set_page_type").map((c) => c.args)).toEqual([{ space: "notes", path: PLAN, kind: "note" }]);
    expect(view().state.doc.toString()).toBe("---\ntype: note\nstage: grilled\n---\n# Plan v1\n");
  });

  it("a ticket's project pill can't move it: it offers only Edit in frontmatter", async () => {
    await open();

    await userEvent.click(pills().getByRole("button", { name: "project: slate" }));
    expect(within(await screen.findByRole("menu")).getAllByRole("menuitem").map((i) => i.textContent?.trim())).toEqual(["Edit in frontmatter"]);
  });

  it("the project pill runs Move to project: a plan moves with its folder", async () => {
    const backend = await open(MOVABLE);

    await userEvent.click(pills().getByRole("button", { name: "project: slate" }));
    await userEvent.click(within(await screen.findByRole("menu")).getByRole("menuitem", { name: "Move to project…" }));
    const dialog = await screen.findByRole("dialog", { name: "Move to project" });
    await waitFor(() => expect(within(dialog).getAllByRole("option").length).toBeGreaterThan(1));
    await userEvent.keyboard("budget{Enter}");

    await waitFor(() => expect(backend.of("file_plan").map((c) => c.args)).toEqual([{ space: "notes", plan: MOVABLE, project: "budget-app" }]));
  });
});

describe("WRITE's header", () => {
  it("shows no marker where the hidden frontmatter is", async () => {
    await open();
    expect(content()).not.toHaveTextContent("frontmatter · zf");
    expect(document.querySelector(".cm-frontmatter-hidden")).toBeNull();
  });

  it("a breadcrumb of more than three segments shows the first and the last two, with … revealing the rest", async () => {
    await open(SPEC);
    const crumb = screen.getByTestId("breadcrumb");
    const parts = () => [...crumb.querySelectorAll("[data-part]")].map((p) => p.textContent?.trim());

    expect(parts()).toEqual(["projects", "…", "spec", "SPEC-001.md"]);
    await userEvent.click(within(crumb).getByRole("button", { name: "Show the whole path" }));

    expect(parts()).toEqual(["projects", "slate", "plans", "v1", "spec", "SPEC-001.md"]);
  });

  it("a breadcrumb of three segments or fewer shows them all", async () => {
    await open(PLAN);
    expect([...screen.getByTestId("breadcrumb").querySelectorAll("[data-part]")].map((p) => p.textContent?.trim())).toEqual(["plans", "v1", "plan.md"]);
  });
});

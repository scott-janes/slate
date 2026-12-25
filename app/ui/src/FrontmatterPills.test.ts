// WRITE's frontmatter pills (TICK-034): the YAML hidden by default, the
// header showing type, status, stage, project and priority as pills; a
// pill's menu changes it (status and priority through the core's
// set_page); the Frontmatter pill, `zf` or the `editor.show_frontmatter`
// setting shows the YAML. `invoke` is faked; set_page itself is tested in Rust.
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
const pages = (): Record<string, string> => ({
  [TICKET]: "---\ntype: ticket\nid: TICK-007\nstatus: doing\npriority: 2\nproject: slate\nuid: k3f9x2qa\n---\n# Pills\n\nBody\n",
  [PLAN]: "---\ntype: plan\nstage: grilled\n---\n# Plan v1\n",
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
});

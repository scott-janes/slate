// Typing on while a Build is being started from the open ticket: the core
// claims the ticket on the Git server first, which may take seconds, so the
// Page is saved meanwhile and then changed by the claim.
import { EditorView } from "@codemirror/view";
import { render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";
import App from "./App.svelte";
import { SAVE_DELAY_MS } from "./lib/autosave";
import { fakeBackend } from "./test-fakes";

const T = "TICK-001-t.md";
const BEFORE = "---\ntype: ticket\nid: TICK-001\nuid: t1\nstatus: todo\n---\n# T\n\nWhat to do.\n";
const claimed = (text: string) => text.replace("status: todo\n", "status: doing\nbuilding: Laptop k3f9\n");

const view = () => EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
const text = () => view().state.doc.toString();
const settle = (ms = SAVE_DELAY_MS * 2) => new Promise((r) => setTimeout(r, ms));

function typeAtEnd(insert: string) {
  view().dispatch({ changes: { from: view().state.doc.length, insert }, userEvent: "input.type" });
}

/** The ticket open, its Build asked for and not answered yet. */
async function building() {
  const backend = fakeBackend({ [T]: BEFORE, "b.md": "B\n" });
  render(App);
  await userEvent.click(await screen.findByRole("button", { name: "TICK-001-t" }));
  await waitFor(() => expect(document.querySelector(".cm-content")).not.toBeNull());
  (document.querySelector(".cm-content") as HTMLElement).focus();
  const release = backend.hold("agent_run");
  await userEvent.keyboard(" aa");
  await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
  return { backend, release };
}

const noConflict = () => expect(screen.queryByRole("region", { name: "Changed outside slate" })).toBeNull();

it("what was saved before the claim is there once", async () => {
  const { backend, release } = await building();
  typeAtEnd("One.\n");
  await waitFor(() => expect(backend.pages[T]).toBe(`${BEFORE}One.\n`), { timeout: SAVE_DELAY_MS * 3 });
  typeAtEnd("Two.\n");
  backend.pages[T] = claimed(backend.pages[T]);
  release();

  await waitFor(() => expect(backend.pages[T]).toBe(`${claimed(BEFORE)}One.\nTwo.\n`), { timeout: SAVE_DELAY_MS * 4 });
  await settle();
  expect(text()).toBe(`${claimed(BEFORE)}One.\nTwo.\n`);
  noConflict();
});

it("a save after the claim keeps both and is no conflict", async () => {
  const { backend, release } = await building();
  backend.pages[T] = claimed(BEFORE);
  typeAtEnd("One.\n");

  await waitFor(() => expect(backend.pages[T]).toBe(`${claimed(BEFORE)}One.\n`), { timeout: SAVE_DELAY_MS * 3 });
  noConflict();
  typeAtEnd("Two.\n");
  release();

  await waitFor(() => expect(backend.pages[T]).toBe(`${claimed(BEFORE)}One.\nTwo.\n`), { timeout: SAVE_DELAY_MS * 4 });
  await settle();
  expect(text()).toBe(`${claimed(BEFORE)}One.\nTwo.\n`);
  noConflict();
});

it("the claim's own event while typing is no conflict", async () => {
  const { backend, release } = await building();
  typeAtEnd("One.\n");
  await backend.outside({ [T]: claimed(BEFORE) });
  await waitFor(() => expect(text()).toBe(`${claimed(BEFORE)}One.\n`));
  noConflict();
  release();

  await waitFor(() => expect(backend.pages[T]).toBe(`${claimed(BEFORE)}One.\n`), { timeout: SAVE_DELAY_MS * 4 });
  await settle();
  expect(text()).toBe(`${claimed(BEFORE)}One.\n`);
});

it("another Page opened meanwhile keeps what was typed", async () => {
  const { backend, release } = await building();
  backend.pages[T] = claimed(BEFORE);
  typeAtEnd("One.\n");
  await userEvent.click(screen.getByRole("button", { name: "b" }));
  await waitFor(() => expect(text()).toBe("B\n"));
  release();
  await settle();

  expect(backend.pages[T]).toBe(`${claimed(BEFORE)}One.\n`);
  expect(backend.pages["b.md"]).toBe("B\n");
  expect(text()).toBe("B\n");
});

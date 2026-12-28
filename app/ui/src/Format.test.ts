// Format (TICK-005): `SPC =` and the WRITE header's Format button tidy the
// open Page with prettier (the real one; `lib/format.test.ts` has its rules)
// as one edit, saved like typing and undone with `u`. `invoke` is faked.
import { EditorView } from "@codemirror/view";
import { render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { SAVE_DELAY_MS } from "./lib/autosave";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const MESSY = "---\ntype: note\n---\n#  Notes\n* one\n+ two\n";
const TIDY = "---\ntype: note\n---\n\n# Notes\n\n- one\n\n* two\n";

async function openNotes() {
  const backend = fakeBackend({ "notes.md": MESSY });
  render(App);
  await userEvent.click(await screen.findByRole("button", { name: "notes" }));
  const content = await waitFor(() => {
    const c = document.querySelector<HTMLElement>(".cm-content");
    if (!c) throw new Error("no editor yet");
    return c;
  });
  content.focus();
  return backend;
}

const doc = () => EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!.state.doc.toString();

describe("Format", () => {
  it("SPC = formats the open Page, saves it like an edit, and u undoes it", async () => {
    const backend = await openNotes();

    await userEvent.keyboard(" =");

    await waitFor(() => expect(doc()).toBe(TIDY));
    await waitFor(() => expect(backend.pages["notes.md"]).toBe(TIDY), { timeout: SAVE_DELAY_MS * 4 });
    await userEvent.keyboard("u");
    await waitFor(() => expect(doc()).toBe(MESSY));
  });

  it("the WRITE header's Format button runs the same, named with its keys", async () => {
    await openNotes();
    const button = screen.getByRole("button", { name: "Format Page" });
    expect(button).toHaveAttribute("data-action", "format");
    expect(button).toHaveAttribute("title", expect.stringContaining("SPC ="));

    await userEvent.click(button);

    await waitFor(() => expect(doc()).toBe(TIDY));
  });

  it("says so in a toast when the Page is already formatted, and changes nothing", async () => {
    const backend = fakeBackend({ "notes.md": TIDY });
    render(App);
    await userEvent.click(await screen.findByRole("button", { name: "notes" }));
    await waitFor(() => expect(document.querySelector(".cm-content")).toBeTruthy());
    document.querySelector<HTMLElement>(".cm-content")!.focus();

    await userEvent.keyboard(" =");

    expect(await screen.findByText("Already formatted")).toBeInTheDocument();
    expect(doc()).toBe(TIDY);
    expect(backend.of("save_page")).toHaveLength(0);
  });
});

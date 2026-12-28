// The conflict banner (TICK-010): when the open Page changes on disk while
// you have unsaved edits, the banner offers Compare `gd`, Reload from disk
// `gR` and Keep my edits `gK`, each with its key. The keys act only while
// the banner shows. Compare opens REVIEW on the disk's text (old) against
// the editor's (new), through slate-core's line diff (`diff_texts`); its
// Reload and Keep run the same session functions as the banner and close
// the diff. `invoke` is faked; the diff itself is tested in Rust.
import { EditorView } from "@codemirror/view";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const view = () => EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
const content = () => document.querySelector(".cm-content") as HTMLElement;
const banner = () => screen.getByRole("region", { name: "Changed outside slate" });

async function conflicted() {
  const backend = fakeBackend({ "a.md": "one\ntwo\n", "b.md": "B\n" });
  render(App);
  await userEvent.click(await screen.findByRole("button", { name: "a" }));
  await waitFor(() => expect(content()).toHaveTextContent("one"));
  const v = view();
  v.dispatch({ changes: { from: v.state.doc.length, insert: "mine\n" }, userEvent: "input.type" });
  await backend.outside({ "a.md": "one\ntheirs\n" });
  await screen.findByRole("region", { name: "Changed outside slate" });
  return backend;
}

/** Presses `keys` in the editor, in Vim's normal mode. */
async function press(keys: string) {
  content().focus();
  await userEvent.keyboard(keys);
}

describe("the conflict banner", () => {
  it("offers Compare, Reload from disk and Keep my edits, each with its key", async () => {
    await conflicted();
    const buttons = within(banner())
      .getAllByRole("button")
      .map((b) => b.textContent?.replace(/\s+/g, " ").trim());
    expect(buttons).toEqual(["Compare gd", "Reload from disk gR", "Keep my edits gK"]);
  });

  it("gK keeps my edits, as the button does", async () => {
    const backend = await conflicted();
    await press("gK");
    await waitFor(() => expect(backend.pages["a.md"]).toBe("one\ntwo\nmine\n"));
    expect(screen.queryByRole("region", { name: "Changed outside slate" })).toBeNull();
  });

  it("gR reloads from disk, keeping my edits in the data folder", async () => {
    const backend = await conflicted();
    await press("gR");
    await waitFor(() => expect(view().state.doc.toString()).toBe("one\ntheirs\n"));
    expect(backend.kept.map((k) => k.text)).toEqual(["one\ntwo\nmine\n"]);
  });

  it("without the banner, gR and gK do nothing and gd still follows a link", async () => {
    const backend = fakeBackend({ "a.md": "see [[b]]\n", "b.md": "B\n" });
    render(App);
    await userEvent.click(await screen.findByRole("button", { name: "a" }));
    await waitFor(() => expect(content()).toHaveTextContent("see"));

    await press("gRgK");
    expect(view().state.doc.toString()).toBe("see [[b]]\n");
    expect(backend.of("keep_conflict")).toEqual([]);

    view().dispatch({ selection: { anchor: 6 } });
    await press("gd");
    await waitFor(() => expect(content()).toHaveTextContent(/^B$/));
  });
});

describe("Compare", () => {
  it("gd opens REVIEW on the disk's text against my edits, through the core's line diff (no git needed)", async () => {
    const backend = await conflicted();
    await press("gd");

    const review = await screen.findByRole("region", { name: "Review" });
    expect(backend.of("diff_texts").map((c) => c.args)).toEqual([{ old: "one\ntheirs\n", new: "one\ntwo\nmine\n" }]);
    await waitFor(() => expect(within(review).getByRole("group", { name: "Before" })).toHaveTextContent("theirs"));
    expect(within(review).getByRole("group", { name: "After" })).toHaveTextContent("mine");
    expect(within(review).getByTestId("review-byline")).toHaveTextContent("disk against your edits");
  });

  it("the diff's Keep my edits saves them and closes the diff, back in WRITE", async () => {
    const backend = await conflicted();
    await userEvent.click(within(banner()).getByRole("button", { name: /Compare/ }));
    const review = await screen.findByRole("region", { name: "Review" });

    await userEvent.click(within(review).getByRole("button", { name: /Keep my edits/ }));

    await waitFor(() => expect(backend.pages["a.md"]).toBe("one\ntwo\nmine\n"));
    await waitFor(() => expect(screen.queryByRole("region", { name: "Review" })).toBeNull());
    expect(screen.queryByRole("region", { name: "Changed outside slate" })).toBeNull();
  });

  it("the diff's Reload from disk (gR there too) reloads and closes the diff", async () => {
    await conflicted();
    await press("gd");
    const review = await screen.findByRole("region", { name: "Review" });
    expect(within(review).getByRole("button", { name: /Reload from disk/ })).toHaveAttribute("data-action", "review.conflict-reload");

    review.focus();
    await userEvent.keyboard("gR");

    await waitFor(() => expect(view().state.doc.toString()).toBe("one\ntheirs\n"));
    await waitFor(() => expect(screen.queryByRole("region", { name: "Review" })).toBeNull());
  });

  it("<esc> in the diff goes back to WRITE with the banner still there", async () => {
    await conflicted();
    await press("gd");
    await screen.findByRole("region", { name: "Review" });

    await userEvent.keyboard("{Escape}");

    await waitFor(() => expect(screen.queryByRole("region", { name: "Review" })).toBeNull());
    expect(banner()).toBeInTheDocument();
  });
});

describe("a comparison that no longer holds", () => {
  it("leaving REVIEW another way drops it: back in REVIEW, the review shows", async () => {
    await conflicted();
    await press("gd");
    await screen.findByRole("region", { name: "Review" });

    await userEvent.click(screen.getByRole("tab", { name: "4Today" }));
    await userEvent.click(screen.getByRole("tab", { name: /Review/ }));

    const review = await screen.findByRole("region", { name: "Review" });
    expect(within(review).queryByText(/the disk against your edits/)).toBeNull();
  });

  it("Keep after the disk changed again writes nothing: the diff shows the new text", async () => {
    const backend = await conflicted();
    await press("gd");
    const review = await screen.findByRole("region", { name: "Review" });
    await backend.outside({ "a.md": "one\nnewer\n" });

    await userEvent.click(within(review).getByRole("button", { name: /Keep my edits/ }));

    await waitFor(() => expect(within(review).getByRole("group", { name: "Before" })).toHaveTextContent("newer"));
    expect(backend.of("save_page")).toEqual([]);
    expect(backend.pages["a.md"]).toBe("one\nnewer\n");
    expect(await screen.findByText("a.md changed on disk again: the comparison shows it now")).toBeInTheDocument();
  });

  it("a conflict that went away closes the comparison when you choose", async () => {
    const backend = await conflicted();
    await press("gd");
    const review = await screen.findByRole("region", { name: "Review" });
    // The disk now holds what the editor does: nothing left to choose.
    await backend.outside({ "a.md": "one\ntwo\nmine\n" });

    await userEvent.click(within(review).getByRole("button", { name: /Reload from disk/ }));

    await waitFor(() => expect(screen.queryByRole("region", { name: "Review" })).toBeNull());
    expect(screen.queryByRole("region", { name: "Changed outside slate" })).toBeNull();
    expect(backend.kept).toEqual([]);
  });

  it("REVIEW's hunk keys don't act on a comparison", async () => {
    const backend = await conflicted();
    await press("gd");
    const review = await screen.findByRole("region", { name: "Review" });
    review.focus();

    await userEvent.keyboard("gagrgA");

    expect(backend.of("review_accept")).toEqual([]);
    expect(backend.of("review_revert")).toEqual([]);
    expect(within(review).getByTestId("review-byline")).toHaveTextContent("the disk against your edits");
  });
});

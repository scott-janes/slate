// Spaces in the app: the ⌘⇧O switcher, adding a folder as a Space, the
// offer to create a missing Space folder, and the session's open Page.
import { EditorView } from "@codemirror/view";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { SAVE_DELAY_MS } from "./lib/autosave";
import { fakeBackend, spaceInfo } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const SPACES = [spaceInfo("notes", { default: true }), spaceInfo("work"), spaceInfo("archive", { exists: false })];

async function openSwitcher() {
  await screen.findByRole("tree", { name: "Pages" });
  await userEvent.keyboard("{Meta>}{Shift>}o{/Shift}{/Meta}");
  return await screen.findByRole("dialog", { name: "Switch Space" });
}

const options = (dialog: HTMLElement) =>
  within(dialog)
    .getAllByRole("option")
    .map((o) => o.textContent?.replace(/\s+/g, " ").trim());

describe("the Space switcher", () => {
  it("⌘⇧O lists the configured Spaces, marking this window's", async () => {
    fakeBackend({ "a.md": "" }, { spaces: SPACES });
    render(App);

    const dialog = await openSwitcher();

    expect(options(dialog)).toEqual([
      "notes /Users/me/notes this window",
      "work /Users/me/work",
      "archive /Users/me/archive missing",
    ]);
    expect(within(dialog).getByRole("textbox", { name: "Filter Spaces" })).toHaveFocus();
  });

  it("choosing a Space opens it in its own window, this one staying on its Space", async () => {
    const backend = fakeBackend({ "a.md": "" }, { spaces: SPACES });
    render(App);
    const dialog = await openSwitcher();

    await userEvent.click(within(dialog).getByRole("option", { name: /work/ }));

    expect(backend.of("open_space")).toEqual([{ cmd: "open_space", args: { name: "work" } }]);
    expect(backend.of("switch_space")).toEqual([]);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Switch Space (⌘⇧O): notes" })).toBeInTheDocument();
  });

  it("typing filters the Spaces and Enter opens the first", async () => {
    const backend = fakeBackend({ "a.md": "" }, { spaces: SPACES });
    render(App);
    const dialog = await openSwitcher();

    await userEvent.keyboard("arc");
    expect(options(dialog)).toEqual(["archive /Users/me/archive missing"]);
    await userEvent.keyboard("{Enter}");

    expect(backend.of("open_space")).toEqual([{ cmd: "open_space", args: { name: "archive" } }]);
  });

  it("arrow keys pick a Space; ⌘Enter opens it in this window, whose tree and events follow", async () => {
    const backend = fakeBackend({ "a.md": "" }, { spaces: SPACES });
    render(App);
    await openSwitcher();

    await userEvent.keyboard("{ArrowDown}{Meta>}{Enter}{/Meta}");

    expect(backend.of("switch_space")).toEqual([{ cmd: "switch_space", args: { name: "work" } }]);
    expect(await screen.findByRole("button", { name: "Switch Space (⌘⇧O): work" })).toBeInTheDocument();
    await backend.outside({ "added.md": "" }, "notes");
    expect(backend.of("space")).toHaveLength(1);
    await backend.outside({ "added.md": "" }, "work");
    await waitFor(() => expect(backend.of("space")).toHaveLength(2));
  });

  it("choosing this window's Space just closes the switcher", async () => {
    const backend = fakeBackend({ "a.md": "" }, { spaces: SPACES });
    render(App);
    const dialog = await openSwitcher();

    await userEvent.click(within(dialog).getByRole("option", { name: /notes/ }));

    expect(backend.of("open_space")).toEqual([]);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("Escape closes it", async () => {
    fakeBackend({ "a.md": "" }, { spaces: SPACES });
    render(App);
    await openSwitcher();

    await userEvent.keyboard("{Escape}");

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("the Space name in the sidebar opens it too", async () => {
    fakeBackend({ "a.md": "" }, { spaces: SPACES });
    render(App);

    await userEvent.click(await screen.findByRole("button", { name: "Switch Space (⌘⇧O): notes" }));

    expect(await screen.findByRole("dialog", { name: "Switch Space" })).toBeInTheDocument();
  });
});

describe("switching Spaces while the Page is busy", () => {
  async function openPage(name: string) {
    await userEvent.click(await screen.findByRole("button", { name }));
    await waitFor(() => {
      if (!document.querySelector(".cm-content")) throw new Error("no editor yet");
    });
  }
  const view = () => EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!;
  const typeAtEnd = (text: string) =>
    view().dispatch({ changes: { from: view().state.doc.length, insert: text }, userEvent: "input.type" });

  it("a save still in flight lands in the Space it was typed in before the window switches", async () => {
    const backend = fakeBackend(
      { "a.md": "notes A\n" },
      { spaces: SPACES, spacePages: { work: { "a.md": "work A\n" } } },
    );
    render(App);
    await openPage("a");
    const release = backend.hold("save_page");
    typeAtEnd("typed");
    await waitFor(() => expect(backend.of("save_page")).toHaveLength(1), { timeout: SAVE_DELAY_MS * 3 });

    await openSwitcher();
    await userEvent.keyboard("{ArrowDown}{Meta>}{Enter}{/Meta}");
    await new Promise((r) => setTimeout(r, 50));
    expect(backend.of("switch_space")).toEqual([]);
    release();

    expect(await screen.findByRole("button", { name: "Switch Space (⌘⇧O): work" })).toBeInTheDocument();
    expect(backend.pagesOf("notes")["a.md"]).toBe("notes A\ntyped");
    expect(backend.pagesOf("work")["a.md"]).toBe("work A\n");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("a pending save is made in the old Space before switching", async () => {
    const backend = fakeBackend(
      { "a.md": "notes A\n" },
      { spaces: SPACES, spacePages: { work: { "a.md": "work A\n" } } },
    );
    render(App);
    await openPage("a");
    typeAtEnd("typed");

    await openSwitcher();
    await userEvent.keyboard("{ArrowDown}{Meta>}{Enter}{/Meta}");

    expect(await screen.findByRole("button", { name: "Switch Space (⌘⇧O): work" })).toBeInTheDocument();
    expect(backend.of("save_page").map((c) => c.args.space)).toEqual(["notes"]);
    expect(backend.pagesOf("notes")["a.md"]).toBe("notes A\ntyped");
    expect(backend.pagesOf("work")["a.md"]).toBe("work A\n");
  });

  it("an outside change read back after a switch isn't shown in the new Space's Page", async () => {
    const backend = fakeBackend(
      { "a.md": "notes A\n" },
      { spaces: SPACES, spacePages: { work: { "a.md": "work A\n" } } },
    );
    render(App);
    await openPage("a");
    const release = backend.hold("read_page");
    await backend.outside({ "a.md": "notes A, by Claude\n" });
    await waitFor(() => expect(backend.of("read_page")).toHaveLength(2));

    await openSwitcher();
    await userEvent.keyboard("{ArrowDown}{Meta>}{Enter}{/Meta}");
    await screen.findByRole("button", { name: "Switch Space (⌘⇧O): work" });
    release();
    await openPage("a");
    await waitFor(() => expect(view().state.doc.toString()).toBe("work A\n"));
    await new Promise((r) => setTimeout(r, 50));

    expect(view().state.doc.toString()).toBe("work A\n");
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.queryByRole("region", { name: "Changed outside slate" })).toBeNull();
  });
});

describe("adding a Space", () => {
  it("picks a folder, suggests a name from it, saves both and opens the new Space", async () => {
    const backend = fakeBackend({ "a.md": "" }, { spaces: SPACES, picked: "/Users/me/git/Work Notes" });
    render(App);
    const dialog = await openSwitcher();

    await userEvent.click(within(dialog).getByRole("button", { name: "Add space…" }));
    const name = await within(dialog).findByRole("textbox", { name: "Name" });
    expect(name).toHaveValue("work-notes");
    expect(within(dialog).getByText("/Users/me/git/Work Notes")).toBeInTheDocument();
    await userEvent.clear(name);
    await userEvent.type(name, "team");
    await userEvent.click(within(dialog).getByRole("button", { name: "Add" }));

    expect(backend.of("add_space")).toEqual([
      { cmd: "add_space", args: { name: "team", path: "/Users/me/git/Work Notes" } },
    ]);
    await waitFor(() => expect(backend.of("open_space")).toEqual([{ cmd: "open_space", args: { name: "team" } }]));
  });

  it("a name the core refuses is shown and nothing opens", async () => {
    const backend = fakeBackend({ "a.md": "" }, { spaces: SPACES, picked: "/Users/me/work2" });
    render(App);
    const dialog = await openSwitcher();
    await userEvent.click(within(dialog).getByRole("button", { name: "Add space…" }));
    const name = await within(dialog).findByRole("textbox", { name: "Name" });

    await userEvent.clear(name);
    await userEvent.type(name, "work{Enter}");

    expect(await within(dialog).findByRole("alert")).toHaveTextContent("`work` is listed twice");
    expect(backend.of("open_space")).toEqual([]);
  });

  it("cancelling the folder picker adds nothing", async () => {
    const backend = fakeBackend({ "a.md": "" }, { spaces: SPACES, picked: null });
    render(App);
    const dialog = await openSwitcher();

    await userEvent.click(within(dialog).getByRole("button", { name: "Add space…" }));

    await waitFor(() => expect(backend.of("pick_folder")).toHaveLength(1));
    expect(backend.of("pick_folder")[0].args).toEqual({ title: "Add a folder as a Space" });
    expect(within(dialog).queryByRole("textbox", { name: "Name" })).not.toBeInTheDocument();
    expect(backend.of("add_space")).toEqual([]);
  });
});

describe("a Space whose folder is missing (first run: ~/chalk)", () => {
  const CHALK = [spaceInfo("chalk", { default: true, path: "/Users/me/chalk", exists: false }), spaceInfo("work")];

  it("offers to create it as a git repo; creating shows the new Space", async () => {
    const backend = fakeBackend({}, { spaces: CHALK });
    render(App);

    const offer = await screen.findByRole("region", { name: "Create Space" });
    expect(offer).toHaveTextContent("The Space chalk lives at /Users/me/chalk, which doesn't exist yet");
    await userEvent.click(within(offer).getByRole("button", { name: "Create it (git init)" }));

    expect(backend.of("create_space")).toHaveLength(1);
    expect(await screen.findByText("Open a Page from the tree.")).toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Create Space" })).not.toBeInTheDocument();
  });

  it("offers to get it from a remote; cloning shows the Space", async () => {
    const backend = fakeBackend({ "plan.md": "# Plan\n" }, { spaces: CHALK });
    render(App);
    const offer = await screen.findByRole("region", { name: "Create Space" });

    await userEvent.click(within(offer).getByRole("button", { name: "Get it from a remote…" }));
    expect(within(offer).getByRole("button", { name: "Clone" })).toBeDisabled();
    const url = within(offer).getByRole("textbox", { name: "Remote URL" });
    expect(url).toHaveFocus();
    await userEvent.type(url, " ssh://box/chalk.git {Enter}");

    expect(await screen.findByRole("button", { name: "plan" })).toBeInTheDocument();
    expect(backend.of("clone_missing_space")).toEqual([
      { cmd: "clone_missing_space", args: { url: "ssh://box/chalk.git" } },
    ]);
    expect(backend.of("create_space")).toEqual([]);
    expect(screen.queryByRole("region", { name: "Create Space" })).not.toBeInTheDocument();
  });

  it("a clone that fails says why and keeps the URL to mend; Back offers to create again", async () => {
    fakeBackend({}, { spaces: CHALK });
    render(App);
    const offer = await screen.findByRole("region", { name: "Create Space" });

    await userEvent.click(within(offer).getByRole("button", { name: "Get it from a remote…" }));
    await userEvent.type(within(offer).getByRole("textbox", { name: "Remote URL" }), "ssh://bad/chalk.git{Enter}");

    expect(await screen.findByText("Couldn't get the Space: remote unreachable")).toBeInTheDocument();
    expect(within(offer).getByRole("textbox", { name: "Remote URL" })).toHaveValue("ssh://bad/chalk.git");
    await userEvent.click(within(offer).getByRole("button", { name: "Back" }));
    expect(within(offer).getByRole("button", { name: "Create it (git init)" })).toBeInTheDocument();
  });

  it("a clone refused by a server slate set up asks for the server's login instead", async () => {
    const backend = fakeBackend({ "plan.md": "# Plan\n" }, { spaces: CHALK });
    backend.fail("clone_missing_space", "git clone failed: Host key verification failed.");
    render(App);
    const offer = await screen.findByRole("region", { name: "Create Space" });

    await userEvent.click(within(offer).getByRole("button", { name: "Get it from a remote…" }));
    await userEvent.type(within(offer).getByRole("textbox", { name: "Remote URL" }), "ssh://git@box:2222/slate/notes.git{Enter}");

    expect(await within(offer).findByText(/box looks like a server slate set up/)).toBeInTheDocument();
    expect(within(offer).getByRole("textbox", { name: "Server address" })).toHaveValue("box");
    expect(within(offer).getByRole("textbox", { name: "Space on the server" })).toHaveValue("notes");
    expect(screen.queryByText(/Host key verification/)).not.toBeInTheDocument();
    await userEvent.type(within(offer).getByRole("textbox", { name: "Server username" }), "me{Enter}");
    await userEvent.click(await within(offer).findByRole("button", { name: "It's my server, continue" }));

    expect(await screen.findByRole("button", { name: "plan" })).toBeInTheDocument();
    expect(backend.of("get_from_server").map((c) => c.args)).toEqual([
      { from: "notes", login: { address: "box", user: "me", password: "", fingerprint: "SHA256:box" } },
    ]);
  });

  it("offers to get it from my server: its fingerprint first, then the Space, synced from then on", async () => {
    const backend = fakeBackend({ "plan.md": "# Plan\n" }, { spaces: CHALK });
    render(App);
    const offer = await screen.findByRole("region", { name: "Create Space" });

    await userEvent.click(within(offer).getByRole("button", { name: "Get it from my server…" }));
    expect(within(offer).getByRole("button", { name: "Get it" })).toBeDisabled();
    await userEvent.type(within(offer).getByRole("textbox", { name: "Server address" }), " box ");
    await userEvent.type(within(offer).getByRole("textbox", { name: "Server username" }), "me");
    await userEvent.type(within(offer).getByLabelText("Server password"), "pw");
    const from = within(offer).getByRole("textbox", { name: "Space on the server" });
    expect(from).toHaveValue("chalk");
    await userEvent.clear(from);
    await userEvent.type(from, "notes{Enter}");

    expect(await within(offer).findByLabelText("Fingerprint")).toHaveTextContent("SHA256:box");
    expect(backend.of("get_from_server")).toEqual([]);
    await userEvent.click(within(offer).getByRole("button", { name: "It's my server, continue" }));

    expect(await screen.findByRole("button", { name: "plan" })).toBeInTheDocument();
    expect(backend.of("get_from_server").map((c) => c.args)).toEqual([
      { from: "notes", login: { address: "box", user: "me", password: "pw", fingerprint: "SHA256:box" } },
    ]);
    await waitFor(() => expect(backend.of("save_settings")).toHaveLength(1));
    const saved = backend.of("save_settings")[0]!.args.settings as { history: { auto_sync_spaces: string[] } };
    expect(saved.history.auto_sync_spaces).toEqual(["chalk"]);
  });

  it("skipping creates nothing; another Space then opens in this window", async () => {
    const backend = fakeBackend({}, { spaces: CHALK, spacePages: { work: { "w.md": "" } } });
    render(App);
    const offer = await screen.findByRole("region", { name: "Create Space" });

    await userEvent.click(within(offer).getByRole("button", { name: "Skip" }));
    expect(screen.queryByRole("region", { name: "Create Space" })).not.toBeInTheDocument();
    expect(screen.getByText(/⌘⇧O/)).toBeInTheDocument();
    await userEvent.keyboard("{Meta>}{Shift>}o{/Shift}{/Meta}");
    const dialog = await screen.findByRole("dialog", { name: "Switch Space" });
    await userEvent.click(within(dialog).getByRole("option", { name: /work/ }));

    expect(backend.of("create_space")).toEqual([]);
    expect(backend.of("open_space")).toEqual([]);
    expect(backend.of("switch_space")).toEqual([{ cmd: "switch_space", args: { name: "work" } }]);
    expect(await screen.findByRole("button", { name: "w" })).toBeInTheDocument();
  });
});

describe("a private project", () => {
  it("has a lock on its folder in the sidebar", async () => {
    fakeBackend(
      { "projects/diary/a.md": "", "projects/work/b.md": "" },
      { projectPrivacy: [{ name: "diary", private: true, synced: false }, { name: "work", private: false, synced: true }] },
    );
    render(App);
    await userEvent.click(await screen.findByRole("button", { name: "projects" }));

    expect(within(screen.getByRole("button", { name: /^diary/ })).getByRole("img", { name: "private" })).toBeInTheDocument();
    expect(within(screen.getByRole("button", { name: "work" })).queryByRole("img", { name: "private" })).not.toBeInTheDocument();
  });
});

describe("the session", () => {
  it("opening a Page records it for the next session", async () => {
    const backend = fakeBackend({ "a.md": "A\n", "b.md": "B\n" });
    render(App);

    await userEvent.click(await screen.findByRole("button", { name: "b" }));

    await waitFor(() =>
      expect(backend.of("set_open_page")).toEqual([{ cmd: "set_open_page", args: { path: "b.md" } }]),
    );
  });

  it("the Page this window had open last session opens again", async () => {
    fakeBackend({ "a.md": "A\n", "b.md": "B, again\n" }, { page: "b.md" });
    render(App);

    await waitFor(() => expect(document.querySelector(".cm-content")).toHaveTextContent("B, again"));
  });

  it("a Page from last session that is gone leaves the window empty", async () => {
    fakeBackend({ "a.md": "A\n" }, { page: "gone.md" });
    render(App);

    await screen.findByRole("tree", { name: "Pages" });
    expect(screen.getByText("Open a Page from the tree.")).toBeInTheDocument();
  });
});

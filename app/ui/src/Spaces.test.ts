// Spaces in the app: the ⌘⇧O switcher, adding a folder as a Space, the
// offer to create a missing Space folder, and the session's open Page.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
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

  it("skipping creates nothing; another Space then opens in this window", async () => {
    const backend = fakeBackend({ "w.md": "" }, { spaces: CHALK });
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

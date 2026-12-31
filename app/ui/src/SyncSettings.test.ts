// Settings → Spaces → Sync: each Space's remote URL with Test, Set and
// Sync now, and Clone a Space from a remote. The commands are the fake
// backend's; the git behind them is slate-core's, tested in Rust against
// real git in temp repositories.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { defaultSettings, fakeBackend, fakeCatalog, spaceInfo, type FakeOptions } from "./test-fakes";
import type { SettingsView } from "./lib/api";
import Settings from "./lib/Settings.svelte";

/** Opens a section of Settings from its list. */
const openSection = (name: string) =>
  userEvent.click(within(screen.getByRole("navigation", { name: "Settings sections" })).getByRole("button", { name }));

const SPACES = [spaceInfo("notes"), spaceInfo("work")];

function setup(options: Partial<FakeOptions> = {}) {
  const report = vi.fn();
  const notice = vi.fn();
  const onspaces = vi.fn();
  const onsave = vi.fn();
  const view: SettingsView = {
    settings: defaultSettings(),
    fonts: ["Menlo"],
    font: "Menlo",
    default_font: "Menlo",
    default_keys: defaultSettings().keys,
    ...fakeCatalog(),
  };
  const backend = fakeBackend({ "a.md": "# A\n" }, { spaces: SPACES, ...options });
  render(Settings, {
    view,
    spaces: SPACES,
    space: "notes",
    onsave,
    onmcp: vi.fn(),
    report,
    notice,
    onspaces,
    onclose: vi.fn(),
  });
  return { backend, report, notice, onspaces, onsave };
}

/** The row Settings' Sync group gives `name` (`data-setting` is its label). */
function row(label: string): HTMLElement {
  const el = document.querySelector(`[data-setting="${label}"]`);
  if (!el) throw `no Sync row ${label}`;
  return el as HTMLElement;
}

describe("Settings → Spaces → Sync", () => {
  it("lists each Space's remote URL with Test, Set and Sync now", async () => {
    const { backend } = setup({ history: { remoteUrl: "ssh://box/chalk.git" } });

    await openSection("Spaces");

    const field = (await screen.findByLabelText("Remote URL for notes")) as HTMLInputElement;
    expect(field.value).toBe("ssh://box/chalk.git");
    expect(backend.of("space_remote").map((c) => c.args.space)).toEqual(["notes", "work"]);
    expect(within(row("Sync notes")).getByRole("button", { name: "Sync now" })).toBeEnabled();
    for (const name of ["Test", "Set", "Sync now"]) {
      expect(within(row("Sync work")).getByRole("button", { name })).toBeInTheDocument();
    }
  });

  it("a Space with no remote has an empty field and Sync now disabled", async () => {
    setup();

    await openSection("Spaces");

    const field = (await screen.findByLabelText("Remote URL for notes")) as HTMLInputElement;
    expect(field.value).toBe("");
    expect(within(row("Sync notes")).getByRole("button", { name: "Sync now" })).toBeDisabled();
  });

  it("typing a remote URL and clicking Set saves it, and says so", async () => {
    const { backend, notice } = setup();

    await openSection("Spaces");
    const field = await screen.findByLabelText("Remote URL for work");
    await userEvent.type(field, "ssh://box/work.git");
    await userEvent.click(within(row("Sync work")).getByRole("button", { name: "Set" }));

    await waitFor(() => expect(backend.of("set_space_remote")).toHaveLength(1));
    expect(backend.of("set_space_remote")[0].args).toEqual({ space: "work", url: "ssh://box/work.git" });
    expect(notice).toHaveBeenCalledWith("Remote set for work");
  });

  it("Test toasts when the remote answers, and reports when it doesn't", async () => {
    const { backend, report, notice } = setup({ history: { remoteUrl: "ssh://box/chalk.git" } });

    await openSection("Spaces");
    await userEvent.click(within(row("Sync notes")).getByRole("button", { name: "Test" }));
    await waitFor(() => expect(notice).toHaveBeenCalledWith("Remote reachable"));
    expect(backend.of("test_space_remote")[0].args).toEqual({ space: "notes", url: "ssh://box/chalk.git" });

    const field = await screen.findByLabelText("Remote URL for notes");
    await userEvent.clear(field);
    await userEvent.type(field, "ssh://bad/box.git");
    await userEvent.click(within(row("Sync notes")).getByRole("button", { name: "Test" }));
    await waitFor(() => expect(report).toHaveBeenCalledWith("remote unreachable"));
  });

  it("Sync now pulls then pushes and says what moved", async () => {
    const { backend, notice, report } = setup({ history: { remote: true, remoteUrl: "ssh://box/chalk.git", upstream: true, behind: 2 } });

    await openSection("Spaces");
    await userEvent.click(within(row("Sync notes")).getByRole("button", { name: "Sync now" }));

    await waitFor(() => expect(backend.of("sync")).toHaveLength(1));
    expect(backend.of("sync")[0].args).toEqual({ space: "notes" });
    expect(notice).toHaveBeenCalledWith("Pulled 2");
    expect(report).not.toHaveBeenCalled();
  });

  it("Sync now works for a Space the window isn't showing", async () => {
    const { backend, notice, report } = setup({ history: { remote: true, remoteUrl: "ssh://box/work.git", upstream: true, ahead: 1 } });

    await openSection("Spaces");
    const button = within(row("Sync work")).getByRole("button", { name: "Sync now" });
    await waitFor(() => expect(button).toBeEnabled());
    await userEvent.click(button);

    await waitFor(() => expect(notice).toHaveBeenCalledWith("Pushed"));
    expect(backend.of("sync")[0].args).toEqual({ space: "work" });
    expect(report).not.toHaveBeenCalled();
  });

  it("Clone picks a folder, clones into it and adds the Space", async () => {
    const { backend, notice, onspaces } = setup({ picked: "/Users/me/chalk2" });

    await openSection("Spaces");
    await userEvent.type(screen.getByLabelText("New Space name"), "chalk2");
    await userEvent.type(screen.getByLabelText("Remote URL to clone"), "ssh://box/chalk.git");
    await userEvent.click(screen.getByRole("button", { name: "Choose folder…" }));

    expect(backend.of("pick_folder")[0].args).toEqual({ title: "Choose the folder to clone into" });

    await userEvent.click(screen.getByRole("button", { name: "Clone" }));
    await waitFor(() => expect(backend.of("clone_space")).toHaveLength(1));
    expect(backend.of("clone_space")[0].args).toEqual({
      name: "chalk2",
      folder: "/Users/me/chalk2",
      url: "ssh://box/chalk.git",
    });
    expect(notice).toHaveBeenCalledWith("Cloned chalk2 from the remote");
    expect(onspaces.mock.calls[0][0].map((sp: { name: string }) => sp.name)).toEqual(["notes", "work", "chalk2"]);
    // The fields clear themselves for the next clone.
    expect((screen.getByLabelText("New Space name") as HTMLInputElement).value).toBe("");
  });

  it("Clone with nothing filled in is refused, not run", async () => {
    const { backend, report } = setup();

    await openSection("Spaces");
    await userEvent.click(screen.getByRole("button", { name: "Clone" }));

    expect(report).toHaveBeenCalledWith("A Space name, a remote URL and a folder are all needed");
    expect(backend.of("clone_space")).toHaveLength(0);
  });

  const fillServer = async (password: string, address = "box") => {
    await userEvent.click(within(row("Sync notes")).getByRole("button", { name: "My server…" }));
    const form = within(screen.getByRole("group", { name: "Set up my server for notes" }));
    await userEvent.type(form.getByRole("textbox", { name: "Server address" }), address);
    await userEvent.type(form.getByRole("textbox", { name: "Server username" }), "me");
    await userEvent.type(form.getByLabelText("Server password"), password);
    await userEvent.click(form.getByRole("button", { name: "Set up" }));
    return form;
  };

  it("My server… confirms the fingerprint, sets the server up, and turns auto-sync on", async () => {
    const { backend, notice, onsave } = setup();
    await openSection("Spaces");

    const form = await fillServer("pw");
    await form.findByLabelText("Fingerprint");
    await userEvent.click(form.getByRole("button", { name: "It's my server, continue" }));

    await waitFor(() => expect(notice).toHaveBeenCalledWith("notes is on your server, and syncs by itself from now on"));
    expect(backend.of("upload_to_server").map((c) => c.args)).toEqual([
      { space: "notes", login: { address: "box", user: "me", password: "pw", fingerprint: "SHA256:box" }, openWeb: false },
    ]);
    expect(onsave.mock.lastCall![0].history.auto_sync_spaces).toEqual(["notes"]);
    await waitFor(() => expect(screen.getByLabelText("Remote URL for notes")).toHaveValue("ssh://git@box:2222/slate/notes.git"));
    expect(screen.queryByRole("group", { name: "Set up my server for notes" })).not.toBeInTheDocument();
  });

  it("a server trusted before isn't asked about; a failure keeps the form to mend", async () => {
    const { backend, report } = setup({ history: { serverTrusted: "SHA256:box" } });
    await openSection("Spaces");

    const form = await fillServer("wrong");

    await waitFor(() => expect(report).toHaveBeenCalledWith("box:22 didn't accept that username and password"));
    expect(backend.of("upload_to_server")).toHaveLength(1);
    expect(form.getByRole("textbox", { name: "Server address" })).toHaveValue("box");
    expect(form.getByRole("button", { name: "Set up" })).toBeEnabled();
  });

  it("a changed fingerprint is a warning, and Back sends nothing", async () => {
    const { backend } = setup({ history: { serverTrusted: "SHA256:before" } });
    await openSection("Spaces");

    const form = await fillServer("pw");

    expect(await form.findByText("This server's fingerprint has changed.")).toBeInTheDocument();
    await userEvent.click(form.getByRole("button", { name: "Back" }));
    expect(form.getByRole("textbox", { name: "Server address" })).toHaveValue("box");
    expect(backend.of("upload_to_server")).toEqual([]);
  });
});

describe("Settings → Spaces → Private projects", () => {
  const PROJECTS = () => [
    { name: "diary", private: false, synced: true },
    { name: "new", private: false, synced: false },
    { name: "old", private: true, synced: false },
  ];
  const confirm = (name: string) => within(screen.getByRole("group", { name: `Confirm ${name}` }));

  it("says what making a synced project private does elsewhere, then does it", async () => {
    const { backend, notice } = setup({ projectPrivacy: PROJECTS() });
    await openSection("Spaces");
    const diary = await screen.findByRole("checkbox", { name: "diary" });

    await userEvent.click(diary);

    expect(diary).not.toBeChecked();
    expect(confirm("diary").getByText("your other computers' copies are removed")).toBeInTheDocument();
    expect(backend.of("set_project_private")).toEqual([]);
    await userEvent.click(confirm("diary").getByRole("button", { name: "Make it private" }));

    await waitFor(() => expect(screen.getByRole("checkbox", { name: "diary" })).toBeChecked());
    expect(backend.of("set_project_private").map((c) => c.args)).toEqual([{ space: "notes", project: "diary", on: true }]);
    expect(notice).toHaveBeenCalledWith("diary stays on this computer");
    expect(screen.queryByRole("group", { name: "Confirm diary" })).not.toBeInTheDocument();
  });

  it("shares one again after asking; Cancel changes nothing", async () => {
    const { backend } = setup({ projectPrivacy: PROJECTS() });
    await openSection("Spaces");

    await userEvent.click(await screen.findByRole("checkbox", { name: "new" }));
    await userEvent.click(confirm("new").getByRole("button", { name: "Cancel" }));
    expect(backend.of("set_project_private")).toEqual([]);

    await userEvent.click(screen.getByRole("checkbox", { name: "old" }));
    await userEvent.click(confirm("old").getByRole("button", { name: "Share it" }));
    await waitFor(() => expect(screen.getByRole("checkbox", { name: "old" })).not.toBeChecked());
    expect(backend.of("set_project_private").map((c) => c.args)).toEqual([{ space: "notes", project: "old", on: false }]);
  });

  const NO_KEY = "git ls-remote failed: Host key verification failed.";

  it("a server slate set up that doesn't know this computer asks for its login, from Test, Sync now and Clone", async () => {
    const { backend, notice, report, onspaces, onsave } = setup({ picked: "/Users/me/more", history: { remote: true, remoteUrl: "ssh://git@box:2222/slate/notes.git" } });
    await openSection("Spaces");
    await screen.findByDisplayValue("ssh://git@box:2222/slate/notes.git").catch(() => null);
    for (const [name, cmd] of [["Test", "test_space_remote"], ["Sync now", "sync"]] as const) {
      backend.fail(cmd, NO_KEY);
      await waitFor(() => expect(within(row("Sync notes")).getByRole("button", { name })).toBeEnabled());
      await userEvent.click(within(row("Sync notes")).getByRole("button", { name }));
      const form = within(await screen.findByRole("group", { name: "Set up my server for notes" }));
      expect(form.getByText(/box looks like a server slate set up/)).toBeInTheDocument();
      expect(form.getByRole("textbox", { name: "Server address" })).toHaveValue("box");
      await userEvent.click(form.getByRole("button", { name: "Cancel" }));
    }

    backend.fail("clone_space", NO_KEY);
    await userEvent.type(screen.getByLabelText("New Space name"), "more");
    await userEvent.type(screen.getByLabelText("Remote URL to clone"), "ssh://git@box:2222/slate/chalk.git");
    await userEvent.click(screen.getByRole("button", { name: "Choose folder…" }));
    await userEvent.click(screen.getByRole("button", { name: "Clone" }));
    const form = within(await screen.findByRole("group", { name: "Get it from my server" }));
    expect(form.getByRole("textbox", { name: "Space on the server" })).toHaveValue("chalk");
    await userEvent.type(form.getByRole("textbox", { name: "Server username" }), "me{Enter}");
    await userEvent.click(await form.findByRole("button", { name: "It's my server, continue" }));

    await waitFor(() => expect(notice).toHaveBeenCalledWith("Got more from your server; it syncs by itself from now on"));
    expect(backend.of("get_new_from_server").map((c) => c.args)).toEqual([
      { name: "more", folder: "/Users/me/more", from: "chalk", login: { address: "box", user: "me", password: "", fingerprint: "SHA256:box" } },
    ]);
    expect(onspaces.mock.lastCall![0].map((s: { name: string }) => s.name)).toEqual(["notes", "work", "more"]);
    expect(onsave.mock.lastCall![0].history.auto_sync_spaces).toEqual(["more"]);
    expect(report).not.toHaveBeenCalled();
  });

  it("one that is only away says so", async () => {
    const { backend, report } = setup({ history: { remote: true, remoteUrl: "ssh://git@box:2222/slate/notes.git" } });
    await openSection("Spaces");
    backend.fail("test_space_remote", "ssh: connect to host box port 2222: Connection refused");
    await screen.findByLabelText("Remote URL for notes");
    await waitFor(() => expect(screen.getByLabelText("Remote URL for notes")).not.toHaveValue(""));
    await userEvent.click(within(row("Sync notes")).getByRole("button", { name: "Test" }));

    await waitFor(() => expect(report).toHaveBeenCalledWith("ssh: connect to host box port 2222: Connection refused"));
    expect(screen.queryByRole("group", { name: "Set up my server for notes" })).not.toBeInTheDocument();
  });
});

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
    onsave: vi.fn(),
    onmcp: vi.fn(),
    report,
    notice,
    onspaces,
    onclose: vi.fn(),
  });
  return { backend, report, notice, onspaces };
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
});

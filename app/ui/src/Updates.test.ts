// Updating slate: the notice of a newer one and its button, what a restart
// closes said first, the open Page saved when the app asks, and Settings →
// Updates. Looking, downloading and installing are the app's
// (`app/src/app/updates.rs`); `invoke` is faked.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { emit } from "@tauri-apps/api/event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { SAVE_PAGES_EVENT, UPDATE_EVENT } from "./lib/api";
import { defaultSettings, fakeBackend, type FakeOptions } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const READY = { newer: "0.4.1", installs: true, page: "https://github.com/scott-janes/slate/releases/tag/v0.4.1" };

async function open(options: FakeOptions = {}) {
  const backend = fakeBackend({ "a.md": "# A\n" }, options);
  render(App);
  await screen.findByRole("main");
  await waitFor(() => expect(backend.of("update_view")).toHaveLength(1));
  return backend;
}

const notice = async (text: string) => (await screen.findByText(text)).closest<HTMLElement>("[data-toast]")!;
const press = (within_: HTMLElement, name: string) => userEvent.click(within(within_).getByRole("button", { name }));

async function openUpdates() {
  await userEvent.click(screen.getByRole("button", { name: /^Settings/ }));
  const nav = await screen.findByRole("navigation", { name: "Settings sections" });
  await userEvent.click(within(nav).getByRole("button", { name: "Updates" }));
}

describe("a newer slate", () => {
  it("is said with Restart to update, which installs it, and what's new", async () => {
    const backend = await open();
    expect(screen.queryByText(/is ready/)).toBeNull();

    await emit(UPDATE_EVENT, { current: "0.4.0", how: "", ...READY });
    const toast = await notice("slate 0.4.1 is ready");
    expect(backend.of("install_update")).toHaveLength(0);

    await press(toast, "What's new");
    expect(backend.of("open_external")[0].args).toEqual({ url: READY.page });
    // Reading that isn't an answer: the notice stays.
    await press(await notice("slate 0.4.1 is ready"), "Restart to update");
    await waitFor(() => expect(backend.of("install_update").map((c) => c.args)).toEqual([{ anyway: false }]));
    expect(screen.queryByText("slate 0.4.1 is ready")).toBeNull();
  });

  it("found before the window opened is said too", async () => {
    await open({ update: READY });
    expect(await notice("slate 0.4.1 is ready")).toBeInTheDocument();
  });

  it("that slate can't install is a link to its download", async () => {
    const backend = await open({ update: { ...READY, installs: false } });

    await press(await notice("slate 0.4.1 is out"), "Download");

    expect(backend.of("open_external")[0].args).toEqual({ url: READY.page });
    expect(backend.of("install_update")).toHaveLength(0);
  });

  it("waits for a yes when the restart would stop a run", async () => {
    const closes = "An agent run is under way. Restarting stops it; Run goes on in the same session.";
    const backend = await open({ update: { ...READY, closes } });

    await press(await notice("slate 0.4.1 is ready"), "Restart to update");
    await press(await notice(closes), "Restart anyway");

    await waitFor(() => expect(backend.of("install_update").map((c) => c.args)).toEqual([{ anyway: false }, { anyway: true }]));
  });

  it("that couldn't be installed says why", async () => {
    const backend = await open({ update: READY });
    backend.fail("install_update", "couldn't download slate 0.4.1: no route to host");

    await press(await notice("slate 0.4.1 is ready"), "Restart to update");

    expect(await screen.findByRole("alert")).toHaveTextContent("couldn't download slate 0.4.1: no route to host");
    expect(screen.queryByText(/^Getting slate/)).toBeNull();
  });
});

describe("before slate restarts", () => {
  it("the open Page is saved, and the app told so", async () => {
    const backend = await open({ page: "a.md" });
    await waitFor(() => expect(document.querySelector(".cm-content")).toHaveTextContent("# A"));

    document.querySelector<HTMLElement>(".cm-content")!.focus();
    await userEvent.keyboard("ihello ");
    await emit(SAVE_PAGES_EVENT, 7);

    await waitFor(() => expect(backend.of("pages_saved").map((c) => c.args)).toEqual([{ asking: 7, unsaved: null }]));
    expect(backend.pages["a.md"]).toContain("hello");
  });

  it("a Page that can't be saved is named", async () => {
    const backend = await open({ page: "a.md" });
    await waitFor(() => expect(document.querySelector(".cm-content")).toHaveTextContent("# A"));
    backend.fail("save_page", "the disk is full");

    document.querySelector<HTMLElement>(".cm-content")!.focus();
    await userEvent.keyboard("ihello ");
    await emit(SAVE_PAGES_EVENT, 1);

    await waitFor(() => expect(backend.of("pages_saved").map((c) => c.args)).toEqual([{ asking: 1, unsaved: "a.md" }]));
  });
});

describe("Settings → Updates", () => {
  it("shows the version, and Check for updates says there is nothing newer, or why it can't tell", async () => {
    const backend = await open();
    await openUpdates();
    expect(await screen.findByText("slate 0.4.0")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    expect(await notice("slate 0.4.0 is the newest")).toBeInTheDocument();

    backend.fail("check_for_updates", "couldn't look for an update: no network");
    await userEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("couldn't look for an update: no network");
  });

  it("offers a newer one it finds", async () => {
    const backend = await open({ update: { ...READY, onCheck: true } });
    await openUpdates();
    await userEvent.click(await screen.findByRole("button", { name: "Check for updates" }));

    const row = await waitFor(() => {
      const el = document.querySelector<HTMLElement>('[data-setting="slate 0.4.1 is ready"]');
      expect(el).not.toBeNull();
      return el!;
    });
    await press(row, "Restart to update");

    await waitFor(() => expect(backend.of("install_update")).toHaveLength(1));
  });

  it("turns looking off, keeping what a server does", async () => {
    const settings = defaultSettings();
    settings.updates = { check: true, install_without_app: false };
    const backend = await open({ settings });
    await openUpdates();

    await userEvent.click(await screen.findByRole("checkbox", { name: "Look for a newer slate" }));

    const saved = backend.of("save_settings").at(-1)!.args.settings as typeof settings;
    expect(saved.updates).toEqual({ check: false, install_without_app: false });
  });
});

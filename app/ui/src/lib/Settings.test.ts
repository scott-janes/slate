import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { emit } from "@tauri-apps/api/event";
import { defaultSettings, fakeBackend, fakeCatalog, spaceInfo } from "../test-fakes";
import { SEMANTIC_PROGRESS_EVENT } from "./api";
import type { Settings as SettingsData, SettingsView } from "./api";
import Settings from "./Settings.svelte";

/** Opens a section of Settings from its list. */
const openSection = (name: string) =>
  userEvent.click(within(screen.getByRole("navigation", { name: "Settings sections" })).getByRole("button", { name }));

function setup(overrides: Partial<SettingsView> = {}) {
  const onsave = vi.fn();
  const view: SettingsView = {
    settings: defaultSettings(),
    fonts: ["Menlo", "Monaspace Neon NF", "SF Pro"],
    font: "Monaspace Neon NF",
    default_font: "Monaspace Neon NF",
    default_keys: defaultSettings().keys,
    ...fakeCatalog(),
    ...overrides,
  };
  const onclose = vi.fn();
  render(Settings, { view, spaces: [], onsave, onmcp: vi.fn(), report: vi.fn(), onclose });
  return Object.assign(onsave, { onclose });
}

const optionTexts = (name: string) =>
  Array.from((screen.getByRole("combobox", { name }) as HTMLSelectElement).options).map((o) => o.text);

describe("Settings", () => {
  it("shows the current settings, a section at a time", async () => {
    setup();

    expect(screen.getByRole("combobox", { name: "Theme" })).toHaveDisplayValue("Tokyo Night Moon");
    expect(screen.getByRole("combobox", { name: "Font" })).toHaveDisplayValue("Default (Monaspace Neon NF)");
    expect(screen.getByRole("spinbutton", { name: "Font size" })).toHaveValue(14);
    await openSection("Editor");
    expect(screen.getByRole("checkbox", { name: "Vim keybindings" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: /Wrap at a column/ })).not.toBeChecked();
    expect(screen.getByRole("spinbutton", { name: "Wrap column" })).toBeDisabled();
    expect(screen.getByRole("combobox", { name: "Line numbers" })).toHaveDisplayValue("Relative");
    await openSection("Preview");
    expect(screen.getByRole("combobox", { name: "Layout" })).toHaveDisplayValue("Side by side");
    expect(screen.getByRole("checkbox", { name: "Scroll sync with the editor" })).toBeChecked();
  });

  it("offers every built-in theme", () => {
    setup();

    expect(optionTexts("Theme")).toEqual([
      "Tokyo Night Moon",
      "Tokyo Night Storm",
      "Tokyo Night Night",
      "Tokyo Night Day",
      "Catppuccin Mocha",
      "Catppuccin Latte",
      "Slate Dark",
      "Slate Light",
    ]);
  });

  it("offers the default, the system monospace and every installed family as fonts", () => {
    setup({ default_font: "ui-monospace", font: "ui-monospace" });

    expect(optionTexts("Font")).toEqual([
      "Default (system monospace)",
      "System monospace",
      "Menlo",
      "Monaspace Neon NF",
      "SF Pro",
    ]);
  });

  it("choosing a font saves it; choosing Default saves none", async () => {
    const onsave = setup();

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Font" }), "Menlo");
    expect(onsave.mock.lastCall![0].appearance.font_family).toBe("Menlo");

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Font" }), "Default (Monaspace Neon NF)");
    expect(onsave.mock.lastCall![0].appearance.font_family).toBeNull();
  });

  it("font size saves as a whole number from 8 to 48", async () => {
    const onsave = setup();
    const size = screen.getByRole("spinbutton", { name: "Font size" });

    await userEvent.clear(size);
    await userEvent.type(size, "99");
    await userEvent.tab();

    expect(onsave.mock.lastCall![0].appearance.font_size).toBe(48);
  });

  it("font size is a stepper: - and + change it a pixel at a time, within 8 to 48", async () => {
    const onsave = setup();

    // The view stays at 14 here (the app passes the saved settings back in).
    await userEvent.click(screen.getByRole("button", { name: "Larger font" }));
    expect(onsave.mock.lastCall![0].appearance.font_size).toBe(15);
    await userEvent.click(screen.getByRole("button", { name: "Smaller font" }));
    expect(onsave.mock.lastCall![0].appearance.font_size).toBe(13);
    // No native number spinner: the stepper's buttons are the arrows.
    expect(screen.getByRole("spinbutton", { name: "Font size" })).toHaveClass("stepper-value");
  });

  it("font size stops at its ends", async () => {
    const view = defaultSettings();
    view.appearance.font_size = 48;
    const onsave = vi.fn();
    render(Settings, {
      view: { settings: view, fonts: [], font: "Menlo", default_font: "Menlo", default_keys: view.keys, ...fakeCatalog() },
      spaces: [],
      onsave,
      onmcp: vi.fn(),
      report: vi.fn(),
      onclose: vi.fn(),
    });

    expect(screen.getByRole("button", { name: "Larger font" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Smaller font" })).toBeEnabled();
  });

  it("the section list has one selection style: the current row filled, its icon unchanged, no ring", async () => {
    setup();
    const nav = screen.getByRole("navigation", { name: "Settings sections" });

    const current = within(nav).getByRole("button", { name: "Appearance" });
    const other = within(nav).getByRole("button", { name: "Editor" });
    expect(current).toHaveAttribute("aria-current", "page");
    expect(current).toHaveClass("settings-nav-row");
    const tile = (b: HTMLElement) => b.querySelector("span")!.className;
    expect(tile(current)).toBe(tile(other));
    expect(current.className.replace("bg-chrome-selected font-medium", "").trim()).toBe(other.className.trim());
  });

  it("wrapping at a column saves that column; unticking saves full width", async () => {
    const onsave = setup();
    await openSection("Editor");

    await userEvent.click(screen.getByRole("checkbox", { name: /Wrap at a column/ }));
    expect(onsave.mock.lastCall![0].editor.line_width).toBe(100);
  });

  it("line numbers save as absolute, relative or off", async () => {
    const onsave = setup();
    await openSection("Editor");

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Line numbers" }), "Off");
    expect(onsave.mock.lastCall![0].editor.line_numbers).toBe("off");
  });

  it("frontmatter is hidden behind pills by default; ticking Show frontmatter saves it shown", async () => {
    const onsave = setup();
    await openSection("Editor");

    const show = screen.getByRole("checkbox", { name: /Show frontmatter/ });
    expect(show).not.toBeChecked();
    await userEvent.click(show);
    expect(onsave.mock.lastCall![0].editor.show_frontmatter).toBe(true);
  });

  it("a wrap column saves when wrapping is on", async () => {
    const settings = defaultSettings();
    settings.editor.line_width = 80;
    const onsave = setup({ settings });
    await openSection("Editor");
    const column = screen.getByRole("spinbutton", { name: "Wrap column" });

    await userEvent.clear(column);
    await userEvent.type(column, "72");
    await userEvent.tab();
    expect(onsave.mock.lastCall![0].editor.line_width).toBe(72);

    await userEvent.click(screen.getByRole("checkbox", { name: /Wrap at a column/ }));
    expect(onsave.mock.lastCall![0].editor.line_width).toBe("full");
  });

  it("the preview layout saves as side-by-side, hidden or preview-only", async () => {
    const onsave = setup();
    await openSection("Preview");

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Layout" }), "Preview only");
    expect(onsave.mock.lastCall![0].preview).toEqual({ layout: "preview-only", scroll_sync: true });

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Layout" }), "Hidden");
    expect(onsave.mock.lastCall![0].preview.layout).toBe("hidden");
  });

  it("scroll sync saves on and off", async () => {
    const onsave = setup();
    await openSection("Preview");

    await userEvent.click(screen.getByRole("checkbox", { name: "Scroll sync with the editor" }));

    expect(onsave.mock.lastCall![0].preview).toEqual({ layout: "side-by-side", scroll_sync: false });
  });
});

describe("Settings: Spaces and startup", () => {
  const spaces = [
    spaceInfo("notes", { default: true }),
    spaceInfo("work", { mcp: "read-only", path: "/Users/me/git/work" }),
  ];

  function setupSpaces(startup: SettingsData["startup"] = { restore_session: true }) {
    const onsave = vi.fn();
    const onmcp = vi.fn();
    const settings = { ...defaultSettings(), startup };
    render(Settings, {
      view: { settings, fonts: [], font: "ui-monospace", default_font: "ui-monospace", default_keys: defaultSettings().keys, ...fakeCatalog() },
      spaces,
      onsave,
      onmcp,
      report: vi.fn(),
      onclose: vi.fn(),
    });
    return { onsave, onmcp };
  }

  it("shows each Space's MCP access", async () => {
    setupSpaces();
    await openSection("Spaces");

    expect(screen.getByRole("combobox", { name: "MCP access for notes" })).toHaveDisplayValue("Read-write");
    expect(screen.getByRole("combobox", { name: "MCP access for work" })).toHaveDisplayValue("Read-only");
    expect(screen.getByText("/Users/me/git/work")).toBeInTheDocument();
  });

  it("changing a Space's MCP access saves it for that Space", async () => {
    const { onmcp } = setupSpaces();
    await openSection("Spaces");

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "MCP access for notes" }), "Read-only");

    expect(onmcp).toHaveBeenCalledWith("notes", "read-only");
  });

  it("the startup Space is the default Space unless one is chosen", async () => {
    const { onsave } = setupSpaces();
    await openSection("Startup");
    const first = screen.getByRole("combobox", { name: "Open first" });

    expect(first).toHaveDisplayValue("The default Space (notes)");
    expect(optionTexts("Open first")).toEqual(["The default Space (notes)", "notes", "work"]);
    await userEvent.selectOptions(first, "work");
    expect(onsave.mock.lastCall![0].startup).toEqual({ space: "work", restore_session: true });
  });

  it("choosing the default Space again saves none", async () => {
    const { onsave } = setupSpaces({ space: "work", restore_session: true });
    await openSection("Startup");

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Open first" }), "The default Space (notes)");

    expect(onsave.mock.lastCall![0].startup).toEqual({ space: null, restore_session: true });
  });

  it("a fresh window starts in TODAY unless another mode is chosen", async () => {
    const { onsave } = setupSpaces();
    await openSection("Startup");
    const start = screen.getByRole("combobox", { name: "Start in" });

    expect(start).toHaveDisplayValue("TODAY");
    expect(optionTexts("Start in")).toEqual(["WRITE", "BOARD", "REVIEW", "INSIGHTS", "TODAY"]);
    await userEvent.selectOptions(start, "BOARD");

    expect(onsave.mock.lastCall![0].startup).toEqual({ restore_session: true, mode: "plan" });
  });

  it("reopening the last session's windows and Pages saves on and off", async () => {
    const { onsave } = setupSpaces();
    await openSection("Startup");
    const restore = screen.getByRole("checkbox", { name: "Reopen last session's windows and Pages" });

    expect(restore).toBeChecked();
    await userEvent.click(restore);

    expect(onsave.mock.lastCall![0].startup).toEqual({ restore_session: false });
  });
});

describe("Settings: notifications", () => {
  const spaces = [spaceInfo("notes", { default: true }), spaceInfo("work")];

  function setupNotify(notifications: Partial<NonNullable<SettingsData["notifications"]>> = {}) {
    const onsave = vi.fn();
    const settings = { ...defaultSettings() };
    settings.notifications = { ...settings.notifications!, ...notifications };
    render(Settings, {
      view: { settings, fonts: [], font: "ui-monospace", default_font: "ui-monospace", default_keys: defaultSettings().keys, ...fakeCatalog() },
      spaces,
      onsave,
      onmcp: vi.fn(),
      report: vi.fn(),
      onclose: vi.fn(),
      section: "notifications",
    });
    /** The `[notifications]` saved last. */
    const saved = () => (onsave.mock.lastCall![0] as SettingsData).notifications;
    return { onsave, saved };
  }

  it("shows on/off, agent runs, priority 1 only, quiet hours and each Space, all on by default but quiet hours", () => {
    setupNotify();

    expect(screen.getByRole("checkbox", { name: "Notify me" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: "When an agent run finishes" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: "Priority 1 only" })).not.toBeChecked();
    expect(screen.getByRole("checkbox", { name: "Quiet hours" })).not.toBeChecked();
    expect(screen.getByLabelText("Quiet from")).toHaveValue("22:00");
    expect(screen.getByLabelText("Quiet to")).toBeDisabled();
    expect(screen.getByRole("checkbox", { name: "notes" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: "work" })).toBeChecked();
  });

  it("each saves into [notifications]", async () => {
    const { saved } = setupNotify();

    await userEvent.click(screen.getByRole("checkbox", { name: "Priority 1 only" }));
    expect(saved()?.priority_one_only).toBe(true);
    await userEvent.click(screen.getByRole("checkbox", { name: "When an agent run finishes" }));
    expect(saved()?.agent_runs).toBe(false);
    await userEvent.click(screen.getByRole("checkbox", { name: "work" }));
    expect(saved()?.muted_spaces).toEqual(["work"]);
    await userEvent.click(screen.getByRole("checkbox", { name: "Quiet hours" }));
    expect(saved()?.quiet_hours).toBe(true);
    await userEvent.click(screen.getByRole("checkbox", { name: "Notify me" }));
    expect(saved()?.enabled).toBe(false);
  });

  it("quiet hours save their times; a muted Space is unticked, and ticking it unmutes it", async () => {
    const { saved } = setupNotify({ quiet_hours: true, muted_spaces: ["work"] });

    const from = screen.getByLabelText("Quiet from");
    await userEvent.clear(from);
    await userEvent.type(from, "21:30");
    from.dispatchEvent(new Event("change", { bubbles: true }));
    expect(saved()?.quiet_from).toBe("21:30");
    expect(saved()?.quiet_to).toBe("08:00");

    expect(screen.getByRole("checkbox", { name: "work" })).not.toBeChecked();
    await userEvent.click(screen.getByRole("checkbox", { name: "work" }));
    expect(saved()?.muted_spaces).toEqual([]);
  });

  it("off greys out the rest", () => {
    setupNotify({ enabled: false });

    expect(screen.getByRole("checkbox", { name: "Notify me" })).not.toBeChecked();
    expect(screen.getByRole("checkbox", { name: "Priority 1 only" })).toBeDisabled();
    expect(screen.getByRole("checkbox", { name: "notes" })).toBeDisabled();
  });
});

describe("Settings: sections, search and reset", () => {
  it("lists the sections, Appearance open first; j/k in the list move between them", async () => {
    setup();
    const nav = screen.getByRole("navigation", { name: "Settings sections" });

    expect(within(nav).getAllByRole("button").map((b) => b.textContent?.trim())).toEqual([
      "Appearance",
      "Editor",
      "Preview",
      "Search",
      "Keybindings",
      "Spaces",
      "Agents",
      "Notifications",
      "Insights",
      "Startup",
      "Updates",
      "Help",
    ]);
    expect(within(nav).getByRole("button", { name: "Appearance" })).toHaveAttribute("aria-current", "page");
    expect(screen.queryByRole("checkbox", { name: "Vim keybindings" })).toBeNull();

    within(nav).getByRole("button", { name: "Appearance" }).focus();
    await userEvent.keyboard("j");
    expect(within(nav).getByRole("button", { name: "Editor" })).toHaveAttribute("aria-current", "page");
    expect(within(nav).getByRole("button", { name: "Editor" })).toHaveFocus();
    expect(screen.getByRole("checkbox", { name: "Vim keybindings" })).toBeInTheDocument();
    await userEvent.keyboard("k");
    expect(screen.getByRole("combobox", { name: "Theme" })).toBeInTheDocument();
  });

  it("every row has its help text", () => {
    setup();

    expect(screen.getByText(/Colours for the whole app/)).toBeInTheDocument();
    expect(screen.getByText(/The editor and preview text size/)).toBeInTheDocument();
  });

  it("search shows the matching rows from every section; <esc> clears it, then closes", async () => {
    const onsave = setup();

    await userEvent.type(screen.getByRole("searchbox", { name: "Search settings" }), "scroll");
    expect(screen.getByRole("checkbox", { name: "Scroll sync with the editor" })).toBeInTheDocument();
    expect(screen.queryByRole("combobox", { name: "Theme" })).toBeNull();

    await userEvent.clear(screen.getByRole("searchbox", { name: "Search settings" }));
    await userEvent.type(screen.getByRole("searchbox", { name: "Search settings" }), "font");
    expect(screen.getByRole("combobox", { name: "Font" })).toBeInTheDocument();
    expect(screen.getByRole("spinbutton", { name: "Font size" })).toBeInTheDocument();

    await userEvent.type(screen.getByRole("searchbox", { name: "Search settings" }), "zzz");
    expect(screen.getByText(/No setting matches/)).toBeInTheDocument();

    await userEvent.keyboard("{Escape}");
    expect(screen.getByRole("searchbox", { name: "Search settings" })).toHaveValue("");
    expect(onsave.onclose).not.toHaveBeenCalled();
    await userEvent.keyboard("{Escape}");
    expect(onsave.onclose).toHaveBeenCalled();
  });

  it("Reset to defaults puts the open section back as slate ships it, and only that section", async () => {
    const settings = defaultSettings();
    settings.editor = { vim: false, line_width: 72, line_numbers: "off", show_frontmatter: true };
    settings.appearance.font_size = 20;
    const onsave = setup({ settings });
    await openSection("Editor");

    await userEvent.click(screen.getByRole("button", { name: "Reset to defaults" }));

    expect(onsave.mock.lastCall![0].editor).toEqual(defaultSettings().editor);
    expect(onsave.mock.lastCall![0].appearance.font_size).toBe(20);
  });

  it("of Agents also the code reviews' part, but not how the last one was read", async () => {
    const settings = defaultSettings();
    settings.code_review = { view: "by-commit", last_style: "diff", open_in: "last", large: 50, large_in_tour: false, tour: false, servers: { gopls: { command: "", off: true } } };
    const onsave = setup({ settings });
    await openSection("Agents");

    await userEvent.click(screen.getByRole("button", { name: "Reset to defaults" }));

    expect(onsave.mock.lastCall![0].code_review).toEqual({ view: "by-commit", last_style: "diff" });
  });

  it("Done closes", async () => {
    const onsave = setup();

    await userEvent.click(screen.getByRole("button", { name: "Done" }));

    expect(onsave.onclose).toHaveBeenCalled();
  });

  it("Help is a section: the docs, with their own topics", async () => {
    setup();

    await openSection("Help");

    // Help loads the first time it opens.
    expect(await screen.findByRole("navigation", { name: "Help topics" })).toBeInTheDocument();
    expect(screen.getByRole("article", { name: "Start here" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Reset to defaults" })).toBeNull();
  });

  it("opens at the section and Help topic asked for", async () => {
    const view: SettingsView = {
      settings: defaultSettings(),
      fonts: [],
      font: "ui-monospace",
      default_font: "ui-monospace",
      default_keys: defaultSettings().keys,
      ...fakeCatalog(),
    };
    render(Settings, { view, spaces: [], onsave: vi.fn(), onmcp: vi.fn(), report: vi.fn(), onclose: vi.fn(), section: "help", topic: "grill-rounds" });

    expect(await screen.findByRole("article", { name: "Grill rounds" })).toBeInTheDocument();
  });
});

describe("History settings", () => {
  it("set the quiet period before slate commits, and turn auto-commit off for a Space", async () => {
    const onsave = vi.fn();
    const view: SettingsView = {
      settings: defaultSettings(),
      fonts: ["Menlo"],
      font: "Menlo",
      default_font: "Menlo",
      default_keys: defaultSettings().keys,
      ...fakeCatalog(),
    };
    render(Settings, { view, spaces: [spaceInfo("notes", { default: true })], onsave, onmcp: vi.fn(), report: vi.fn(), onclose: vi.fn() });
    await openSection("Spaces");

    const quiet = screen.getByRole("spinbutton", { name: "Commit after a quiet period" });
    expect(quiet).toHaveValue(60);
    await userEvent.clear(quiet);
    await userEvent.type(quiet, "120{Tab}");
    const toggle = screen.getByRole("checkbox", { name: "Auto-commit notes" });
    expect(toggle).toBeChecked();
    await userEvent.click(toggle);

    const saved = onsave.mock.calls.map((c) => (c[0] as SettingsData).history);
    expect(saved).toContainEqual({ quiet_seconds: 120, off: [], auto_sync_spaces: [] });
    expect(saved.at(-1)).toEqual({ quiet_seconds: 60, off: ["notes"], auto_sync_spaces: [] });
    // Auto-sync is off until this Space is ticked.
    await userEvent.click(screen.getByRole("checkbox", { name: "Auto-sync notes" }));
    expect((onsave.mock.calls.at(-1)![0] as SettingsData).history?.auto_sync_spaces).toEqual(["notes"]);
  });
});

describe("Settings: Search (semantic search)", () => {
  const toggle = () => screen.getByRole("checkbox", { name: "Semantic search" });

  it("is off by default, and says which model it downloads and how big it is", async () => {
    fakeBackend({});
    setup();

    await openSection("Search");

    await waitFor(() => expect(toggle()).toBeEnabled());
    expect(toggle()).not.toBeChecked();
    const row = toggle().closest("[data-setting]")!;
    expect(row).toHaveTextContent("all-MiniLM-L6-v2");
    expect(row).toHaveTextContent("91 MB");
    expect(screen.getByText(/Not downloaded yet/)).toBeInTheDocument();
  });

  it("turning it on downloads the model with its progress shown, then it is on", async () => {
    const backend = fakeBackend({});
    setup();
    await openSection("Search");
    await waitFor(() => expect(toggle()).toBeEnabled());
    const release = backend.hold("enable_semantic");

    await userEvent.click(toggle());

    expect(toggle()).toBeDisabled();
    await emit(SEMANTIC_PROGRESS_EVENT, [45_551_018, 91_102_036]);
    const bar = await screen.findByRole("progressbar", { name: "Model download" });
    expect(bar).toHaveAttribute("value", "45551018");
    expect(screen.getByText("46 MB of 91 MB")).toBeInTheDocument();
    release();
    await waitFor(() => expect(toggle()).toBeEnabled());
    expect(toggle()).toBeChecked();
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
    expect(backend.of("enable_semantic")).toHaveLength(1);
    expect(screen.getByText(/Downloaded to \/Users\/me\/Library\/Caches\/slate\/.models/)).toBeInTheDocument();
  });

  it("turning it off keeps the model", async () => {
    const backend = fakeBackend({}, { semantic: true });
    setup();
    await openSection("Search");
    await waitFor(() => expect(toggle()).toBeChecked());

    await userEvent.click(toggle());

    await waitFor(() => expect(toggle()).not.toBeChecked());
    expect(backend.of("disable_semantic")).toHaveLength(1);
    expect(screen.getByText(/Downloaded to/)).toBeInTheDocument();
  });

  it("a failed download says why and stays off", async () => {
    const backend = fakeBackend({});
    backend.fail("enable_semantic", "can't load the all-MiniLM-L6-v2 model: no network");
    setup();
    await openSection("Search");
    await waitFor(() => expect(toggle()).toBeEnabled());

    await userEvent.click(toggle());

    expect(await screen.findByRole("alert")).toHaveTextContent("no network");
    expect(toggle()).not.toBeChecked();
  });

  it("picking an embedding model saves it with the settings", async () => {
    fakeBackend({});
    const onsave = setup();
    await openSection("Search");
    const picker = () => screen.getByRole("combobox", { name: "Embedding model" }) as HTMLSelectElement;
    await waitFor(() => expect(picker().options).toHaveLength(6));

    await userEvent.selectOptions(picker(), "EmbeddingGemma-300M");

    const saved = onsave.mock.calls.map((c) => (c[0] as SettingsData).semantic);
    expect(saved.at(-1)).toEqual({ enabled: false, model: "EmbeddingGemma-300M" });
  });
});

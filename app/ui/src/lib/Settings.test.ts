import { render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { defaultSettings, fakeCatalog, spaceInfo } from "../test-fakes";
import type { Settings as SettingsData, SettingsView } from "./api";
import Settings from "./Settings.svelte";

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
  render(Settings, { view, spaces: [], onsave, onmcp: vi.fn(), onclose: vi.fn() });
  return onsave;
}

const optionTexts = (name: string) =>
  Array.from((screen.getByRole("combobox", { name }) as HTMLSelectElement).options).map((o) => o.text);

describe("Settings", () => {
  it("shows the current settings", () => {
    setup();

    expect(screen.getByRole("combobox", { name: "Theme" })).toHaveDisplayValue("Tokyo Night Moon");
    expect(screen.getByRole("combobox", { name: "Font" })).toHaveDisplayValue("Default (Monaspace Neon NF)");
    expect(screen.getByRole("spinbutton", { name: "Font size" })).toHaveValue(14);
    expect(screen.getByRole("checkbox", { name: "Vim keybindings" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: /Wrap at a column/ })).not.toBeChecked();
    expect(screen.getByRole("spinbutton", { name: "Wrap column" })).toBeDisabled();
    expect(screen.getByRole("combobox", { name: "Line numbers" })).toHaveDisplayValue("Relative");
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

  it("wrapping at a column saves that column; unticking saves full width", async () => {
    const onsave = setup();

    await userEvent.click(screen.getByRole("checkbox", { name: /Wrap at a column/ }));
    expect(onsave.mock.lastCall![0].editor.line_width).toBe(100);
  });

  it("line numbers save as absolute, relative or off", async () => {
    const onsave = setup();

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Line numbers" }), "Off");
    expect(onsave.mock.lastCall![0].editor.line_numbers).toBe("off");
  });

  it("a wrap column saves when wrapping is on", async () => {
    const settings = defaultSettings();
    settings.editor.line_width = 80;
    const onsave = setup({ settings });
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

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Layout" }), "Preview only");
    expect(onsave.mock.lastCall![0].preview).toEqual({ layout: "preview-only", scroll_sync: true });

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Layout" }), "Hidden");
    expect(onsave.mock.lastCall![0].preview.layout).toBe("hidden");
  });

  it("scroll sync saves on and off", async () => {
    const onsave = setup();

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
      onclose: vi.fn(),
    });
    return { onsave, onmcp };
  }

  it("shows each Space's MCP access", () => {
    setupSpaces();

    expect(screen.getByRole("combobox", { name: "MCP access for notes" })).toHaveDisplayValue("Read-write");
    expect(screen.getByRole("combobox", { name: "MCP access for work" })).toHaveDisplayValue("Read-only");
    expect(screen.getByText("/Users/me/git/work")).toBeInTheDocument();
  });

  it("changing a Space's MCP access saves it for that Space", async () => {
    const { onmcp } = setupSpaces();

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "MCP access for notes" }), "Read-only");

    expect(onmcp).toHaveBeenCalledWith("notes", "read-only");
  });

  it("the startup Space is the default Space unless one is chosen", async () => {
    const { onsave } = setupSpaces();
    const first = screen.getByRole("combobox", { name: "Open first" });

    expect(first).toHaveDisplayValue("The default Space (notes)");
    expect(optionTexts("Open first")).toEqual(["The default Space (notes)", "notes", "work"]);
    await userEvent.selectOptions(first, "work");
    expect(onsave.mock.lastCall![0].startup).toEqual({ space: "work", restore_session: true });
  });

  it("choosing the default Space again saves none", async () => {
    const { onsave } = setupSpaces({ space: "work", restore_session: true });

    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Open first" }), "The default Space (notes)");

    expect(onsave.mock.lastCall![0].startup).toEqual({ space: null, restore_session: true });
  });

  it("a fresh window starts in TODAY unless another mode is chosen", async () => {
    const { onsave } = setupSpaces();
    const start = screen.getByRole("combobox", { name: "Start in" });

    expect(start).toHaveDisplayValue("TODAY");
    expect(optionTexts("Start in")).toEqual(["WRITE", "PLAN", "REVIEW", "INSIGHTS", "TODAY"]);
    await userEvent.selectOptions(start, "PLAN");

    expect(onsave.mock.lastCall![0].startup).toEqual({ restore_session: true, mode: "plan" });
  });

  it("reopening the last session's windows and Pages saves on and off", async () => {
    const { onsave } = setupSpaces();
    const restore = screen.getByRole("checkbox", { name: "Reopen last session's windows and Pages" });

    expect(restore).toBeChecked();
    await userEvent.click(restore);

    expect(onsave.mock.lastCall![0].startup).toEqual({ restore_session: false });
  });
});

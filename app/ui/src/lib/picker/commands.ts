// The picker's openers for one window (the quick switcher, open/recent
// Pages, the command palette, New from template, New template, New Page)
// and the palette's commands: every slate action, from slate-core's leader
// actions (with any global shortcut), the global ones, then the window's
// own (Settings, Keybindings, the Space switcher, the file actions on the
// open Page and the grill actions on the grill round open in WRITE).
import { type GlobalAction, type LeaderAction, type Settings, type Template, api } from "../api";
import type { GrillAction } from "../grill/keys";
import type { LeaderHandlers, LeaderLabels } from "../leader";
import { message } from "../pageSession.svelte";
import { GLOBAL_ACTIONS, showShortcut } from "../shortcuts";
import type { PickerSource } from "./source";
import { type Command, commandSource, pageSource, templateSource } from "./sources";

/** A one-line question (`Prompt.svelte`): `submit` gets the answer. */
export interface Ask {
  title: string;
  label: string;
  hint: string;
  /** The answer to start from. */
  value?: string;
  submit: (value: string) => void;
}

export interface PickerHost {
  /** The picker open now, if any. */
  current(): PickerSource | null;
  show(source: PickerSource): void;
  close(): void;
  ask(question: Ask): void;
  closePrompt(): void;
  space(): string | null;
  /** The Space's Pages, and the order "open or recent" lists them in. */
  pages(): string[];
  recent(): string[];
  read(path: string): Promise<string>;
  /** Opens a Page in WRITE (from another mode, with <C-o> back). */
  open(path: string): void;
  /** Reads the Space again (a Page was made). */
  reload(): Promise<void>;
  report(error: string | null): void;
  notice(text: string): void;
  settings(): Settings | null;
  labels(): LeaderLabels;
  leaderHandlers: LeaderHandlers;
  /** The window's own commands (Settings, the file and grill actions, …). */
  extra(): Command[];
}

export function createPickers(host: PickerHost) {
  const toggle = (title: string, source: () => PickerSource) => {
    if (host.current()?.title === title) host.close();
    else host.show(source());
  };

  /** Makes a Page with `run`, then shows the Space again and opens it. */
  async function made(run: (space: string) => Promise<string>) {
    const space = host.space();
    if (!space) return;
    host.closePrompt();
    try {
      const path = await run(space);
      host.report(null);
      await host.reload();
      host.open(path);
    } catch (e) {
      host.report(message(e));
    }
  }

  const pages = (title: string, list: () => string[]) =>
    pageSource({ title, pages: list, read: host.read, open: (p) => host.open(p) });

  return {
    quickSwitcher: () => toggle("Find Pages", () => pages("Find Pages", host.pages)),
    recentPages: () => host.show(pages(host.labels().actions["recent-pages"] ?? "Open or recent Pages", host.recent)),
    commandPalette: () => toggle("Commands", () => commandSource(() => paletteCommands(host))),
    newFromTemplate() {
      const space = host.space();
      if (!space) return;
      host.show(
        templateSource(
          () => api.templates(space),
          (t: Template) =>
            host.ask({
              title: `New from ${t.name}`,
              label: "Title",
              hint: "Goes to the Inbox",
              submit: (title) => void made((s) => api.createFromTemplate(s, t.name, title)),
            }),
        ),
      );
    },
    newTemplate() {
      host.ask({
        title: "New template",
        label: "Template name",
        hint: "Makes templates/<name>.md (type: template)",
        submit: (name) => void made((s) => api.createTemplate(s, name)),
      });
    },
    newPage() {
      host.ask({
        title: "New Page",
        label: "Path",
        hint: "Space-relative; .md is added",
        submit: (path) =>
          void made(async (s) => {
            const page = path.endsWith(".md") ? path : `${path}.md`;
            await api.createPage(s, page);
            return page;
          }),
      });
    },
  };
}

/** The grill actions the palette runs on the grill round open in WRITE. */
export const GRILL_COMMANDS: { action: GrillAction; label: string; keys: string }[] = [
  { action: "accept", label: "Grill: accept suggestion", keys: "<c-y>" },
  { action: "save", label: "Grill: save answer", keys: "<c-s>" },
  { action: "reopen", label: "Grill: reopen", keys: "o" },
  { action: "rephrase", label: "Grill: ask Claude to rephrase", keys: "<c-c>" },
  { action: "copy-next", label: "Grill: copy next", keys: "gn" },
  { action: "next", label: "Grill: next question", keys: "]q" },
  { action: "prev", label: "Grill: previous question", keys: "[q" },
];

/** Every slate action for the palette: leader actions (with any global shortcut), the global ones, then the window's own. */
export function paletteCommands(host: Pick<PickerHost, "settings" | "labels" | "leaderHandlers" | "extra">): Command[] {
  const k = host.settings()?.keys;
  const leaderKey = k?.leader === "space" ? "SPC" : (k?.leader ?? "SPC");
  const leaderKeys = (a: LeaderAction) => (k?.leader_bindings[a] ? [`${leaderKey} ${[...k.leader_bindings[a]].join(" ")}`] : []);
  const shortcutKeys = (a: GlobalAction) => (k?.shortcuts?.[a] ? [showShortcut(k.shortcuts[a])] : []);
  const labels = host.labels().actions;
  const list: Command[] = Object.keys(labels)
    .filter((a) => a !== "command-palette")
    .map((a) => ({
      id: a,
      label: labels[a],
      keys: [...leaderKeys(a), ...(a in GLOBAL_ACTIONS ? shortcutKeys(a as GlobalAction) : [])],
      ready: a in host.leaderHandlers,
      run: () => host.leaderHandlers[a]?.(),
    }));
  list.push({
    id: "quick-capture",
    label: GLOBAL_ACTIONS["quick-capture"],
    keys: shortcutKeys("quick-capture"),
    ready: false,
    about: "A small window that saves a thought to the default Space's Inbox (TICK-016).",
    run: () => {},
  });
  list.push(...host.extra());
  return list;
}

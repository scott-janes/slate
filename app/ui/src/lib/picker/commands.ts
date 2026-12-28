// The picker's openers for one window (the quick switcher, open/recent
// Pages, full-text search and its resume, the command palette, New from
// template, New template, New Page)
// and the palette's commands: every slate action, from slate-core's leader
// actions (with any global shortcut), the global ones, then the window's
// own (Settings, Keybindings, the Space switcher, the file actions on the
// open Page and the grill actions on the grill round open in WRITE).
import { type GlobalAction, type LeaderAction, type Settings, type Template, api } from "../api";
import { type GrillAction, grillKeysOf } from "../grill/keys";
import type { LeaderHandlers, LeaderLabels } from "../leader";
import { message } from "../pageSession.svelte";
import { runAction } from "../actions";
import type { SidebarContext } from "../sidebar/types";
import { GLOBAL_ACTIONS, showShortcut } from "../shortcuts";
import type { PickerSource } from "./source";
import { type Command, commandSource, pageSource, searchSource, templateSource } from "./sources";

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
  /** Opens a Page in WRITE (from another mode, with <C-o> back), at a 1-based line if given. */
  open(path: string, line?: number): void;
  /** Opens Pages as the Buffers list (the picker's <c-q>), the first in WRITE. */
  openList(paths: string[]): void;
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
    pageSource({ title, pages: list, read: host.read, open: (p) => host.open(p), openList: (ps) => host.openList(ps) });

  /** The window's last full-text search, kept for SPC f r (its query and selection live in it). */
  let lastSearch: PickerSource | null = null;
  const newSearch = () =>
    (lastSearch = searchSource({
      search: (query) => {
        const space = host.space();
        return space ? api.search(space, query) : Promise.resolve({ hits: [], total: 0 });
      },
      semantic: (query) => {
        const space = host.space();
        return space ? api.semanticSearch(space, query) : Promise.resolve({ hits: [], total: 0 });
      },
      read: host.read,
      open: (path, line) => host.open(path, line),
      openList: (paths) => host.openList(paths),
      indexing: (semantic) => {
        const space = host.space();
        return space ? api.searchIndexing(space, semantic) : Promise.resolve(false);
      },
      report: host.report,
    }));

  return {
    quickSwitcher: () => toggle("Find Pages", () => pages("Find Pages", host.pages)),
    /** SPC f g: a new full-text search. */
    search: () => host.show(newSearch()),
    /** SPC f r: the last search as it was left (a new one if none). */
    resumeSearch: () => host.show(lastSearch ?? newSearch()),
    /** The Space changed: a search over the old one isn't resumed. */
    forgetSearch: () => (lastSearch = null),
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

/** The grill actions the palette runs on the grill round open in WRITE (their keys from `GRILL_KEYS`). */
export const GRILL_COMMANDS: { action: GrillAction; label: string; keys: string }[] = (
  [
    ["accept", "Grill: accept suggestion"],
    ["save", "Grill: save answer"],
    ["reopen", "Grill: reopen"],
    ["rephrase", "Grill: ask Claude to rephrase"],
    ["copy-next", "Grill: copy next"],
    ["next", "Grill: next question"],
    ["prev", "Grill: previous question"],
  ] as [GrillAction, string][]
).map(([action, label]) => ({ action, label, keys: grillKeysOf(action) }));

/** Keys slate fixes for a leader action, beside its leader keys. */
const FIXED_KEYS: Record<string, string[]> = { settings: ["⌘,"], help: ["F1"] };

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
      keys: [...leaderKeys(a), ...(a in GLOBAL_ACTIONS ? shortcutKeys(a as GlobalAction) : []), ...(FIXED_KEYS[a] ?? [])],
      ready: a in host.leaderHandlers,
      run: () => void runAction(a, { leader: host.leaderHandlers }),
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

export interface WindowCommandsHost {
  openKeybindings(): void;
  /** Files a plan to a project (the open Page, if it is one). */
  fileToProject(): void;
  openSwitcher(): void;
  toggleFrontmatter(): void;
  newPage(): void;
  /** The open Page. */
  page(): string | null;
  /** The sidebar's file actions (`lib/fileOps.ts`). */
  files: Pick<SidebarContext["files"], "createFolder" | "movePage" | "deletePage">;
  /** Runs a grill action on the round open in WRITE; false if none is. */
  runGrill(action: GrillAction): boolean;
  ask(question: Ask): void;
  closePrompt(): void;
  report(error: string | null): void;
}

/** The palette's commands beyond the leader and global actions: the window's own. */
export function windowCommands(host: WindowCommandsHost): Command[] {
  const command = (id: string, label: string, run: () => void, keys: string[] = []): Command => ({ id, label, keys, ready: true, run });
  const answered = (then: (value: string) => void) => (value: string) => {
    host.closePrompt();
    then(value);
  };
  /** Runs `run` on the open Page; says so when none is open. */
  const onPage = (run: (path: string) => void) => () => {
    const path = host.page();
    if (path) run(path);
    else host.report("Open a Page first");
  };
  return [
    command("keybindings", "Keybindings", host.openKeybindings),
    command("file-to-project", "Move to project…", host.fileToProject, ["f"]),
    command("switch-space", "Switch Space", host.openSwitcher, ["⌘⇧O"]),
    command("toggle-frontmatter", "Toggle frontmatter", host.toggleFrontmatter),
    command("new-page", "New Page", host.newPage),
    command("new-folder", "New folder", () =>
      host.ask({ title: "New folder", label: "Path", hint: "Space-relative", submit: answered((path) => void host.files.createFolder(path)) }),
    ),
    command(
      "move-page",
      "Move or rename Page",
      onPage((path) =>
        host.ask({
          title: "Move or rename Page",
          label: "Move to",
          hint: "Space-relative; never over a Page",
          value: path,
          submit: answered((to) => void host.files.movePage(path, to)),
        }),
      ),
    ),
    command(
      "delete-page",
      "Delete Page",
      onPage((path) =>
        host.ask({
          title: "Delete Page",
          label: `Delete ${path}? y deletes`,
          hint: "A copy is kept in the Space's data folder",
          submit: answered((answer) => {
            if (answer.toLowerCase() === "y") void host.files.deletePage(path);
          }),
        }),
      ),
    ),
    ...GRILL_COMMANDS.map(({ action, label, keys }) =>
      command(
        `grill-${action}`,
        label,
        () => {
          if (!host.runGrill(action)) host.report("Open a grill round in WRITE to answer it from the palette");
        },
        [keys],
      ),
    ),
  ];
}

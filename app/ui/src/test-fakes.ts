// A fake slate backend for component tests: Tauri `invoke` answered by
// mockIPC from in-memory Pages (kept per Space), Spaces and settings,
// recording every call. Like the app, commands on Pages name the Space they
// mean and are refused if the window shows another one by then.
import { emit } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import {
  PAGE_CHANGES_EVENT,
  type AppMode,
  type GitState,
  type McpAccess,
  type PageChange,
  type Settings,
  type SettingsView,
  type SpaceInfo,
  type SpaceView,
} from "./lib/api";

export interface Call {
  cmd: string;
  args: Record<string, unknown>;
}

export const defaultSettings = (): Settings => ({
  appearance: { theme: "tokyo-night-moon", font_size: 14 },
  editor: { vim: true, line_width: "full", line_numbers: "relative" },
  preview: { layout: "side-by-side", scroll_sync: true },
  startup: { restore_session: true },
  keys: {
    leader: "space",
    leader_bindings: {
      "toggle-tree": "e",
      "quick-switcher": "ff",
      search: "fg",
      "recent-pages": "fb",
      "resume-search": "fr",
      history: "gg",
      "close-page": "q",
      board: "bb",
      today: "bt",
      "toggle-preview": "p",
      "copy-for-claude": "c",
      "mode-write": "1",
      "mode-plan": "2",
      "mode-review": "3",
      "mode-insights": "4",
      "mode-today": "5",
      zen: "z",
    },
  },
});

export const spaceInfo = (name: string, more: Partial<SpaceInfo> = {}): SpaceInfo => ({
  name,
  path: `/Users/me/${name}`,
  default: false,
  mcp: "read-write",
  exists: true,
  ...more,
});

export interface FakeOptions {
  settings?: Settings;
  fonts?: string[];
  /** The configured Spaces; the first is this window's. Default: `notes`. */
  spaces?: SpaceInfo[];
  /** The Page this window reopens from the last session. */
  page?: string;
  /** This window's app mode from the last session (default WRITE). */
  mode?: AppMode;
  /** What the folder picker returns (null: cancelled). */
  picked?: string | null;
  /** The Space's git state; null (the default) when it isn't a git repo. */
  git?: GitState | null;
  /** The system clipboard's text. */
  clipboard?: string;
  /** The Pages of the other Spaces, by Space name (the first Space's are `pages`). */
  spacePages?: Record<string, Record<string, string>>;
}

/** A conflict's losing side, kept in the Space's cache folder (`keep_conflict`). */
export interface Kept {
  space: string;
  path: string;
  text: string;
  /** Where it was kept. */
  file: string;
}

export function fakeBackend(pages: Record<string, string>, options: FakeOptions = {}) {
  const calls: Call[] = [];
  let settings = options.settings ?? defaultSettings();
  const fonts = options.fonts ?? ["Menlo", "Monaspace Neon NF"];
  let spaces = options.spaces ?? [spaceInfo("notes", { default: true })];
  /** This window's Space. */
  let current = spaces[0].name;
  /** Every Space's Pages, by Space name. */
  const store: Record<string, Record<string, string>> = { ...options.spacePages, [current]: pages };
  const pagesOf = (space: string) => (store[space] ??= {});
  const kept: Kept[] = [];
  /** Folders made with `create_folder` (the others come from the Pages' paths). */
  const madeFolders: Record<string, Set<string>> = {};
  const foldersOf = (space: string) => {
    const all = new Set(madeFolders[space] ?? []);
    for (const path of Object.keys(pagesOf(space))) {
      const parts = path.split("/");
      for (let i = 1; i < parts.length; i++) all.add(parts.slice(0, i).join("/"));
    }
    return [...all].sort();
  };
  let reopen = options.page ?? null;
  let mode: AppMode = options.mode ?? "write";
  let git = options.git ?? null;
  const system = { clipboard: options.clipboard ?? "" };
  const view = (): SettingsView => ({
    settings,
    fonts,
    font: settings.appearance.font_family ?? "Monaspace Neon NF",
    default_font: "Monaspace Neon NF",
  });
  const spaceView = (): SpaceView => {
    const info = spaces.find((s) => s.name === current)!;
    return {
      name: current,
      path: info.path,
      exists: info.exists,
      pages: info.exists ? Object.keys(pagesOf(current)).sort() : [],
      folders: info.exists ? foldersOf(current) : [],
      page: reopen,
      mode,
    };
  };

  /** The window's Space, which a command for `space` must be on (as `Windows::space_checked`). */
  const shown = (space: unknown): string => {
    if (space !== current) throw `this window shows Space \`${current}\` now, not \`${space}\``;
    return current;
  };

  /** Commands held until released (see `hold`). */
  const held = new Map<string, Promise<void>>();

  mockIPC(async (cmd, payload) => {
    const args = (payload ?? {}) as Record<string, unknown>;
    calls.push({ cmd, args });
    await held.get(cmd);
    switch (cmd) {
      case "space":
        return spaceView();
      case "spaces":
        return spaces;
      case "open_space":
        return null;
      case "switch_space":
        current = args.name as string;
        reopen = null;
        return spaceView();
      case "create_space":
        spaces = spaces.map((s) => (s.name === current ? { ...s, exists: true } : s));
        return spaceView();
      case "add_space": {
        // The core's checks are tested in Rust; these stand in for them.
        const name = args.name as string;
        if (!/^[a-z0-9][a-z0-9-]*$/.test(name) || name === "page" || name === "open")
          throw `\`${name}\` isn't a valid Space name`;
        if (spaces.some((s) => s.name === name)) throw `\`${name}\` is listed twice`;
        spaces = [...spaces, spaceInfo(name, { path: args.path as string })];
        return spaces;
      }
      case "set_mcp_access":
        spaces = spaces.map((s) => (s.name === args.name ? { ...s, mcp: args.access as McpAccess } : s));
        return spaces;
      case "pick_folder":
        return options.picked ?? null;
      case "set_open_page":
        return null;
      case "set_mode":
        mode = args.mode as AppMode;
        return null;
      case "read_page":
        return pagesOf(shown(args.space))[args.path as string];
      case "save_page": {
        // Refused, as the core does, when the disk no longer has the text the edits were based on.
        const here = pagesOf(shown(args.space));
        const path = args.path as string;
        const disk = here[path];
        if (disk !== undefined && disk !== args.base) return { kind: "changed", disk };
        here[path] = args.text as string;
        return { kind: "saved" };
      }
      case "toggle_task": {
        // Flips the box like the core does (its Done dates are tested in Rust).
        const here = pagesOf(shown(args.space));
        const path = args.path as string;
        const lines = here[path].split("\n");
        const i = (args.line as number) - 1;
        if (lines[i] !== args.text) throw `line ${args.line} of \`${path}\` has changed since it was read`;
        const done = /^\s*[*+-] \[ \]/.test(lines[i]);
        lines[i] = lines[i].replace(/\[[ xX]\]/, done ? "[x]" : "[ ]");
        here[path] = lines.join("\n");
        return { done, text: here[path] };
      }
      // Stand-ins for the core's Page files (its path checks are tested in Rust).
      case "create_page": {
        const here = pagesOf(shown(args.space));
        const path = args.path as string;
        if (path in here) throw `there is already a Page \`${path}\` in Space \`${current}\``;
        here[path] = "";
        return null;
      }
      case "move_page": {
        const here = pagesOf(shown(args.space));
        const [from, to] = [args.from as string, args.to as string];
        if (!(from in here)) throw `no Page \`${from}\` in Space \`${current}\``;
        if (to in here) throw `there is already a Page \`${to}\` in Space \`${current}\``;
        here[to] = here[from];
        delete here[from];
        return null;
      }
      case "delete_page": {
        const here = pagesOf(shown(args.space));
        const path = args.path as string;
        if (!(path in here)) throw `no Page \`${path}\` in Space \`${current}\``;
        delete here[path];
        return null;
      }
      case "create_folder": {
        const space = shown(args.space);
        const path = args.path as string;
        if (foldersOf(space).includes(path)) throw `there is already a folder \`${path}\` in Space \`${space}\``;
        (madeFolders[space] ??= new Set()).add(path);
        return null;
      }
      case "keep_conflict": {
        const space = shown(args.space);
        const path = args.path as string;
        const file = `/cache/${space}/conflicts/${path.replace(/\.md$/, "")}.2026-12-24T09-30-00.md`;
        kept.push({ space, path, text: args.text as string, file });
        return file;
      }
      case "git_state":
        return git;
      case "page_counts": {
        // Rough stand-ins for the core's Card and grill parsing (tested in Rust).
        const lines = (args.text as string).split("\n");
        const round = lines.includes("type: grill-round");
        return {
          cards: lines.filter((l) => /^\s*[-*+] \[ \] .*\[status: /.test(l)).length,
          questions: round ? lines.filter((l) => /^[-*+] \[ \] /.test(l)).length : 0,
        };
      }
      case "clipboard_text":
        return system.clipboard;
      case "set_clipboard_text":
        system.clipboard = args.text as string;
        return null;
      case "settings":
        return view();
      case "save_settings":
        settings = args.settings as Settings;
        return view();
      default:
        throw new Error(`unexpected command ${cmd}`);
    }
  }, { shouldMockEvents: true });
  mockWindows("main");

  return {
    calls,
    /** The first Space's Pages. */
    pages,
    /** A Space's Pages. */
    pagesOf,
    /** The conflicts' losing sides kept so far. */
    kept,
    /** The system clipboard. */
    system,
    /** Changes the Space's git state (as a commit or edit outside slate would). */
    setGit(state: GitState | null) {
      git = state;
    },
    /** The calls of one command. */
    of: (cmd: string) => calls.filter((c) => c.cmd === cmd),
    /** Holds every `cmd` call until the returned function is called. */
    hold(cmd: string): () => void {
      let release = () => {};
      held.set(cmd, new Promise<void>((r) => (release = r)));
      return () => {
        held.delete(cmd);
        release();
      };
    },
    /**
     * Writes (or, with `null`, deletes) Pages as Claude or git would, then
     * sends the change event the app's watcher would, for `space` (this
     * window's Space unless given).
     */
    async outside(changed: Record<string, string | null>, space = current): Promise<void> {
      const here = pagesOf(space);
      const changes: PageChange[] = Object.entries(changed).map(([path, text]) => {
        const kind = text === null ? "removed" : path in here ? "changed" : "added";
        if (text === null) delete here[path];
        else here[path] = text;
        return { path, kind, origin: "outside" };
      });
      await emit(PAGE_CHANGES_EVENT, { space, changes });
    },
  };
}

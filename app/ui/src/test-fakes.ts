// A fake slate backend for component tests: Tauri `invoke` answered by
// mockIPC from in-memory Pages, Spaces and settings, recording every call.
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import {
  PAGE_CHANGES_EVENT,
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
  /** What the folder picker returns (null: cancelled). */
  picked?: string | null;
  /** The Space's git state; null (the default) when it isn't a git repo. */
  git?: GitState | null;
  /** The system clipboard's text. */
  clipboard?: string;
}

export function fakeBackend(pages: Record<string, string>, options: FakeOptions = {}) {
  const calls: Call[] = [];
  let settings = options.settings ?? defaultSettings();
  const fonts = options.fonts ?? ["Menlo", "Monaspace Neon NF"];
  let spaces = options.spaces ?? [spaceInfo("notes", { default: true })];
  /** This window's Space. */
  let current = spaces[0].name;
  let reopen = options.page ?? null;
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
      pages: info.exists ? Object.keys(pages).sort() : [],
      page: reopen,
    };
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
      case "read_page":
        return pages[args.path as string];
      case "save_page":
        pages[args.path as string] = args.text as string;
        return null;
      case "toggle_task": {
        // Flips the box like the core does (its Done dates are tested in Rust).
        const path = args.path as string;
        const lines = pages[path].split("\n");
        const i = (args.line as number) - 1;
        if (lines[i] !== args.text) throw `line ${args.line} of \`${path}\` has changed since it was read`;
        const done = /^\s*[*+-] \[ \]/.test(lines[i]);
        lines[i] = lines[i].replace(/\[[ xX]\]/, done ? "[x]" : "[ ]");
        pages[path] = lines.join("\n");
        return { done, text: pages[path] };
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

  return {
    calls,
    pages,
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
      const changes: PageChange[] = Object.entries(changed).map(([path, text]) => {
        const kind = text === null ? "removed" : path in pages ? "changed" : "added";
        if (space === current) {
          if (text === null) delete pages[path];
          else pages[path] = text;
        }
        return { path, kind, origin: "outside" };
      });
      await emit(PAGE_CHANGES_EVENT, { space, changes });
    },
  };
}

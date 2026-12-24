// A fake slate backend for component tests: Tauri `invoke` answered by
// mockIPC from in-memory Pages and settings, recording every call.
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { PAGE_CHANGES_EVENT, type PageChange, type Settings, type SettingsView } from "./lib/api";

export interface Call {
  cmd: string;
  args: Record<string, unknown>;
}

export const defaultSettings = (): Settings => ({
  appearance: { theme: "tokyo-night-moon", font_size: 14 },
  editor: { vim: true, line_width: "full", line_numbers: "relative" },
  preview: { layout: "side-by-side", scroll_sync: true },
});

export function fakeBackend(
  pages: Record<string, string>,
  options: { settings?: Settings; fonts?: string[] } = {},
) {
  const calls: Call[] = [];
  let settings = options.settings ?? defaultSettings();
  const fonts = options.fonts ?? ["Menlo", "Monaspace Neon NF"];
  const view = (): SettingsView => ({
    settings,
    fonts,
    font: settings.appearance.font_family ?? "Monaspace Neon NF",
    default_font: "Monaspace Neon NF",
  });

  /** Commands held until released (see `hold`). */
  const held = new Map<string, Promise<void>>();

  mockIPC(async (cmd, payload) => {
    const args = (payload ?? {}) as Record<string, unknown>;
    calls.push({ cmd, args });
    await held.get(cmd);
    switch (cmd) {
      case "space":
        return { name: "notes", pages: Object.keys(pages).sort() };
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
     * sends the change event the app's watcher would.
     */
    async outside(changed: Record<string, string | null>): Promise<void> {
      const changes: PageChange[] = Object.entries(changed).map(([path, text]) => {
        const kind = text === null ? "removed" : path in pages ? "changed" : "added";
        if (text === null) delete pages[path];
        else pages[path] = text;
        return { path, kind, origin: "outside" };
      });
      await emit(PAGE_CHANGES_EVENT, changes);
    },
  };
}

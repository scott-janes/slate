// Leader bindings (Space as the leader, as in the user's Neovim setup): what
// each action is called, and the which-key-style matching of the keys typed
// after the leader. The keys themselves come from the `[keys]` settings
// (slate-core), so they can be remapped. An action is built once the app
// gives it a handler (`LeaderHandlers`, in App.svelte); without one the
// popup marks it "not yet" and its keys do nothing.
import type { LeaderAction, Settings } from "./api";

/** How long after the leader the popup of next keys appears (nvim `timeoutlen`). */
export const LEADER_POPUP_MS = 300;

export const LEADER_ACTIONS: Record<LeaderAction, string> = {
  "toggle-tree": "Sidebar",
  "quick-switcher": "Quick switcher",
  search: "Search all Pages",
  "recent-pages": "Open or recent Pages",
  "resume-search": "Resume last search",
  history: "History",
  "close-page": "Close Page",
  board: "Board",
  today: "Today",
  "toggle-preview": "Toggle preview",
  "copy-for-claude": "Copy for Claude",
  "copy-link": "Copy link",
  "mode-write": "WRITE",
  "mode-plan": "PLAN",
  "mode-review": "REVIEW",
  "mode-insights": "INSIGHTS",
  "mode-today": "TODAY",
  zen: "Zen",
  "command-palette": "Command palette",
  "harpoon-add": "Pin this Page",
  "harpoon-menu": "Pins menu",
  "harpoon-1": "Pin 1",
  "harpoon-2": "Pin 2",
  "harpoon-3": "Pin 3",
  "harpoon-4": "Pin 4",
  "new-from-template": "New from template",
  "new-template": "New template",
};

/** What each built leader action does; an action left out isn't built yet. */
export type LeaderHandlers = Partial<Record<LeaderAction, () => void>>;

/** Names for the first key of multi-key bindings (which-key groups). */
export const LEADER_GROUPS: Record<string, string> = {
  f: "Find",
  g: "History",
  b: "Board",
  h: "Harpoon",
  n: "New",
};

/** One line of the popup: the next key and what it does or leads to. */
export interface LeaderOption {
  key: string;
  label: string;
  /** Leads to more keys (a group) rather than running an action. */
  group: boolean;
  /** The action's feature is built (always true for groups). */
  ready: boolean;
  /** The action it runs (not for groups). */
  action?: LeaderAction;
}

export type LeaderStep =
  | { kind: "pending"; prefix: string; options: LeaderOption[] }
  | { kind: "run"; action: LeaderAction; ready: boolean }
  | { kind: "none" };

/** Whether `e` is the leader key `leader` ("space" or one character). */
export function isLeaderKey(e: KeyboardEvent, leader: string): boolean {
  if (e.metaKey || e.ctrlKey || e.altKey) return false;
  return leader === "space" ? e.key === " " : e.key === leader;
}

/** The bindings of `keys`, without unbound actions. */
function bindings(keys: Settings["keys"]): [LeaderAction, string][] {
  return (Object.entries(keys.leader_bindings) as [LeaderAction, string][]).filter(
    ([action, k]) => k !== "" && action in LEADER_ACTIONS,
  );
}

/** What follows `prefix` (the keys typed after the leader so far); actions with a handler in `handlers` are ready. */
export function leaderStep(keys: Settings["keys"], prefix: string, handlers: LeaderHandlers): LeaderStep {
  const all = bindings(keys);
  const ready = (action: LeaderAction) => action in handlers;
  const exact = all.find(([, k]) => k === prefix);
  if (exact) return { kind: "run", action: exact[0], ready: ready(exact[0]) };
  const next = new Map<string, LeaderOption>();
  for (const [action, k] of all) {
    if (!k.startsWith(prefix)) continue;
    const key = k[prefix.length];
    if (k.length === prefix.length + 1) {
      next.set(key, { key, label: LEADER_ACTIONS[action], group: false, ready: ready(action), action });
    } else if (!next.has(key)) {
      next.set(key, { key, label: LEADER_GROUPS[prefix + key] ?? `+${prefix + key}`, group: true, ready: true });
    }
  }
  if (next.size === 0) return { kind: "none" };
  const options = [...next.values()].sort((a, b) => a.key.localeCompare(b.key));
  return { kind: "pending", prefix, options };
}

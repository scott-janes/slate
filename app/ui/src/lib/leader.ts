// Leader bindings (Space as the leader, as in the user's Neovim setup): what
// each action is called, whether its feature is built yet, and the
// which-key-style matching of the keys typed after the leader. The keys
// themselves come from the `[keys]` settings (slate-core), so they can be
// remapped; flip `ready` here when a later ticket builds a feature.
import type { LeaderAction, Settings } from "./api";

/** How long after the leader the popup of next keys appears (nvim `timeoutlen`). */
export const LEADER_POPUP_MS = 300;

export const LEADER_ACTIONS: Record<LeaderAction, { label: string; ready: boolean }> = {
  "toggle-tree": { label: "Toggle tree", ready: true },
  "quick-switcher": { label: "Quick switcher", ready: false },
  search: { label: "Search all Pages", ready: false },
  "recent-pages": { label: "Open or recent Pages", ready: true },
  "resume-search": { label: "Resume last search", ready: false },
  history: { label: "History", ready: false },
  "close-page": { label: "Close Page", ready: true },
  board: { label: "Board", ready: false },
  today: { label: "Today", ready: false },
  "toggle-preview": { label: "Toggle preview", ready: true },
  "copy-for-claude": { label: "Copy for Claude", ready: false },
};

/** Names for the first key of multi-key bindings (which-key groups). */
export const LEADER_GROUPS: Record<string, string> = {
  f: "Find",
  g: "History",
  b: "Board",
};

/** One line of the popup: the next key and what it does or leads to. */
export interface LeaderOption {
  key: string;
  label: string;
  /** Leads to more keys (a group) rather than running an action. */
  group: boolean;
  /** The action's feature is built (always true for groups). */
  ready: boolean;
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

/** What follows `prefix` (the keys typed after the leader so far). */
export function leaderStep(keys: Settings["keys"], prefix: string): LeaderStep {
  const all = bindings(keys);
  const exact = all.find(([, k]) => k === prefix);
  if (exact) return { kind: "run", action: exact[0], ready: LEADER_ACTIONS[exact[0]].ready };
  const next = new Map<string, LeaderOption>();
  for (const [action, k] of all) {
    if (!k.startsWith(prefix)) continue;
    const key = k[prefix.length];
    if (k.length === prefix.length + 1) {
      next.set(key, { key, label: LEADER_ACTIONS[action].label, group: false, ready: LEADER_ACTIONS[action].ready });
    } else if (!next.has(key)) {
      next.set(key, { key, label: LEADER_GROUPS[prefix + key] ?? `+${prefix + key}`, group: true, ready: true });
    }
  }
  if (next.size === 0) return { kind: "none" };
  const options = [...next.values()].sort((a, b) => a.key.localeCompare(b.key));
  return { kind: "pending", prefix, options };
}

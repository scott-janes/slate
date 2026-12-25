// Leader bindings (Space as the leader, as in the user's Neovim setup): the
// which-key-style matching of the keys typed after the leader. The actions,
// their labels and default keys, and the group names come from slate-core
// (`SettingsView.leader_actions`/`leader_groups`); the keys themselves from
// the `[keys]` settings, so they can be remapped. An action is built once
// the app gives it a handler (`LeaderHandlers`, in `lib/app/leaderHandlers.ts`);
// without one the popup marks it "not yet" and its keys do nothing. A new
// action is the Rust enum's variant plus its handler there.
import type { LeaderAction, Settings, SettingsView } from "./api";

/** How long after the leader the popup of next keys appears (nvim `timeoutlen`). */
export const LEADER_POPUP_MS = 300;

/** What each built leader action does; an action left out isn't built yet. */
export type LeaderHandlers = Partial<Record<LeaderAction, () => void>>;

/** The leader actions' and groups' labels, from slate-core. */
export interface LeaderLabels {
  actions: Record<LeaderAction, string>;
  groups: Record<string, string>;
}

/** The labels a settings view carries (none before it is read). */
export function leaderLabels(view: Pick<SettingsView, "leader_actions" | "leader_groups"> | null): LeaderLabels {
  return {
    actions: Object.fromEntries((view?.leader_actions ?? []).map((a) => [a.name, a.label])),
    groups: Object.fromEntries((view?.leader_groups ?? []).map((g) => [g.prefix, g.label])),
  };
}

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

/** The bindings of `keys`, without unbound actions or ones slate-core doesn't know. */
function bindings(keys: Settings["keys"], labels: LeaderLabels): [LeaderAction, string][] {
  return (Object.entries(keys.leader_bindings) as [LeaderAction, string][]).filter(
    ([action, k]) => k !== "" && action in labels.actions,
  );
}

/** What follows `prefix` (the keys typed after the leader so far); actions with a handler in `handlers` are ready. */
export function leaderStep(keys: Settings["keys"], prefix: string, handlers: LeaderHandlers, labels: LeaderLabels): LeaderStep {
  const all = bindings(keys, labels);
  const ready = (action: LeaderAction) => action in handlers;
  const exact = all.find(([, k]) => k === prefix);
  if (exact) return { kind: "run", action: exact[0], ready: ready(exact[0]) };
  const next = new Map<string, LeaderOption>();
  for (const [action, k] of all) {
    if (!k.startsWith(prefix)) continue;
    const key = k[prefix.length];
    if (k.length === prefix.length + 1) {
      next.set(key, { key, label: labels.actions[action], group: false, ready: ready(action), action });
    } else if (!next.has(key)) {
      next.set(key, { key, label: labels.groups[prefix + key] ?? `+${prefix + key}`, group: true, ready: true });
    }
  }
  if (next.size === 0) return { kind: "none" };
  const options = [...next.values()].sort((a, b) => a.key.localeCompare(b.key));
  return { kind: "pending", prefix, options };
}

// What a sync did, as its toast says it (SPC g s and Settings' Sync now).
import type { SyncOutcome } from "./api";

export function syncText(out: SyncOutcome): string {
  if (out.pulled && out.pushed) return "Synced: pulled and pushed";
  if (out.pulled) return `Pulled ${out.behind}`;
  if (out.pushed) return "Pushed";
  return "Already up to date";
}

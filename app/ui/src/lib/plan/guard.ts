// The in-progress guard in the UI (slate-core `in_progress`): what the
// Board's cards, a plan card's ticket rows, R and the Run button say while a
// ticket of the plan is in progress, and when Build anyway is offered.

import type { Guard } from "../api";

/** Build anyway is offered: the ticket is in progress (Doing) but no agent is heard working or waiting. */
export const offersAnyway = (guard: Guard | null | undefined): boolean => guard?.kind === "in-progress" && !guard.activity;

/** Why its step won't start now, in words: the guard's reason, or (in progress) what it is doing. */
export function heldReason(guard: Guard | null | undefined): string | null {
  if (!guard) return null;
  if (guard.reason) return guard.reason;
  if (guard.activity === "working") return "In progress: the agent is working on it";
  if (guard.activity === "waiting") return "In progress: the agent is waiting for you";
  if (guard.computer) return `Being built on ${guard.computer}: Build anyway is in its menu`;
  return "In progress (Doing), no agent heard: Build anyway is in its menu";
}

/** Build in a worktree is offered: the checkout is busy with another ticket of the plan (the app checks the ticket is ready). */
export const offersWorktree = (guard: Guard | null | undefined): boolean => guard?.kind === "busy";

/** The label of Build in a worktree, the same everywhere it is offered. */
export const WORKTREE_LABEL = "Build in a worktree";

/** The menu's Build anyway, the same everywhere it is offered. */
export const ANYWAY_LABEL = "Build anyway";

/** The same, naming the computer it takes the ticket from. */
export const anywayLabel = (guard: Guard | null | undefined): string =>
  guard?.computer ? `${ANYWAY_LABEL} (building on ${guard.computer})` : ANYWAY_LABEL;

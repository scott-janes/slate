// INSIGHTS' numbers and the weekly review (slate-core `insights`).
// Types only, as the app's commands send them; `lib/api.ts` re-exports them.

/** One Card or Page behind an INSIGHTS tile (slate-core `insights::Item`). */
export interface InsightItem {
  space: string;
  path: string;
  /** A line Card's 1-based line; null for a Page. */
  line: number | null;
  title: string;
  /** The number it adds, in words: `19d`, `6.0d`, `1 open`. */
  detail: string;
}

export interface DayCount {
  /** `YYYY-MM-DD`. */
  date: string;
  count: number;
}

export interface WeekCycle {
  /** `w52`: the ISO week. */
  label: string;
  start: string;
  median: number | null;
  count: number;
}

/** One reason Blocked cards give, and how many give it (`no reason` for none). */
export interface BlockedGroup {
  reason: string;
  count: number;
  /** The cards without a reason (always the last group). */
  none: boolean;
}

export interface ProjectRow {
  project: string;
  open: number;
  in_progress: number;
  blocked: number;
  done: number;
}

/** INSIGHTS' numbers, all computed in slate-core (`insights::Insights`); the UI only draws them. */
export interface Insights {
  from: string;
  to: string;
  days: number;
  spaces: string[];
  throughput: { days: DayCount[]; total: number; per_day: number; best: DayCount | null; items: InsightItem[] };
  cycle: {
    count: number;
    median: number | null;
    p90: number | null;
    weeks: WeekCycle[];
    earlier: number | null;
    change_pct: number | null;
    items: InsightItem[];
  };
  grill: {
    rounds: number;
    closed: number;
    open_rounds: number;
    questions: number;
    answered: number;
    accepted: number;
    avg_hours: number | null;
    items: InsightItem[];
  };
  /** The cards Blocked now, by `blocked_reason:` (most first, `no reason` last); each item's detail is its reason. */
  blocked: { groups: BlockedGroup[]; items: InsightItem[] };
  stale: { days: number; items: InsightItem[] };
  projects: { rows: ProjectRow[]; total: ProjectRow; items: InsightItem[] };
}

/** The weekly review page: where it is, and whether this run wrote it (never over one that is there). */
export interface WeeklyReview {
  path: string;
  created: boolean;
}

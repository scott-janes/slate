// How INSIGHTS writes slate-core's numbers: dates, counts, percentages,
// and each chart's text equivalent. Nothing here computes a metric.
import type { DayCount, EditGroup, WeekCycle } from "../api";

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

const parse = (date: string) => {
  const [y, m, d] = date.split("-").map(Number);
  return new Date(Date.UTC(y, m - 1, d));
};

/** `Dec 11`. */
export const dayLabel = (date: string) => {
  const d = parse(date);
  return `${MONTHS[d.getUTCMonth()]} ${d.getUTCDate()}`;
};

/** `Mon 21`. */
export const weekdayLabel = (date: string) => {
  const d = parse(date);
  return `${DAYS[d.getUTCDay()]} ${d.getUTCDate()}`;
};

/** A bar's label: the weekday's letter (`M`), or `Dec 11` on a long range's bars. */
export const barLabel = (date: string, days: number) => (days <= 14 ? DAYS[parse(date).getUTCDay()][0] : dayLabel(date));

/** `Dec 11 – Dec 24`. */
export const rangeLabel = (from: string, to: string) => `${dayLabel(from)} – ${dayLabel(to)}`;

/** `1,284`. */
export const count = (n: number) => n.toLocaleString("en-US");

/** `62%` of `part` in `whole` (0% of nothing). */
export const pct = (part: number, whole: number) => `${whole ? Math.round((part / whole) * 100) : 0}%`;

/** `2.4d`. */
export const days = (n: number) => `${n.toFixed(1)}d`;

/** Cards done per day, as words. */
export const throughputText = (counts: DayCount[]) =>
  `Cards done per day: ${counts.map((d) => `${dayLabel(d.date)} ${d.count}`).join(", ")}`;

/** The cycle-time weeks, as words. */
export const weeksText = (weeks: WeekCycle[]) =>
  `Median cycle time by week: ${weeks.map((w) => `${w.label} ${w.median === null ? "none" : days(w.median)}`).join(", ")}`;

/** One edit group's split, as words. */
export const splitText = (g: EditGroup) =>
  `${g.label}: Claude ${count(g.claude)} lines (${pct(g.claude, g.claude + g.you)}), you ${count(g.you)} lines (${pct(g.you, g.claude + g.you)})`;

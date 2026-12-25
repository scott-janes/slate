// INSIGHTS' state, one per window, shared by the view (the six tiles, or
// one tile drilled into with the Cards and Pages behind it) and its
// sidebar (dashboards, range, Spaces). Every number comes from slate-core's
// `insights` command; this only keeps which range, Space and tile you are
// on, and runs the actions both the keys and the clicks go through.
import { api, type InsightItem, type Insights, type SpaceInfo } from "../api";
import { latest } from "../latest";
import { message } from "../pageSession.svelte";

/** The ranges slate-core offers, in days. */
export const RANGES = [7, 14, 30, 90] as const;
export type Range = (typeof RANGES)[number];

/** The six tiles, numbered 1-6 in this order. */
export const TILES = ["throughput", "cycle", "grill", "edits", "stale", "projects"] as const;
export type TileId = (typeof TILES)[number];

export const TILE_TITLES: Record<TileId, string> = {
  throughput: "Cards done per day",
  cycle: "Cycle time",
  grill: "Grill rounds answered",
  edits: "Claude vs you edits",
  stale: "Stale Cards",
  projects: "Per project",
};

/** The sidebar's dashboards: Overview (every tile), one per tile, and the weekly review. */
export type DashboardId = "overview" | TileId | "weekly";
export const DASHBOARDS: { id: DashboardId; label: string }[] = [
  { id: "overview", label: "Overview" },
  { id: "throughput", label: "Throughput" },
  { id: "cycle", label: "Cycle time" },
  { id: "grill", label: "Grill rounds" },
  { id: "edits", label: "Claude vs you" },
  { id: "stale", label: "Stale Cards" },
  { id: "projects", label: "Projects" },
  { id: "weekly", label: "Weekly review" },
];

export interface InsightsDeps {
  report(error: string | null): void;
  /** Opens an item's Page in WRITE (at its line), in its own Space's window if not this one's. */
  openItem(item: InsightItem): void;
  /** PLAN (the Board), for `gp`. */
  toPlan(): void;
  /** SPC t w: writes this week's review page (or opens the one there). */
  weeklyReview(): void;
}

export class InsightsStore {
  days = $state<Range>(14);
  /** One Space, or null for every Space. */
  space = $state<string | null>(null);
  /** The configured Spaces, for the sidebar. */
  spaces = $state<SpaceInfo[]>([]);
  data = $state<Insights | null>(null);
  loading = $state(false);
  /** The tile in hand, 1-6. */
  tile = $state(1);
  /** Overview, or the tile drilled into. */
  dashboard = $state<"overview" | TileId>("overview");
  /** The item in hand in a drilled tile's list. */
  item = $state(0);

  private reads = latest();

  constructor(private deps: InsightsDeps) {}

  get drilled(): TileId | null {
    return this.dashboard === "overview" ? null : this.dashboard;
  }

  get tileId(): TileId {
    return TILES[this.tile - 1];
  }

  /** The Cards or Pages behind a tile. */
  items(tile: TileId): InsightItem[] {
    return this.data?.[tile].items ?? [];
  }

  /** Reads the numbers again for the range and Space. */
  async load(): Promise<void> {
    const newest = this.reads.start();
    this.loading = true;
    try {
      const [data, spaces] = await Promise.all([api.insights(this.days, this.space), api.spaces()]);
      if (!newest()) return;
      this.data = data;
      this.spaces = spaces;
      this.item = Math.min(this.item, Math.max(0, (this.drilled ? this.items(this.drilled).length : 1) - 1));
    } catch (e) {
      if (newest()) this.deps.report(message(e));
    } finally {
      if (newest()) this.loading = false;
    }
  }

  setRange(days: Range) {
    if (days === this.days) return;
    this.days = days;
    void this.load();
  }

  /** `[` and `]`: the next shorter or longer range. */
  stepRange(by: 1 | -1) {
    const at = RANGES.indexOf(this.days);
    this.setRange(RANGES[Math.max(0, Math.min(RANGES.length - 1, at + by))]);
  }

  setSpace(space: string | null) {
    if (space === this.space) return;
    this.space = space;
    void this.load();
  }

  /** 1-6: the tile in hand (a drilled view shows that tile instead). */
  selectTile(n: number) {
    if (n < 1 || n > TILES.length) return;
    this.tile = n;
    if (this.drilled) this.drill();
  }

  /** <cr> on a tile (or a click): the Cards or Pages behind it. */
  drill(n = this.tile) {
    this.tile = n;
    this.dashboard = TILES[n - 1];
    this.item = 0;
  }

  /** <esc>: back to every tile. */
  back() {
    this.dashboard = "overview";
  }

  /** A sidebar dashboard: Overview, one tile, or the weekly review. */
  open(id: DashboardId) {
    if (id === "weekly") this.deps.weeklyReview();
    else if (id === "overview") this.back();
    else this.drill(TILES.indexOf(id) + 1);
  }

  moveItem(by: 1 | -1) {
    const n = this.drilled ? this.items(this.drilled).length : 0;
    this.item = Math.max(0, Math.min(n - 1, this.item + by));
  }

  /** Opens `item` (a click), else the one in hand in the drilled tile (<cr>). */
  openItem(item?: InsightItem) {
    const list = this.drilled ? this.items(this.drilled) : [];
    const chosen = item ?? list[this.item];
    if (!chosen) return;
    if (list.includes(chosen)) this.item = list.indexOf(chosen);
    this.deps.openItem(chosen);
  }

  toPlan() {
    this.deps.toPlan();
  }

  weeklyReview() {
    this.deps.weeklyReview();
  }
}

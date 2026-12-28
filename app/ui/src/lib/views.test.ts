// Settings, Help, REVIEW and INSIGHTS load the first time they open
// (TICK-016): nothing imports them statically, so they stay out of the
// start-up chunk (the build checks its size; `make app` warns past 500 kB).
import { describe, expect, it } from "vitest";
import { startupGroup } from "./chunks";
import { MODES } from "./modes";
import { loadHelp, loadInsights, loadReview, loadSettings } from "./views";

const SOURCES = import.meta.glob(["../**/*.svelte", "../**/*.ts", "!../**/*.test.ts", "!../test-fakes/**", "!../shots/**"], {
  query: "?raw",
  import: "default",
  eager: true,
}) as Record<string, string>;

const LAZY = ["Settings.svelte", "help/Help.svelte", "review/Review.svelte", "insights/Insights.svelte"];

describe("the views that load when they open", () => {
  it("are imported only by views.ts, and only dynamically", () => {
    const static_ = Object.entries(SOURCES).flatMap(([file, text]) =>
      LAZY.filter((view) => new RegExp(`^\\s*import (?!type )[^;]*["'][./]*(lib/)?${view.replace(".", "\\.")}["']`, "m").test(text)).map(
        (view) => `${file} imports ${view}`,
      ),
    );
    expect(static_).toEqual([]);
    for (const view of LAZY) expect(startupGroup(`/repo/app/ui/src/lib/${view}`)).toBeNull();
  });

  it("each load once, and REVIEW and INSIGHTS open through them", async () => {
    expect(loadSettings()).toBe(loadSettings());
    expect(await loadHelp()).toBe(await loadHelp());
    expect(MODES.find((m) => m.id === "review")?.load).toBe(loadReview);
    expect(MODES.find((m) => m.id === "insights")?.load).toBe(loadInsights);
  });
});

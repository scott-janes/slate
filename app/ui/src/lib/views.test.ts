// Settings, Help, REVIEW and INSIGHTS load the first time they open
// (TICK-016). That they stay out of the start-up chunk is the build's to
// check (`make app` warns past 500 kB); these test the loaders.
import { describe, expect, it } from "vitest";
import { loadHelp, loadSettings, once } from "./views";

describe("the views that load when they open", () => {
  it("load once: a second open gets the same view", async () => {
    expect(loadSettings()).toBe(loadSettings());
    expect(await loadHelp()).toBe(await loadHelp());
  });

  it("a load that fails isn't kept: the next open tries again", async () => {
    let calls = 0;
    const load = once(async () => {
      calls += 1;
      if (calls === 1) throw new Error("chunk missing");
      return { default: "View" };
    });
    await expect(load()).rejects.toThrow("chunk missing");
    expect(await load()).toBe("View");
    expect(await load()).toBe("View");
    expect(calls).toBe(2);
  });
});

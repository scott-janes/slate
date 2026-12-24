import { describe, expect, it } from "vitest";
import { ago, when } from "./time";

describe("when", () => {
  const now = new Date(2026, 11, 24, 12, 0).getTime() / 1000;
  const back = (hours: number) => now - hours * 3600;

  it("reads like ago within a day", () => {
    expect(when(back(0.5), now)).toBe(ago(back(0.5), now));
    expect(when(back(2), now)).toBe("2h");
  });

  it("names the weekday within the week, then the date", () => {
    expect(when(back(48), now)).toBe("Tue");
    expect(when(back(24 * 21), now)).toBe("Dec 3");
  });
});

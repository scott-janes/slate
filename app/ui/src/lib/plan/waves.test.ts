import { describe, expect, it } from "vitest";
import { waveChip } from "./waves";

describe("waveChip", () => {
  it("names a ticket's wave and what it means", () => {
    expect(waveChip(2, null)).toEqual({
      label: "W2",
      tip: "Wave 2: can be built side by side with the plan's other wave 2 tickets",
      issue: false,
    });
  });

  it("says why a ticket has no wave", () => {
    expect(waveChip(null, { kind: "missing", ids: ["TICK-009"] })?.tip).toBe(
      "No wave: blocked_by names TICK-009, which isn't a ticket of this plan",
    );
    expect(waveChip(null, { kind: "cycle", ids: ["TICK-006", "TICK-007"] })).toEqual({
      label: "no wave",
      tip: "No wave: TICK-006 and TICK-007 wait on each other",
      issue: true,
    });
    expect(waveChip(null, { kind: "waits", ids: ["TICK-005", "TICK-006", "TICK-007"] })?.tip).toBe(
      "No wave: waits on TICK-005, TICK-006 and TICK-007, which have no wave",
    );
  });

  it("shows nothing for a done ticket", () => {
    expect(waveChip(null, null)).toBeNull();
  });
});

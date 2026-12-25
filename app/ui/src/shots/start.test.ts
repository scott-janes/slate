// The "Start here" shots' stages read as Help tells them: a finished
// fast-path build has left Doing, so TODAY offers no Build on it.
import { describe, expect, it } from "vitest";
import { fakeNextStep, fakeStatus } from "../test-fakes/rules";
import { START_PAGES } from "./start";

describe("the Start here shots", () => {
  it("stage 5: the built plan is done, with no next step", () => {
    const [path, text] = Object.entries(START_PAGES[5]).find(([p]) => p.endsWith("/plan.md"))!;

    expect(fakeStatus(path, text).column).toBe("done");
    expect(fakeNextStep("", path, text)).toBeNull();
  });
});

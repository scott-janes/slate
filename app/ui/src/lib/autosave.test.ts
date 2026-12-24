import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createAutosave } from "./autosave";

describe("autosave", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("saves once, with the latest text, after typing pauses for the delay", async () => {
    const save = vi.fn().mockResolvedValue(undefined);
    const autosave = createAutosave(save, 400);

    autosave.change("a.md", "h");
    await vi.advanceTimersByTimeAsync(300);
    autosave.change("a.md", "hi");
    await vi.advanceTimersByTimeAsync(399);
    expect(save).not.toHaveBeenCalled();

    await vi.advanceTimersByTimeAsync(1);
    expect(save).toHaveBeenCalledExactlyOnceWith("a.md", "hi");
  });

  it("flush saves a pending change at once, and does nothing with none pending", async () => {
    const save = vi.fn().mockResolvedValue(undefined);
    const autosave = createAutosave(save, 400);

    autosave.change("a.md", "draft");
    await autosave.flush();
    expect(save).toHaveBeenCalledExactlyOnceWith("a.md", "draft");

    await autosave.flush();
    await vi.advanceTimersByTimeAsync(1000);
    expect(save).toHaveBeenCalledTimes(1);
  });

  it("a change to another Page saves the first Page's pending text first", async () => {
    const save = vi.fn().mockResolvedValue(undefined);
    const autosave = createAutosave(save, 400);

    autosave.change("a.md", "A");
    autosave.change("b.md", "B");
    await vi.advanceTimersByTimeAsync(400);

    expect(save.mock.calls).toEqual([
      ["a.md", "A"],
      ["b.md", "B"],
    ]);
  });

  it("reports a failed save to onError", async () => {
    const save = vi.fn().mockRejectedValue("disk full");
    const onError = vi.fn();
    const autosave = createAutosave(save, 400, onError);

    autosave.change("a.md", "x");
    await vi.advanceTimersByTimeAsync(400);

    expect(onError).toHaveBeenCalledWith("disk full");
  });

  it("cancel drops a pending change unsaved", async () => {
    const save = vi.fn().mockResolvedValue(undefined);
    const autosave = createAutosave(save, 400);

    autosave.change("a.md", "mine");
    autosave.cancel();
    await vi.advanceTimersByTimeAsync(1000);
    await autosave.flush();

    expect(save).not.toHaveBeenCalled();
  });

  it("flush waits for a save already under way, and saves run one at a time", async () => {
    let finish = () => {};
    const started: string[] = [];
    const save = vi.fn((_path: string, text: string) => {
      started.push(text);
      return new Promise<void>((r) => (finish = r));
    });
    const autosave = createAutosave(save, 400);
    autosave.change("a.md", "one");
    await vi.advanceTimersByTimeAsync(400);
    autosave.change("a.md", "two");

    let flushed = false;
    void autosave.flush().then(() => (flushed = true));
    await vi.advanceTimersByTimeAsync(0);
    expect(started).toEqual(["one"]);
    expect(flushed).toBe(false);

    finish();
    await vi.advanceTimersByTimeAsync(0);
    expect(started).toEqual(["one", "two"]);
    expect(flushed).toBe(false);
    finish();
    await vi.advanceTimersByTimeAsync(0);
    expect(flushed).toBe(true);
  });
});

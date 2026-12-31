// Toasts (TICK-016): errors and notices stacked bottom right, nvim-notify
// style, replacing the alert bar: the same one again is shown once, the
// oldest goes past four, each goes after a while (errors later, and not
// while the pointer is on it), × dismisses.
import { render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { flushSync } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import ToastStack from "./ToastStack.svelte";
import { MAX_TOASTS, TOAST_MS, Toasts } from "./toasts.svelte";

const texts = () => [...document.querySelectorAll("[data-toast]")].map((t) => t.textContent?.replace("×", "").trim());

describe("toasts", () => {
  beforeEach(() => vi.useFakeTimers({ shouldAdvanceTime: true }));
  afterEach(() => vi.useRealTimers());

  function setup() {
    const toasts = new Toasts();
    render(ToastStack, { toasts });
    return toasts;
  }

  it("stack errors (alerts) and notices (status) in order, the same one shown once", () => {
    const toasts = setup();
    toasts.error("Couldn't save: the disk is full");
    toasts.info("Your edits are kept at /cache/a.md");
    toasts.error("Couldn't tick the task: line 1 changed");
    toasts.error("Couldn't save: the disk is full");
    flushSync();

    expect(texts()).toEqual([
      "Your edits are kept at /cache/a.md",
      "Couldn't tick the task: line 1 changed",
      "Couldn't save: the disk is full",
    ]);
    expect(screen.getAllByRole("alert")).toHaveLength(2);
    expect(screen.getByRole("status", { name: "Notice" })).toHaveAttribute("data-toast", "info");
  });

  it("keep at most four, dropping the oldest; null clears the errors", () => {
    const toasts = setup();
    for (let i = 1; i <= MAX_TOASTS + 1; i++) toasts.error(`error ${i}`);
    toasts.info("saved");
    flushSync();
    expect(texts()).toEqual(["error 3", "error 4", "error 5", "saved"]);

    toasts.error(null);
    flushSync();
    expect(texts()).toEqual(["saved"]);
  });

  it("go after a while, errors later than notices, and not while hovered", async () => {
    const toasts = setup();
    toasts.info("Pinned todo.md as 2");
    toasts.error("No pin 3");
    flushSync();

    vi.advanceTimersByTime(TOAST_MS.info);
    flushSync();
    expect(texts()).toEqual(["No pin 3"]);

    await userEvent.hover(screen.getByRole("alert"));
    vi.advanceTimersByTime(TOAST_MS.error * 2);
    flushSync();
    expect(texts()).toEqual(["No pin 3"]);
    await userEvent.unhover(screen.getByRole("alert"));
    vi.advanceTimersByTime(TOAST_MS.error);
    flushSync();
    expect(texts()).toEqual([]);
  });

  it("one that stays waits for its button or ×, through other toasts and time", async () => {
    const toasts = setup();
    const ran: string[] = [];
    const button = (label: string) => ({ label, run: () => void ran.push(label) });
    toasts.info("slate 0.4.1 is ready", button("Restart"), { more: button("What's new"), stay: true });
    for (let i = 0; i < MAX_TOASTS; i++) toasts.info(`notice ${i}`);
    toasts.info(null);
    vi.advanceTimersByTime(TOAST_MS.error * 2);
    flushSync();
    expect(toasts.list.map((t) => t.text)).toEqual(["slate 0.4.1 is ready"]);

    await userEvent.click(screen.getByRole("button", { name: "What's new" }));
    expect(toasts.list).toHaveLength(1);
    await userEvent.click(screen.getByRole("button", { name: "Restart" }));
    expect(toasts.list).toEqual([]);
    expect(ran).toEqual(["What's new", "Restart"]);
  });

  it("× dismisses one", async () => {
    const toasts = setup();
    toasts.info("one");
    toasts.info("two");
    flushSync();

    await userEvent.click(within(screen.getAllByRole("status")[0]).getByRole("button", { name: "Dismiss" }));
    expect(texts()).toEqual(["two"]);
  });
});

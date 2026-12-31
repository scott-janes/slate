import "@testing-library/jest-dom/vitest";
import { clearMocks } from "@tauri-apps/api/mocks";
import { configure } from "@testing-library/svelte";
import { afterEach } from "vitest";

afterEach(() => clearMocks());

// How long `findBy…` and `waitFor` wait. The default second is too short for
// a view loaded the first time it opens (`lib/views.ts`) on a busy machine.
configure({ asyncUtilTimeout: 5_000 });

// jsdom has no layout; CodeMirror measures text ranges, so give it empty ones.
const noRects = () => [] as unknown as DOMRectList;
const emptyRect = () => new DOMRect(0, 0, 0, 0);
Range.prototype.getClientRects = noRects;
Range.prototype.getBoundingClientRect = emptyRect;

// jsdom has no ResizeObserver; `bind:clientWidth` (INSIGHTS' charts) needs one. Nothing is ever resized here.
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

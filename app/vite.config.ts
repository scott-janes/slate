/// <reference types="vitest/config" />
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import { svelteTesting } from "@testing-library/svelte/vite";
import { resolve } from "node:path";
import { defineConfig, searchForWorkspaceRoot } from "vite";
import { STARTUP_GROUPS } from "./ui/src/lib/chunks.ts";

// The UI lives in ui/; `pnpm tauri dev` serves it on 1420 and
// `pnpm tauri build` embeds dist/ (see tauri.conf.json).
export default defineConfig({
  root: "ui",
  plugins: [svelte({ configFile: resolve(import.meta.dirname, "svelte.config.js") }), tailwindcss(), svelteTesting()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    // The format doc's examples are test fixtures (`?raw` imports).
    fs: { allow: [searchForWorkspaceRoot(import.meta.dirname), resolve(import.meta.dirname, "../docs")] },
  },
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    target: "safari16",
    // Start-up vendor chunks, so no chunk passes the 500 kB warning (see
    // ui/src/lib/chunks.ts); Mermaid, Shiki and the views in
    // ui/src/lib/views.ts stay dynamic imports.
    rolldownOptions: { output: { codeSplitting: { groups: STARTUP_GROUPS } } },
  },
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.ts"],
    setupFiles: ["src/test-setup.ts"],
    // A busy machine (CI's two cores) is slow, not wrong: tests that load
    // Shiki or a lazy view went over the 5 s default.
    testTimeout: 20_000,
  },
});

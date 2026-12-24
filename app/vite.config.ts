/// <reference types="vitest/config" />
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import { svelteTesting } from "@testing-library/svelte/vite";
import { resolve } from "node:path";
import { defineConfig, searchForWorkspaceRoot } from "vite";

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
  build: { outDir: "../dist", emptyOutDir: true, target: "safari16" },
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.ts"],
    setupFiles: ["src/test-setup.ts"],
  },
});

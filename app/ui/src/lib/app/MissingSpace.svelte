<script lang="ts">
  // A window whose Space folder is missing (first run: ~/chalk): an offer
  // to create it as a git repo, or, skipped, how to open another.
  import { createSpace } from "./spaces";
  import type { AppWindow } from "./window.svelte";
  import { keysHere } from "../platform";

  let { w, name, path }: { w: AppWindow; name: string; path: string } = $props();
</script>

{#if w.skippedCreate}
  <p class="m-auto max-w-md text-center text-chrome-muted">
    There's no folder at {path}. Press {keysHere("⌘⇧O")} to open another Space, or add a folder as one.
  </p>
{:else}
  <div role="region" aria-label="Create Space" class="m-auto max-w-md space-y-4 text-center">
    <p>The Space <strong>{name}</strong> lives at {path}, which doesn't exist yet.</p>
    <p class="text-sm text-chrome-muted">slate can create the folder and make it a git repository, so its history is kept.</p>
    <div class="flex justify-center gap-2">
      <button class="btn btn-primary" onclick={() => createSpace(w)}>
        Create it (git init)
      </button>
      <button class="btn btn-quiet" onclick={() => (w.skippedCreate = true)}>
        Skip
      </button>
    </div>
  </div>
{/if}

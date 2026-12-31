<script lang="ts">
  // A window whose Space folder is missing (first run: ~/chalk): an offer
  // to create it as a git repo, or to clone it from the remote it already
  // lives on; or, skipped, how to open another.
  import { cloneMissingSpace, createSpace } from "./spaces";
  import type { AppWindow } from "./window.svelte";
  import { keysHere } from "../platform";

  let { w, name, path }: { w: AppWindow; name: string; path: string } = $props();

  /** The remote's URL is being asked for. */
  let asking = $state(false);
  let cloning = $state(false);
  let url = $state("");

  async function clone(event: SubmitEvent) {
    event.preventDefault();
    if (cloning || !url.trim()) return;
    cloning = true;
    await cloneMissingSpace(w, url.trim());
    cloning = false;
  }
</script>

{#if w.skippedCreate}
  <p class="m-auto max-w-md text-center text-chrome-muted">
    There's no folder at {path}. Press {keysHere("⌘⇧O")} to open another Space, or add a folder as one.
  </p>
{:else}
  <div role="region" aria-label="Create Space" class="m-auto max-w-md space-y-4 text-center">
    <p>The Space <strong>{name}</strong> lives at {path}, which doesn't exist yet.</p>
    {#if asking}
      <p class="text-sm text-chrome-muted">
        The git remote it syncs with. slate clones it into that folder, signed in to the remote as git is on this computer.
      </p>
      <form class="flex justify-center gap-2" onsubmit={clone}>
        <!-- svelte-ignore a11y_autofocus -->
        <input
          class="field w-64"
          type="text"
          spellcheck="false"
          autofocus
          placeholder="ssh://… or https://…"
          aria-label="Remote URL"
          disabled={cloning}
          bind:value={url}
        />
        <button class="btn btn-primary" type="submit" disabled={cloning || !url.trim()}>{cloning ? "Cloning…" : "Clone"}</button>
        <button class="btn btn-quiet" type="button" disabled={cloning} onclick={() => (asking = false)}>Back</button>
      </form>
    {:else}
      <p class="text-sm text-chrome-muted">
        slate can create the folder and make it a git repository, so its history is kept. Already have it on another computer? Get it from its
        remote.
      </p>
      <div class="flex justify-center gap-2">
        <button class="btn btn-primary" onclick={() => createSpace(w)}>
          Create it (git init)
        </button>
        <button class="btn btn-secondary" onclick={() => (asking = true)}>
          Get it from a remote…
        </button>
        <button class="btn btn-quiet" onclick={() => (w.skippedCreate = true)}>
          Skip
        </button>
      </div>
    {/if}
  </div>
{/if}

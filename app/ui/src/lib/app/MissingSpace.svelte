<script lang="ts">
  // A window whose Space folder is missing (first run: ~/chalk): an offer
  // to create it as a git repo, or to get it from where it already lives,
  // the user's own server or any git remote; or, skipped, how to open another.
  import OwnServer from "../OwnServer.svelte";
  import { cloneMissingSpace, createSpace, getFromServer, type OnServer } from "./spaces";
  import type { AppWindow } from "./window.svelte";
  import { keysHere } from "../platform";

  let { w, name, path }: { w: AppWindow; name: string; path: string } = $props();

  /** The remote's URL is being asked for. */
  let asking = $state(false);
  /** The user's own server is being asked for. */
  let server = $state(false);
  /** The remote that couldn't be cloned is on a server slate set up. */
  let found = $state<OnServer | null>(null);
  let cloning = $state(false);
  let url = $state("");

  async function clone(event: SubmitEvent) {
    event.preventDefault();
    if (cloning || !url.trim()) return;
    cloning = true;
    found = await cloneMissingSpace(w, url.trim());
    server = !!found;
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
    {#if server}
      {#if found}
        <p class="text-sm">
          {found.address} looks like a server slate set up. It doesn't know this computer yet: log in once, and slate gives it a key.
        </p>
      {/if}
      <OwnServer
        space={found?.from ?? name}
        at={found?.address}
        does="get"
        run={(login, { from }) => getFromServer(w, login, from)}
        report={(e) => w.toasts.error(e)}
        oncancel={() => {
          server = false;
          found = null;
        }}
      />
    {:else if asking}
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
        slate can create the folder and make it a git repository, so its history is kept. Already have it on another computer? Get it from your server,
        or from any git remote.
      </p>
      <div class="flex flex-wrap justify-center gap-2">
        <button class="btn btn-primary" onclick={() => createSpace(w)}>
          Create it (git init)
        </button>
        <button class="btn btn-secondary" onclick={() => (server = true)}>
          Get it from my server…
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

<script lang="ts">
  // Settings → Spaces → Sync: each Space's remote URL with Test (does it
  // answer?), Set (writes the URL) and Sync now (pull fast-forward, then
  // push, as SPC g s does), and a row to clone a remote into a folder and
  // add it as a Space. My server… opens the form that sets a server of the
  // user's own up as the remote (OwnServer). The URLs are read once the section opens, so Sync
  // now is offered only where a remote is set.
  import { untrack } from "svelte";
  import { api, type ServerLogin, type SpaceInfo } from "./api";
  import OwnServer from "./OwnServer.svelte";
  import { message } from "./pageSession.svelte";
  import SettingRow from "./SettingRow.svelte";
  import { syncText } from "./syncText";

  interface Props {
    /** The configured Spaces, one row each. */
    spaces: SpaceInfo[];
    /** Shows an error as a toast. */
    report: (error: string) => void;
    /** Shows a notice as a toast (Remote reachable, Pushed, …). */
    notice?: (text: string) => void;
    /** Takes the Spaces as they are after a clone added one. */
    onspaces?: (spaces: SpaceInfo[]) => void;
    /** Turns a Space's auto-sync on, once its server is set up. */
    onautosync?: (space: string) => void;
  }

  let { spaces, report, notice = () => {}, onspaces = () => {}, onautosync = () => {} }: Props = $props();

  /** Each Space's remote URL as stored (null: none; empty: typed, not set). */
  const remotes = $state<Record<string, string | null>>({});

  /** The Space whose server is being set up. */
  let serverFor = $state<string | null>(null);

  /** Clone's fields: the new Space's name, the remote, the folder. */
  let cloneName = $state("");
  let cloneUrl = $state("");
  let cloneFolder = $state("");

  $effect(() => {
    const names = spaces.map((sp) => sp.name);
    untrack(() => void load(names));
  });

  /** Reads each Space's remote once, so Sync now knows what to offer. */
  async function load(names: string[]) {
    for (const name of names) {
      if (name in remotes) continue;
      try {
        remotes[name] = await api.spaceRemote(name);
      } catch {
        remotes[name] = null;
      }
    }
  }

  /** Test: `git ls-remote`, then a toast either way. */
  async function testRemote(name: string) {
    const url = (remotes[name] ?? "").trim();
    if (!url) {
      report(`${name} has no remote URL to test`);
      return;
    }
    try {
      await api.testSpaceRemote(name, url);
      notice("Remote reachable");
    } catch (e) {
      report(message(e));
    }
  }

  /** Set: writes the URL typed in the row's field. */
  async function setRemote(name: string) {
    const url = (remotes[name] ?? "").trim();
    if (!url) {
      report(`${name} has no remote URL to set`);
      return;
    }
    try {
      await api.setSpaceRemote(name, url);
      remotes[name] = url;
      notice(`Remote set for ${name}`);
    } catch (e) {
      report(message(e));
    }
  }

  /** Sync now: pull (fast-forward only) then push, and say what moved. */
  async function syncNow(name: string) {
    try {
      const out = await api.sync(name);
      notice(syncText(out));
    } catch (e) {
      report(message(e));
    }
  }

  /** My server: sets it up, uploads the Space, and keeps it synced. */
  async function setUpServer(name: string, login: ServerLogin, openWeb: boolean) {
    await api.uploadToServer(name, login, openWeb);
    serverFor = null;
    onautosync(name);
    notice(`${name} is on your server, and syncs by itself from now on`);
    remotes[name] = await api.spaceRemote(name);
  }

  /** Clone: the folder picked with the system dialog. */
  async function pickFolder() {
    try {
      const picked = await api.pickFolder("Choose the folder to clone into");
      if (picked) cloneFolder = picked;
    } catch (e) {
      report(message(e));
    }
  }

  /** Clone: into the folder, as the Space named, then say so. */
  async function clone() {
    const name = cloneName.trim();
    const url = cloneUrl.trim();
    if (!name || !url || !cloneFolder) {
      report("A Space name, a remote URL and a folder are all needed");
      return;
    }
    try {
      onspaces(await api.cloneSpace(name, cloneFolder, url));
      notice(`Cloned ${name} from the remote`);
      cloneName = "";
      cloneUrl = "";
      cloneFolder = "";
    } catch (e) {
      report(message(e));
    }
  }
</script>

{#each spaces as space (space.name)}
  <SettingRow
    label={`Sync ${space.name}`}
    help="The remote this Space syncs with: its URL, Test to see it answer, Set to save it, Sync now to pull and push."
    for={`remote-${space.name}`}
  >
    <input
      id={`remote-${space.name}`}
      class="field w-64"
      type="text"
      spellcheck="false"
      placeholder="ssh://… or https://…"
      aria-label={`Remote URL for ${space.name}`}
      value={remotes[space.name] ?? ""}
      oninput={(e) => (remotes[space.name] = e.currentTarget.value)}
    />
    <button class="btn btn-secondary btn-sm" type="button" onclick={() => void testRemote(space.name)}>Test</button>
    <button class="btn btn-secondary btn-sm" type="button" onclick={() => void setRemote(space.name)}>Set</button>
    <button class="btn btn-secondary btn-sm" type="button" disabled={!remotes[space.name]} onclick={() => void syncNow(space.name)}
      >Sync now</button
    >
    <button
      class="btn btn-secondary btn-sm"
      type="button"
      title="Sync through a server of your own: slate sets it up"
      aria-expanded={serverFor === space.name}
      onclick={() => (serverFor = serverFor === space.name ? null : space.name)}>My server…</button
    >
  </SettingRow>
  {#if serverFor === space.name}
    <div class="border-b border-chrome-border px-4 py-3">
      <OwnServer
        space={space.name}
        does="upload"
        run={(login, { openWeb }) => setUpServer(space.name, login, openWeb)}
        {report}
        oncancel={() => (serverFor = null)}
      />
    </div>
  {/if}
{/each}
<SettingRow
  label="Clone a Space from a remote"
  help="Clone a remote into a folder, then add it as a Space of its own."
  for="clone-space-url"
>
  <input
    id="clone-space-name"
    class="field w-32"
    type="text"
    spellcheck="false"
    placeholder="name"
    aria-label="New Space name"
    bind:value={cloneName}
  />
  <input
    id="clone-space-url"
    class="field w-56"
    type="text"
    spellcheck="false"
    placeholder="ssh://… or https://…"
    aria-label="Remote URL to clone"
    bind:value={cloneUrl}
  />
  <button class="btn btn-secondary btn-sm" type="button" onclick={() => void pickFolder()}>Choose folder…</button>
  {#if cloneFolder}
    <span class="max-w-40 truncate text-xs text-chrome-muted" title={cloneFolder}>{cloneFolder}</span>
  {/if}
  <button class="btn btn-primary btn-sm" type="button" onclick={() => void clone()}>Clone</button>
</SettingRow>

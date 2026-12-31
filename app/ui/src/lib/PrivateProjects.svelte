<script lang="ts">
  // Settings → Spaces → Private projects: the window's Space's projects,
  // each with a switch that keeps it on this computer (slate-core's
  // `history/private.rs`). What a switch means for the other computers and
  // the server is said, and confirmed, before anything changes.
  import { untrack } from "svelte";
  import { api, type ProjectPrivacy } from "./api";
  import { message } from "./pageSession.svelte";
  import SettingRow from "./SettingRow.svelte";

  interface Props {
    space: string;
    report: (error: string) => void;
    notice?: (text: string) => void;
    /** A project was made private or shared: the sidebar shows it. */
    onchange?: () => void;
  }

  let { space, report, notice = () => {}, onchange = () => {} }: Props = $props();

  let projects = $state<ProjectPrivacy[]>([]);
  /** The project whose switch waits to be confirmed. */
  let asked = $state<ProjectPrivacy | null>(null);
  let working = $state(false);

  $effect(() => {
    const name = space;
    untrack(() => void load(name));
  });

  async function load(name: string) {
    try {
      projects = await api.projectPrivacy(name);
    } catch (e) {
      report(message(e));
    }
  }

  async function change({ name, private: was }: ProjectPrivacy) {
    working = true;
    try {
      projects = await api.setProjectPrivate(space, name, !was);
      asked = null;
      notice(was ? `${name} is shared again` : `${name} stays on this computer`);
      onchange();
    } catch (e) {
      report(message(e));
    }
    working = false;
  }
</script>

{#each projects as project (project.name)}
  <SettingRow
    label={project.name}
    help={project.private ? "Private: only on this computer, with a history of its own." : "Goes wherever this Space syncs."}
    for={`private-${project.name}`}
  >
    <input
      id={`private-${project.name}`}
      class="toggle"
      type="checkbox"
      disabled={working}
      checked={project.private}
      onclick={(e) => {
        // The switch moves once it is done.
        e.preventDefault();
        asked = project;
      }}
    />
  </SettingRow>
  {#if asked?.name === project.name}
    <div role="group" aria-label={`Confirm ${project.name}`} class="space-y-2 border-b border-chrome-border px-4 py-3 text-[13px]">
      {#if project.private}
        <p>Share {project.name} again? Everything in it goes with the next sync, as it is now. Its private history stays here.</p>
      {:else if project.synced}
        <p>
          {project.name} has been synced already. From now on it stays on this computer, and <strong>your other computers' copies are removed</strong>
          at their next sync. What was synced before stays in the server's history.
        </p>
      {:else}
        <p>Keep {project.name} on this computer only? It isn't backed up by syncing any more, so mind this computer's own backups.</p>
      {/if}
      <div class="flex gap-2">
        <button class="btn btn-primary btn-sm" type="button" disabled={working} onclick={() => void change(project)}>
          {project.private ? "Share it" : "Make it private"}
        </button>
        <button class="btn btn-quiet btn-sm" type="button" disabled={working} onclick={() => (asked = null)}>Cancel</button>
      </div>
    </div>
  {/if}
{:else}
  <p class="px-4 py-2.5 text-xs text-chrome-muted">No projects in {space} yet.</p>
{/each}

<script lang="ts">
  // Settings → Updates: the slate that is running with Check for updates, a
  // newer one with its button and what's new, and whether slate looks for
  // one by itself (`[updates] check`).
  import SettingRow from "./SettingRow.svelte";
  import type { Updates } from "./updates.svelte";

  interface Props {
    updates: Updates;
    /** slate looks by itself. */
    check: boolean;
    label: string;
    help: string;
    oncheck: (on: boolean) => void;
  }

  let { updates, check, label, help, oncheck }: Props = $props();

  const view = $derived(updates.view);
</script>

{#if view}
  <SettingRow label={`slate ${view.current}`} help={view.how}>
    <button class="btn btn-secondary" disabled={updates.busy !== null} onclick={() => void updates.check()}>
      {updates.busy === "checking" ? "Checking…" : "Check for updates"}
    </button>
  </SettingRow>
  {#if view.newer}
    <SettingRow
      label={`slate ${view.newer} is ${view.installs ? "ready" : "out"}`}
      help={view.installs ? "Your Pages are saved first, and slate comes back with the same windows." : "Its page has the downloads."}
    >
      <button class="btn btn-quiet" onclick={() => updates.whatsNew()}>What's new</button>
      {#if view.installs}
        <button class="btn btn-primary" disabled={updates.busy !== null} onclick={() => void updates.install()}>
          {updates.busy === "installing" ? "Updating…" : "Restart to update"}
        </button>
      {:else}
        <button class="btn btn-primary" onclick={() => updates.whatsNew()}>Download</button>
      {/if}
    </SettingRow>
  {/if}
{/if}
<SettingRow {label} {help} for="setting-update-check">
  <input id="setting-update-check" class="toggle" type="checkbox" checked={check} onchange={(e) => oncheck(e.currentTarget.checked)} />
</SettingRow>

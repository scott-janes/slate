<script lang="ts">
  // Settings → Search's semantic search switch. Off by default; turning it
  // on downloads the model once (its size shown up front, its progress
  // while it comes) and only then is it on. Turning it off keeps the model.
  // Talks to the app itself (`semantic_status`, `enable_semantic`,
  // `disable_semantic`, `semantic-progress`): `[semantic]` isn't saved with
  // the other settings.
  import { onMount } from "svelte";
  import { api, type SemanticStatus } from "./api";
  import { message } from "./pageSession.svelte";
  import SettingRow from "./SettingRow.svelte";
  import { words } from "./platform";

  interface Props {
    label: string;
    help: string;
  }

  let { label, help }: Props = $props();

  let status = $state<SemanticStatus | null>(null);
  let busy = $state(false);
  let progress = $state<[number, number] | null>(null);
  let error = $state<string | null>(null);

  onMount(() => {
    void api.semanticStatus().then(
      (s) => (status = s),
      (e) => (error = message(e)),
    );
    let unlisten: Promise<(() => void) | null>;
    try {
      unlisten = api
        .onSemanticProgress((got, of) => {
          if (busy) progress = [got, of];
        })
        .catch(() => null);
    } catch {
      // No window to listen on (not in the app): no progress shown.
      unlisten = Promise.resolve(null);
    }
    return () =>
      void unlisten
        .then((stop) => stop?.())
        // Already gone with the window.
        .catch(() => {});
  });

  const mb = (bytes: number) => `${Math.round(bytes / 1_000_000)} MB`;

  /** Turns it on or off as `box` now says; `box` shows the outcome after. */
  async function turn(box: HTMLInputElement) {
    const on = box.checked;
    busy = true;
    error = null;
    try {
      status = on ? await api.enableSemantic() : await api.disableSemantic();
    } catch (e) {
      error = message(e);
    } finally {
      busy = false;
      progress = null;
      box.checked = status?.enabled ?? false;
    }
  }
</script>

<SettingRow {label} help={`${help} Model: ${status?.model ?? "all-MiniLM-L6-v2"}, ${mb(status?.bytes ?? 91_102_036)}.`} for="setting-semantic">
  {#if busy}
    {#if progress}
      <progress class="w-28" aria-label="Model download" max={progress[1]} value={progress[0]}></progress>
      <span class="text-xs text-chrome-muted tabular-nums">{mb(progress[0])} of {mb(progress[1])}</span>
    {:else}
      <span class="text-xs text-chrome-muted">{status?.downloaded ? "Loading…" : "Downloading…"}</span>
    {/if}
  {/if}
  <input
    id="setting-semantic"
    class="toggle"
    type="checkbox"
    checked={status?.enabled ?? false}
    disabled={busy || !status}
    onchange={(e) => void turn(e.currentTarget)}
  />
</SettingRow>
{#if status}
  <p class="px-4 py-2 text-xs text-chrome-muted">
    {#if status.downloaded}
      Downloaded to {status.folder}. It runs on this {words().computer}: your Pages never leave it.
    {:else}
      Not downloaded yet: turning semantic search on downloads it once ({mb(status.bytes)}) into {status.folder}.
    {/if}
  </p>
{/if}
{#if error}<p role="alert" class="px-4 py-2 text-sm text-chrome-danger">{error}</p>{/if}

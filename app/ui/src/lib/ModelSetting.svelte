<script lang="ts">
  // Settings → Search's embedding model picker: the six models of slate's
  // catalog (`semantic_model_list`), chosen by saving `[semantic] model`
  // (`onchange`, with the other settings — a change re-embeds every Page
  // the next time the index opens). A model that isn't downloaded yet gets
  // a Download (`semantic_model_download`, the same `semantic-progress`
  // events turning semantic search on uses); a downloaded one gets Delete
  // (`semantic_model_delete`), which refuses the active model — that error
  // is a toast. Nothing here leaves the machine.
  import { onMount } from "svelte";
  import { api, SEMANTIC_PROGRESS_EVENT, type SemanticModelRow } from "./api";
  import { message } from "./pageSession.svelte";
  import SettingRow from "./SettingRow.svelte";
  import { words } from "./platform";

  interface Props {
    label: string;
    help: string;
    /** `[semantic] model` as saved now (empty: the default model). */
    model: string;
    /** Saves the chosen model with the other settings. */
    onchange: (model: string) => void;
    /** Shows a notice as a toast. */
    notice?: (text: string) => void;
  }

  let { label, help, model, onchange, notice = () => {} }: Props = $props();

  const DEFAULT = "all-MiniLM-L6-v2";

  let rows = $state<SemanticModelRow[]>([]);
  let busy = $state(false);
  let progress = $state<[number, number] | null>(null);
  let confirming = $state(false);

  /** The saved id, as the list names it. */
  const selected = () => model || DEFAULT;
  const row = $derived(rows.find((r) => r.id === selected()));

  onMount(() => {
    void refresh();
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

  async function refresh() {
    rows = await api.semanticModelList().catch(() => []);
  }

  /** Saves the picked model; picking ends a Delete confirmation. */
  function pick(id: string) {
    confirming = false;
    onchange(id);
  }

  async function download() {
    busy = true;
    progress = null;
    try {
      await api.semanticModelDownload(selected());
      await refresh();
    } catch (e) {
      notice(message(e));
    } finally {
      busy = false;
      progress = null;
    }
  }

  /** Deletes the picked model; the first click asks, the second does it. */
  async function del() {
    if (!confirming) {
      confirming = true;
      return;
    }
    try {
      await api.semanticModelDelete(selected());
      confirming = false;
      await refresh();
    } catch (e) {
      confirming = false;
      notice(message(e));
    }
  }

  const mb = (bytes: number) =>
    bytes >= 1_000_000_000 ? `${(bytes / 1_000_000_000).toFixed(2)} GB` : `${Math.round(bytes / 1_000_000)} MB`;
</script>

<SettingRow {label} help={help} for="setting-embed-model">
  {#if busy && progress}
    <progress class="w-28" aria-label="Model download" max={progress[1]} value={progress[0]}></progress>
    <span class="text-xs text-chrome-muted tabular-nums">{mb(progress[0])} of {mb(progress[1])}</span>
  {/if}
  <select
    id="setting-embed-model"
    class="field min-w-48"
    aria-label={label}
    value={selected()}
    disabled={busy}
    onchange={(e) => pick(e.currentTarget.value)}
  >
    {#each rows as r (r.id)}
      <option value={r.id}
        >{r.label}{r.downloaded ? " ✓" : ""}{r.active ? " · active" : ""}</option
      >
    {/each}
  </select>
  {#if row && !busy}
    {#if !row.downloaded}
      <button class="btn btn-secondary btn-sm" onclick={() => void download()}>Download</button>
    {:else}
      <button
        class="btn btn-secondary btn-sm"
        disabled={row.active}
        title={row.active ? "The model in use: pick another model to delete this one." : undefined}
        onclick={() => void del()}
      >
        {confirming ? "Delete?" : "Delete"}
      </button>
    {/if}
  {/if}
</SettingRow>
{#if row}
  <p class="px-4 py-2 text-xs text-chrome-muted">
    {#if row.downloaded}
      {mb(row.bytes)} in {selected()} (≈{row.dims} dimensions). Switching re-embeds every Page the
      next time the index opens — automatic, nothing to run.
    {:else}
      Not in the cache yet: {mb(row.bytes)}. Downloads run once, into slate's cache.
    {/if}
    Models run on this {words().computer}: your Pages never leave it. Sizes are approximate downloads.
  </p>
{/if}

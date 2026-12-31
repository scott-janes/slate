<script lang="ts">
  // One row of Settings: a label and a line of help text on the left, its
  // controls on the right (`children`), or below when they are too wide to
  // leave the text room. `note` is a line under both, at the row's full
  // width. `for` names the control's id, so the label is the control's name.
  import type { Snippet } from "svelte";

  interface Props {
    label: string;
    help: string;
    for?: string;
    /** A line under the text and the controls (`noteid`: its test id). */
    note?: string | null;
    noteid?: string;
    children: Snippet;
  }

  let { label, help, for: control, note, noteid, children }: Props = $props();
</script>

<div class="setting-row" data-setting={label}>
  <div class="setting-text">
    {#if control}
      <label for={control} class="block text-[13px] font-medium">{label}</label>
    {:else}
      <span class="block text-[13px] font-medium">{label}</span>
    {/if}
    <p class="text-xs text-chrome-muted">{help}</p>
  </div>
  <div class="setting-control">{@render children()}</div>
  {#if note}<p class="setting-note" data-testid={noteid}>{note}</p>{/if}
</div>

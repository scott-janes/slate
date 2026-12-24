<script lang="ts">
  // One row of Settings: a label and a line of help text on the left, one
  // control on the right (`children`). `for` names the control's id, so the
  // label is the control's name.
  import type { Snippet } from "svelte";

  interface Props {
    label: string;
    help: string;
    for?: string;
    children: Snippet;
  }

  let { label, help, for: control, children }: Props = $props();
</script>

<div class="flex min-h-[52px] items-center gap-6 border-b border-chrome-border px-4 py-2.5 last:border-b-0" data-setting={label}>
  <div class="min-w-0 flex-1">
    {#if control}
      <label for={control} class="block text-[13px] font-medium">{label}</label>
    {:else}
      <span class="block text-[13px] font-medium">{label}</span>
    {/if}
    <p class="text-xs text-chrome-muted">{help}</p>
  </div>
  <div class="flex shrink-0 items-center gap-2">{@render children()}</div>
</div>

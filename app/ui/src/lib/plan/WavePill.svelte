<script lang="ts">
  // A ticket's wave as a small read-only pill (`waves.ts` words it): W1,
  // or a tinted `no wave` whose tooltip says why. On an expanded plan
  // card's rows, the stack view and a ticket's WRITE header.
  import type { WaveChip } from "./waves";

  let { chip, testid = "wave", small = true }: { chip: WaveChip | null; testid?: string; small?: boolean } = $props();
</script>

{#if chip}
  <span
    class={["pill shrink-0", small && "h-4 px-1 text-[10px]", chip.issue && "pill-tinted"]}
    style:--pill="var(--chips-blocked)"
    data-testid={testid}
    title={chip.tip}>{chip.label}</span
  >
{/if}

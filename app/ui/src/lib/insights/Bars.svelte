<script lang="ts">
  // A small vertical bar chart in inline SVG, drawn at the width it is
  // given (measured; 600 until then) so its text stays crisp. Values above
  // the bars and labels under them when there is room; an empty bar is a
  // 2px baseline. Its text equivalent is `label` (aria-label and <title>).
  export interface Bar {
    /** Under the bar (left out when the bars are too narrow). */
    label: string;
    /** Null: no value (drawn as the baseline, no number). */
    value: number | null;
    /** Shown above the bar; the value when left out. */
    text?: string;
    /** Drawn in the highlight colour (today, this week). */
    highlight?: boolean;
  }

  interface Props {
    bars: Bar[];
    /** The chart's text equivalent. */
    label: string;
    height?: number;
    /** Past bars in a dim colour, the highlighted one in full. */
    dim?: boolean;
  }

  let { bars, label, height = 150, dim = false }: Props = $props();

  let measured = $state(0);
  const width = $derived(measured || 600);
  const max = $derived(Math.max(1, ...bars.map((b) => b.value ?? 0)));
  const slot = $derived(width / Math.max(1, bars.length));
  const barWidth = $derived(Math.min(40, slot * 0.78));
  /** Every label when the bars are wide enough, else every seventh. */
  const every = $derived(slot >= 18 ? 1 : 7);
  const showValues = $derived(slot >= 16);
  const top = 16;
  const bottom = 18;
  const plot = $derived(height - top - bottom);

  const fill = (b: Bar) =>
    b.highlight ? "var(--chips-done)" : dim ? "color-mix(in srgb, var(--modes-insights) 28%, transparent)" : "var(--modes-insights)";
</script>

<div class="w-full" bind:clientWidth={measured}>
  <svg {width} {height} viewBox="0 0 {width} {height}" role="img" aria-label={label}>
    <title>{label}</title>
    {#each bars as b, i (i)}
      {const x = $derived(i * slot + (slot - barWidth) / 2)}
      {const h = $derived(b.value ? Math.max(2, (b.value / max) * plot) : 0)}
      {#if h > 0}
        <rect {x} y={top + plot - h} width={barWidth} height={h} rx="2" fill={fill(b)} data-bar={i} />
      {:else}
        <rect {x} y={top + plot - 2} width={barWidth} height="2" fill="var(--chrome-border)" data-bar={i} />
      {/if}
      {#if showValues && b.value !== null}
        <text x={x + barWidth / 2} y={top + plot - h - 4} text-anchor="middle" class="value">{b.text ?? b.value}</text>
      {/if}
      {#if i % every === 0 || i === bars.length - 1}
        <text x={x + barWidth / 2} y={height - 4} text-anchor="middle" class="label">{b.label}</text>
      {/if}
    {/each}
  </svg>
</div>

<style>
  svg {
    display: block;
    overflow: visible;
  }
  .value {
    fill: var(--chrome-fg);
    font-family: var(--font-mono, ui-monospace, monospace);
    font-size: 10px;
  }
  .label {
    fill: var(--chrome-muted);
    font-family: var(--font-mono, ui-monospace, monospace);
    font-size: 9px;
  }
</style>

<script lang="ts">
  // A one-line question in a small float (a new Page's title, a new
  // template's name): <cr> answers, <esc> closes.
  interface Props {
    title: string;
    label: string;
    /** Under the field: where the answer goes. */
    hint?: string;
    /** The answer to start from (a Page's path to move). */
    initial?: string;
    onsubmit: (value: string) => void;
    onclose: () => void;
  }

  let { title, label, hint, initial = "", onsubmit, onclose }: Props = $props();
  let value = $state("");

  function keydown(e: KeyboardEvent) {
    if (e.key === "Escape") onclose();
    else if (e.key === "Enter" && value.trim()) onsubmit(value.trim());
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  function autofocus(node: HTMLInputElement) {
    value = initial;
    node.focus();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  role="dialog"
  aria-modal="true"
  aria-label={title}
  tabindex="-1"
  class="scrim z-30 flex items-start justify-center pt-[18vh]"
  onkeydown={keydown}
>
  <div class="dialog w-[480px] p-4">
    <h2 class="pane-title mb-3">{title}</h2>
    <input
      class="field w-full"
      type="text"
      aria-label={label}
      placeholder={label}
      bind:value
      {@attach autofocus}
    />
    <p class="mt-3 flex items-center gap-4 text-[11px] text-chrome-muted">
      {#if hint}<span class="mr-auto">{hint}</span>{/if}
      <span class="inline-flex items-center gap-1.5"><kbd>&lt;cr&gt;</kbd> make</span>
      <span class="inline-flex items-center gap-1.5"><kbd>&lt;esc&gt;</kbd> close</span>
    </p>
  </div>
</div>

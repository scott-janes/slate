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
  class="fixed inset-0 z-30 flex items-start justify-center bg-black/40 pt-32"
  onkeydown={keydown}
>
  <div class="relative w-[32rem] rounded-md border border-chrome-border bg-chrome-sidebar px-3 pb-2 pt-4 shadow-2xl">
    <span class="absolute -top-2.5 left-3 bg-chrome-sidebar px-1 text-xs font-semibold text-chrome-accent">{title}</span>
    <input
      class="w-full bg-transparent outline-none"
      type="text"
      aria-label={label}
      placeholder={label}
      bind:value
      {@attach autofocus}
    />
    {#if hint}<p class="mt-1 text-xs text-chrome-muted">{hint} · <kbd>&lt;cr&gt;</kbd> make · <kbd>&lt;esc&gt;</kbd> close</p>{/if}
  </div>
</div>

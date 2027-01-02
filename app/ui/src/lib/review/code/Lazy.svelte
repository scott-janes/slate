<script lang="ts">
  // Draws its content once it comes near the screen (or `now`): until then
  // it is an empty box as high as the content will be, so a big change
  // opens at once and nothing moves while scrolling. Once drawn it stays.
  import type { Snippet } from "svelte";
  import type { Attachment } from "svelte/attachments";

  interface Props {
    /** The content's height (px). */
    height: number;
    /** Draw it wherever it is (the hunk in hand is in it). */
    now?: boolean;
    children: Snippet;
  }
  let { height, now = false, children }: Props = $props();

  let near = $state(typeof IntersectionObserver === "undefined");
  const drawn = $derived(near || now);

  const watch: Attachment<HTMLElement> = (box) => {
    const observer = new IntersectionObserver(
      (seen) => {
        if (seen.some((s) => s.isIntersecting)) near = true;
      },
      { rootMargin: "800px 0px" },
    );
    observer.observe(box);
    return () => observer.disconnect();
  };
</script>

{#if drawn}
  {@render children()}
{:else}
  <div style:height="{height}px" {@attach watch}></div>
{/if}

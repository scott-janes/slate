<script lang="ts">
  // Small line icons for the sidebar's rail (16px, currentColor).
  interface Props {
    name: "files" | "buffers" | "git" | "pins" | "links" | "similar" | "plans" | "grill" | "tickets" | "agents" | "lists" | "done" | "changed" | "history" | "dashboards" | "settings";
  }

  let { name }: Props = $props();
</script>

<svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  {#if name === "files"}
    <path d="M4 1.5h5l3 3v10H4z" /><path d="M9 1.5v3h3" />
  {:else if name === "buffers"}
    <path d="M3 4h10M3 8h10M3 12h10" />
  {:else if name === "git"}
    <circle cx="5" cy="3.5" r="1.5" /><circle cx="5" cy="12.5" r="1.5" /><circle cx="11" cy="6" r="1.5" /><path d="M5 5v6M11 7.5c0 2-3 2-5.5 3.5" />
  {:else if name === "pins"}
    <path d="M6 1.5h4M7 1.5v4L4.5 8h7L9 5.5v-4M8 8v6.5" />
  {:else if name === "links"}
    <path d="M6.5 9.5l3-3M7 4.5l1.2-1.2a2.5 2.5 0 0 1 3.5 3.5L10.5 8M9 11.5l-1.2 1.2a2.5 2.5 0 0 1-3.5-3.5L5.5 8" />
  {:else if name === "similar"}
    <circle cx="6" cy="8" r="4" /><circle cx="10" cy="8" r="4" />
  {:else if name === "plans"}
    <path d="M2.5 3.5h11v9h-11z" /><path d="M6 3.5v9M10 3.5v9" />
  {:else if name === "grill"}
    <path d="M8 1.5c2 2.5 4 4 4 7a4 4 0 0 1-8 0c0-1.5.8-2.5 1.5-3.2.2 1.2.8 1.8 1.5 2C6.5 5.5 7 3.5 8 1.5z" />
  {:else if name === "lists"}
    <path d="M6 4h7.5M6 8h7.5M6 12h7.5" /><path d="M2.5 3.5h1v1h-1zM2.5 7.5h1v1h-1zM2.5 11.5h1v1h-1z" />
  {:else if name === "done"}
    <path d="M2.5 2.5h11v11h-11z" /><path d="M5 8.2l2 2 4-4.4" />
  {:else if name === "changed"}
    <path d="M4 1.5h5l3 3v10H4z" /><path d="M8 6v4M6 8h4M6 12h4" />
  {:else if name === "history"}
    <circle cx="8" cy="8" r="6.5" /><path d="M8 4.5V8l2.5 1.5" />
  {:else if name === "dashboards"}
    <path d="M2.5 2.5h4.5v4.5H2.5zM9 2.5h4.5v4.5H9zM2.5 9h4.5v4.5H2.5zM9 9h4.5v4.5H9z" />
  {:else if name === "agents"}
    <circle cx="8" cy="5.5" r="2.5" /><path d="M3 14c.5-2.8 2.5-4.5 5-4.5s4.5 1.7 5 4.5" /><path d="M12.5 2.5l1 1M3.5 2.5l-1 1" />
  {:else if name === "tickets"}
    <path d="M3 8.5l3 3 7-7" />
  {:else}
    <circle cx="8" cy="8" r="2.2" /><path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4" />
  {/if}
</svg>

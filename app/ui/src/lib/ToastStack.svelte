<script lang="ts">
  // The stack of toasts (see `toasts.svelte.ts`): bottom right, above the
  // status bar, newest nearest it. They float, so nothing under them moves.
  import type { Toasts } from "./toasts.svelte";

  let { toasts }: { toasts: Toasts } = $props();
</script>

<div class="toast-stack" aria-label="Notifications">
  {#each toasts.list as t (t.id)}
    <div
      role={t.kind === "error" ? "alert" : "status"}
      aria-label={t.kind === "error" ? undefined : "Notice"}
      class="toast toast-{t.kind}"
      data-toast={t.kind}
      onpointerenter={() => toasts.hold(t.id, true)}
      onpointerleave={() => toasts.hold(t.id, false)}
      onfocusin={() => toasts.hold(t.id, true)}
      onfocusout={() => toasts.hold(t.id, false)}
    >
      <span class="toast-dot" aria-hidden="true"></span>
      <span class="min-w-0 flex-1 break-words">{t.text}</span>
      {#if t.more}
        <button class="btn btn-quiet btn-sm" onclick={() => t.more?.run()}>{t.more.label}</button>
      {/if}
      {#if t.action}
        <button
          class="btn btn-secondary btn-sm"
          onclick={() => {
            t.action?.run();
            toasts.dismiss(t.id);
          }}>{t.action.label}</button
        >
      {/if}
      <button class="btn btn-quiet btn-sm" aria-label="Dismiss" onclick={() => toasts.dismiss(t.id)}>×</button>
    </div>
  {/each}
</div>

<style>
  .toast-stack {
    position: fixed;
    right: 16px;
    bottom: 40px;
    z-index: 30;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 8px;
    max-width: min(480px, 80vw);
    pointer-events: none;
  }
  .toast {
    pointer-events: auto;
    border-left: 3px solid var(--chrome-accent);
    min-width: 240px;
  }
  .toast-error {
    border-left-color: var(--chrome-danger);
  }
  .toast-dot {
    width: 8px;
    height: 8px;
    flex: none;
    border-radius: 50%;
    background: var(--chrome-accent);
  }
  .toast-error .toast-dot {
    background: var(--chrome-danger);
  }
</style>

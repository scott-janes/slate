<script lang="ts">
  import { SPEC_KEYS } from "./viewKeys";
  import { dispatchKey } from "../keymap";
  // A spec in Awaiting you, opened from the Board (Enter on its card): it
  // fills BOARD's main area with the spec as it reads, and its one action,
  // Approve (`a`), which sets `status: todo` and `stage: ready` through slate-core
  // (`approve_spec`) and goes back to the Board. `e` opens it in WRITE to
  // change it instead; <esc> goes back.
  import { onMount, tick } from "svelte";
  import { api, type Card } from "../api";
  import { message } from "../pageSession.svelte";
  import { renderMarkdown } from "../markdown";
  import FileTextIcon from "@lucide/svelte/icons/file-text";

  interface Props {
    space: string;
    pages: readonly string[];
    /** The spec's Page card. */
    card: Card;
    /** Back to the Board; `notice` says what happened. */
    onclose: (notice?: string) => void;
    /** Opens the spec in WRITE. */
    onedit: () => void;
    report: (error: string | null) => void;
    coreEdit: <T>(paths: string[], run: () => Promise<T>) => Promise<T | undefined>;
  }

  let { space, pages, card, onclose, onedit, report, coreEdit }: Props = $props();

  let text = $state<string | null>(null);
  let host = $state<HTMLElement>();
  let busy = $state(false);

  /** The body without its frontmatter. */
  const body = $derived(text?.replace(/^---\n[\s\S]*?\n---\n/, "") ?? "");

  onMount(async () => {
    try {
      text = await api.readPage(space, card.path);
    } catch (e) {
      report(message(e));
      onclose();
      return;
    }
    await tick();
    host?.focus();
  });

  async function approve() {
    if (busy) return;
    busy = true;
    try {
      const after = await coreEdit([card.path], () => api.approveSpec(space, card.path));
      if (after) {
        report(null);
        onclose(`Approved ${card.title}: it is ready`);
      }
    } catch (e) {
      report(message(e));
    } finally {
      busy = false;
    }
  }

  /** A key while the view has focus; true if taken. */
  export function key(e: KeyboardEvent): boolean {
    return dispatchKey(SPEC_KEYS, { approve: () => void approve(), edit: () => onedit(), back: () => onclose() }, e);
  }
</script>

<section aria-label="Approve spec" tabindex="-1" class="flex min-h-0 flex-1 flex-col focus:outline-none" bind:this={host}>
  <header class="flex h-12 shrink-0 items-center gap-3 border-b border-chrome-border px-5">
    <FileTextIcon size={14} strokeWidth={1.5} class="text-chrome-muted" aria-hidden="true" />
    <span class="truncate text-[13px] font-semibold">{card.title}</span>
    <span class="text-xs text-chrome-muted">{card.page?.stage ?? ""}</span>
    <button type="button" class="btn btn-quiet btn-sm ml-auto" onclick={() => onclose()}>Back to the Board <kbd>&lt;esc&gt;</kbd></button>
  </header>
  <div class="min-h-0 flex-1 overflow-y-auto px-16 py-10">
    <div class="preview max-w-[720px]" data-testid="spec-text">
      <!-- eslint-disable-next-line svelte/no-at-html-tags -->
      {@html renderMarkdown(body, pages)}
    </div>
  </div>
  <footer class="flex shrink-0 items-center gap-2 border-t border-chrome-border px-5 py-3">
    <button class="btn btn-primary" disabled={busy || text === null} onclick={() => void approve()}>
      Approve spec <kbd aria-hidden="true">a</kbd>
    </button>
    <button class="btn btn-quiet" onclick={onedit}>Edit in WRITE <kbd aria-hidden="true">e</kbd></button>
    <span class="ml-auto text-xs text-chrome-muted">Approving sets <code>status: todo</code> and <code>stage: ready</code>: the spec moves to To do</span>
  </footer>
</section>

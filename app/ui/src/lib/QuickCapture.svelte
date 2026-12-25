<script lang="ts" module>
  /** The kind the float opens on: the one saved last. */
  let lastKind: Capture["kind"] = "note";
</script>

<script lang="ts">
  // Quick capture (⌘⇧Space, from any app): one line into the default
  // Space, as a todo on its todo.md or a needs-triage note in its Inbox.
  // `Tab` switches Todo / Note, <cr> saves, <esc> cancels; it says where
  // the line will be saved before it is.
  import { api, type Capture, type CaptureTarget } from "./api";
  import { latest } from "./latest";
  import { message } from "./pageSession.svelte";

  interface Props {
    /** This window's Space: the target's Space is named when it is another. */
    space: string | null;
    onsaved: (target: CaptureTarget, kind: Capture["kind"]) => void;
    onclose: () => void;
  }

  let { space, onsaved, onclose }: Props = $props();
  let kind = $state<Capture["kind"]>(lastKind);
  let text = $state("");
  let target = $state<CaptureTarget | null>(null);
  let problem = $state<string | null>(null);
  let saving = $state(false);
  const reads = latest();

  // Where it saves, read again as the text or kind changes.
  $effect(() => {
    const capture: Capture = { kind, text: text.trim() };
    const newest = reads.start();
    if (!capture.text) {
      target = null;
      return;
    }
    api.captureTarget(capture).then(
      (t) => {
        if (newest()) target = t;
      },
      () => {
        if (newest()) target = null;
      },
    );
  });

  const savesTo = $derived(target?.path ?? (kind === "todo" ? "todo.md" : "Inbox/…"));
  const otherSpace = $derived(target && target.space !== space ? target.space : null);

  function toggle() {
    kind = kind === "todo" ? "note" : "todo";
    problem = null;
  }

  async function save() {
    const capture: Capture = { kind, text: text.trim() };
    if (!capture.text || saving) return;
    saving = true;
    try {
      const saved = await api.capture(capture);
      lastKind = kind;
      onsaved(saved, kind);
    } catch (e) {
      problem = message(e);
    } finally {
      saving = false;
    }
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === "Escape") onclose();
    else if (e.key === "Tab" && !e.metaKey && !e.ctrlKey && !e.altKey) toggle();
    else if (e.key === "Enter" && !e.shiftKey) void save();
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  function autofocus(node: HTMLInputElement) {
    node.focus();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  role="dialog"
  aria-modal="true"
  aria-label="Quick capture"
  tabindex="-1"
  class="scrim z-40 flex items-center justify-center"
  onkeydown={keydown}
>
  <div class="dialog mb-[120px] flex w-[560px] flex-col overflow-hidden">
    <header class="flex h-12 items-center gap-3 border-b border-chrome-border px-4">
      <h2 class="text-[14px] font-semibold">Quick capture</h2>
      <div class="segmented ml-auto" role="group" aria-label="Todo or note">
        <button aria-pressed={kind === "todo"} tabindex="-1" onclick={() => (kind = "todo")}>
          <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true"><path d="M2.5 8.5l3.5 3.5 7.5-8" /></svg>
          Todo
        </button>
        <button aria-pressed={kind === "note"} tabindex="-1" onclick={() => (kind = "note")}>
          <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true"><path d="M2.5 2.5h11v8l-3 3h-8z" /><path d="M10.5 13.5v-3h3" /></svg>
          Note
        </button>
      </div>
    </header>

    <div class="flex flex-col gap-4 p-4">
      <label class="field capture-field flex items-center gap-2">
        <span class="font-mono text-chrome-muted" aria-hidden="true">&gt;</span>
        <input
          class="min-w-0 flex-1 bg-transparent text-[14px] outline-none"
          type="text"
          aria-label={kind === "todo" ? "Todo" : "Note"}
          placeholder={kind === "todo" ? "A todo for today" : "A thought, an idea, a plan to grill later"}
          bind:value={text}
          oninput={() => (problem = null)}
          {@attach autofocus}
        />
      </label>

      <dl class="grid grid-cols-[96px_1fr] items-center gap-x-4 gap-y-2 text-[13px]" aria-label="Where it saves">
        <dt class="text-chrome-muted">Saves to</dt>
        <dd class="font-mono" data-saves-to>
          {savesTo}{#if otherSpace}<span class="font-sans text-chrome-muted">{` in ${otherSpace}`}</span>{/if}
        </dd>
        {#if kind === "note"}
          <dt class="text-chrome-muted">Project</dt>
          <dd>None yet <span class="text-chrome-muted">· file it later with f or /sw:grill</span></dd>
          <dt class="text-chrome-muted">Todo instead</dt>
          <dd class="text-chrome-muted">appends <span class="font-mono text-chrome-fg">* [ ] …</span> to todo.md</dd>
        {:else}
          <dt class="text-chrome-muted">Note instead</dt>
          <dd class="text-chrome-muted">a <span class="text-chrome-fg">needs-triage</span> Page in the Inbox</dd>
        {/if}
      </dl>
      {#if problem}
        <p role="alert" class="text-[13px] text-chrome-danger">{problem}</p>
      {/if}
    </div>

    <footer class="flex items-center gap-2 border-t border-chrome-border px-4 py-3 text-[12px] text-chrome-muted">
      <kbd>&lt;tab&gt;</kbd><span>todo / note</span>
      <button class="btn btn-quiet ml-auto" onclick={onclose}>Cancel <kbd>&lt;esc&gt;</kbd></button>
      <button class="btn btn-primary" disabled={!text.trim() || saving} onclick={() => void save()}>
        {kind === "todo" ? "Save todo" : "Save note"} <kbd>&lt;cr&gt;</kbd>
      </button>
    </footer>
  </div>
</div>

<style>
  .capture-field {
    height: 40px;
  }
  .capture-field:focus-within {
    border-color: var(--chrome-accent);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--chrome-accent) 25%, transparent);
  }
  .segmented > button {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 28px;
    padding: 0 12px;
    font-size: var(--text-sm, 13px);
  }
</style>

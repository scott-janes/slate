<script lang="ts">
  import PlusIcon from "@lucide/svelte/icons/plus";
  import KindIcon from "./KindIcon.svelte";
  // "Move to project": the projects (the folders in `projects/`) to file a
  // plan into, filtered as you type, and "New project…" (`<C-n>`), which
  // asks for its name. j/k or <C-j>/<C-k> (and the arrows) move, <cr>
  // files, <esc> cancels. The move itself is the caller's (`onfile`):
  // slate-core moves the plan's folder to projects/<p>/plans/<name>/.
  import type { Project } from "./api";
  import { fuzzyMatch } from "./fuzzy";

  interface Props {
    /** The plan being filed (its plan.md, or an Inbox Page). */
    plan: string;
    /** Null while they are read. */
    projects: Project[] | null;
    onfile: (project: string) => void;
    onclose: () => void;
  }

  let { plan, projects, onfile, onclose }: Props = $props();

  let query = $state("");
  let at = $state(0);
  /** The new project's name while "New project…" asks for it. */
  let naming = $state<string | null>(null);

  const shown = $derived((projects ?? []).filter((p) => !query.trim() || fuzzyMatch(query.trim(), p.name) !== null));
  /** The rows: the projects that match, then New project… */
  const count = $derived(shown.length + 1);

  function newProject() {
    naming = query.trim();
  }

  function choose(i: number) {
    if (i >= shown.length) newProject();
    else onfile(shown[i].name);
  }

  function key(e: KeyboardEvent) {
    const down = e.key === "ArrowDown" || (e.ctrlKey && e.key === "j");
    const up = e.key === "ArrowUp" || (e.ctrlKey && e.key === "k");
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      onclose();
    } else if (down || up) {
      e.preventDefault();
      at = Math.max(0, Math.min(count - 1, at + (down ? 1 : -1)));
    } else if (e.ctrlKey && e.key === "n") {
      e.preventDefault();
      newProject();
    } else if (e.key === "Enter") {
      e.preventDefault();
      choose(at);
    }
  }

  function nameKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      naming = null;
    } else if (e.key === "Enter") {
      e.preventDefault();
      const name = naming?.trim() ?? "";
      if (name) onfile(name);
    }
  }

  const name = $derived(plan.endsWith("/plan.md") ? plan.slice(0, -"/plan.md".length) : plan);
</script>

<div class="scrim z-40 flex items-start justify-center pt-[18vh]" role="presentation" onclick={onclose}>
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    role="dialog"
    aria-modal="true"
    aria-label="Move to project"
    tabindex="-1"
    class="dialog w-[480px] overflow-hidden"
    onclick={(e) => e.stopPropagation()}
  >
    <header class="px-4 pt-4 pb-3">
      <h2 class="pane-title">Move to project</h2>
      <p class="mt-0.5 text-xs text-chrome-muted">
        Moves <span class="font-mono text-[11px] break-all text-chrome-fg">{name}</span> to
        <span class="font-mono text-[11px]">projects/&lt;project&gt;/plans/</span>, with <code class="font-mono text-[11px]">project:</code> set.
      </p>
    </header>
    {#if naming === null}
      <div class="px-4 pb-3">
        <input
          class="field w-full"
          placeholder="Filter projects"
          aria-label="Filter projects"
          bind:value={query}
          oninput={() => (at = 0)}
          onkeydown={key}
          {@attach (n) => n.focus()}
        />
      </div>
      <ul role="listbox" aria-label="Projects" class="max-h-72 overflow-y-auto border-t border-chrome-border p-1.5">
        {#if projects === null}
          <li class="px-4 py-2 text-xs text-chrome-muted">Reading projects…</li>
        {/if}
        {#each shown as p, i (p.name)}
          <li
            role="option"
            aria-selected={i === at}
            class="row h-8"
            onmousemove={() => (at = i)}
            onclick={() => choose(i)}
            onkeydown={() => {}}
          >
            <KindIcon kind="project" />
            <span class="flex-1 truncate">{p.name}</span>
            <span class="row-meta">{p.plans} {p.plans === 1 ? "plan" : "plans"}</span>
          </li>
        {/each}
        <li
          role="option"
          aria-selected={at === shown.length}
          class="row h-8"
          onmousemove={() => (at = shown.length)}
          onclick={newProject}
          onkeydown={() => {}}
        >
          <PlusIcon size={14} strokeWidth={1.5} aria-hidden="true" />
          <span class="flex-1">New project…</span>
          <kbd>&lt;c-n&gt;</kbd>
        </li>
      </ul>
    {:else}
      <label class="block px-4 pb-4">
        <span class="mb-1 block text-xs text-chrome-muted">New project: makes projects/&lt;name&gt;/</span>
        <input class="field w-full" aria-label="New project name" bind:value={naming} onkeydown={nameKey} {@attach (n) => n.focus()} />
      </label>
    {/if}
    <footer class="flex items-center justify-end gap-2 border-t border-chrome-border px-4 py-3">
      <button class="btn btn-quiet" onclick={onclose}>Cancel <kbd aria-hidden="true">&lt;esc&gt;</kbd></button>
      <button
        class="btn btn-primary"
        disabled={naming !== null ? !naming.trim() : false}
        onclick={() => (naming !== null ? naming.trim() && onfile(naming.trim()) : choose(at))}
      >
        Move <kbd aria-hidden="true">&lt;cr&gt;</kbd>
      </button>
    </footer>
  </div>
</div>

<script lang="ts">
  import PlusIcon from "@lucide/svelte/icons/plus";
  import KindIcon from "../KindIcon.svelte";
  // Run's project and repo picker: a run on a plan starts in its project's
  // repo, never the Space's folder, so a plan with no project (or a project
  // with no repo in `_config.md`) is asked for them first. Pick a project
  // (filtered as you type; "New project…" is <C-n>), then, when it has no
  // repo, give the repo's folder. <C-j>/<C-k> and the arrows move, <cr>
  // chooses, <esc> cancels (or goes back from the repo). The keys are
  // `RUN_PROJECT_KEYS`; every row and button runs the same function. The
  // write is slate-core's (`set_run_project`): the plan's `project:` and the
  // project's `_config.md` row; the run goes on after it (`onsaved`).
  import { api, type ProjectRepo, type RunPlace } from "../api";
  import { fuzzyMatch } from "../fuzzy";
  import { dispatchKey, type KeyHandlers, keyHints, keysOf } from "../keymap";
  import { message } from "../pageSession.svelte";
  import { RUN_PROJECT_KEYS, type RunProjectAction } from "./runProjectKeys";

  interface Props {
    space: string;
    /** The Page the run is for. */
    path: string;
    place: RunPlace;
    onsaved: (place: RunPlace) => void;
    onclose: () => void;
    report: (error: string) => void;
  }

  let { space, path, place, onsaved, onclose, report }: Props = $props();

  let query = $state("");
  let at = $state(0);
  /** The project picked, once it needs its repo; null while picking one. */
  // svelte-ignore state_referenced_locally
  let project = $state<string | null>(place.need === "repo" ? place.project : null);
  // svelte-ignore state_referenced_locally
  let repo = $state(place.projects.find((p) => p.name === place.project)?.repo ?? "");
  let saving = $state(false);

  const shown = $derived(place.projects.filter((p) => !query.trim() || fuzzyMatch(query.trim(), p.name) !== null));
  /** The rows: the projects that match, then New project… */
  const count = $derived(shown.length + 1);
  const planName = $derived(path.replace(/\/plan\.md$/, ""));

  async function save(name: string, folder: string | null): Promise<boolean> {
    saving = true;
    try {
      onsaved(await api.setRunProject(space, path, name, folder));
      return true;
    } catch (e) {
      report(message(e));
      return false;
    } finally {
      saving = false;
    }
  }

  /** A project: it runs now when its repo is on this computer, else its repo is asked for. */
  async function pick(p: ProjectRepo) {
    if (p.found && (await save(p.name, null))) return;
    project = p.name;
    repo = p.repo ?? "";
  }

  /** Browse…: the repo picked in the folder dialog fills the field. */
  async function browse(name: string) {
    try {
      const picked = await api.pickRepo(name);
      if (picked) repo = picked;
    } catch (e) {
      report(message(e));
    }
  }

  function newProject() {
    const name = query.trim();
    if (!name) return void report("Type the new project's name in the filter, then New project (<c-n>)");
    project = name;
    repo = "";
  }

  function choose() {
    if (saving) return;
    if (project !== null) {
      if (!repo.trim()) return void report(`Give ${project}'s repo: the folder the agent runs in`);
      void save(project, repo.trim());
    } else if (at >= shown.length) newProject();
    else void pick(shown[at]);
  }

  function cancel() {
    if (project !== null && place.need === "project") project = null;
    else onclose();
  }

  const handlers: KeyHandlers<RunProjectAction> = {
    move: (e) => {
      if (project !== null) return false;
      const down = e.key === "ArrowDown" || e.key === "j";
      at = Math.max(0, Math.min(count - 1, at + (down ? 1 : -1)));
    },
    choose,
    new: () => {
      if (project !== null) return false;
      newProject();
    },
    cancel,
  };

  function key(e: KeyboardEvent) {
    if (dispatchKey(RUN_PROJECT_KEYS, handlers, e)) {
      e.preventDefault();
      e.stopPropagation();
    }
  }

  // Only the keys no button or row shows already: <cr>, <esc> and <c-n> are on theirs.
  const hints = keyHints(RUN_PROJECT_KEYS.filter((b) => b.action === "move"));
</script>

<div class="scrim z-40 flex items-start justify-center pt-[18vh]" role="presentation" onclick={onclose}>
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    role="dialog"
    aria-modal="true"
    aria-label="Project and repo"
    tabindex="-1"
    class="dialog w-[480px] overflow-hidden"
    onclick={(e) => e.stopPropagation()}
  >
    <header class="px-4 pt-4 pb-3">
      <h2 class="pane-title">{project === null ? "Which project?" : `${project}'s repo`}</h2>
      <p class="mt-0.5 text-xs text-chrome-muted">
        An agent runs in the project's repo, never the Space's folder.
        <span class="font-mono text-[11px] break-all text-chrome-fg">{planName}</span>
        {project === null ? "has no project yet." : "needs its folder, kept in _config.md."}
      </p>
    </header>
    {#if project === null}
      <div class="px-4 pb-3">
        <input
          class="field w-full"
          placeholder="Filter projects, or a new one's name"
          aria-label="Filter projects"
          bind:value={query}
          oninput={() => (at = 0)}
          onkeydown={key}
          {@attach (n) => n.focus()}
        />
      </div>
      <ul role="listbox" aria-label="Projects" class="max-h-72 overflow-y-auto border-t border-chrome-border p-1.5">
        {#each shown as p, i (p.name)}
          <li
            role="option"
            aria-selected={i === at}
            class="row h-8"
            data-action="run-project.choose run-project.move"
            onmousemove={() => (at = i)}
            onclick={() => {
              at = i;
              choose();
            }}
            onkeydown={() => {}}
          >
            <KindIcon kind="project" />
            <span class="flex-1 truncate">{p.name}</span>
            <span class="row-meta truncate font-mono">{p.repo && !p.found ? `${p.repo} (not on this computer)` : (p.repo ?? "no repo")}</span>
          </li>
        {/each}
        <li
          role="option"
          aria-selected={at === shown.length}
          class="row h-8"
          data-action="run-project.new"
          onmousemove={() => (at = shown.length)}
          onclick={newProject}
          onkeydown={() => {}}
        >
          <PlusIcon size={14} strokeWidth={1.5} aria-hidden="true" />
          <span class="flex-1">New project{query.trim() ? ` “${query.trim()}”` : "…"}</span>
          <kbd>{keysOf(RUN_PROJECT_KEYS, "new")}</kbd>
        </li>
      </ul>
    {:else}
      <div class="px-4 pb-4">
        <span class="mb-1 block text-xs text-chrome-muted" id="repo-folder-hint">Repo folder (~/ is your home)</span>
        <span class="flex gap-2">
          <input
            class="field min-w-0 flex-1 font-mono"
            aria-label="Repo folder"
            aria-describedby="repo-folder-hint"
            placeholder="~/git/{project}"
            bind:value={repo}
            onkeydown={key}
            {@attach (n) => n.focus()}
          />
          <button class="btn btn-secondary shrink-0" onclick={() => project !== null && void browse(project)}>Browse…</button>
        </span>
      </div>
    {/if}
    <footer class="flex items-center gap-2 border-t border-chrome-border px-4 py-3">
      <span class="mr-auto flex min-w-0 flex-wrap gap-3 text-[11px] text-chrome-muted" aria-label="Keys">
        {#each hints as [k, label] (k)}<span><kbd>{k}</kbd> {label}</span>{/each}
      </span>
      <button class="btn btn-quiet shrink-0" data-action="run-project.cancel" onclick={cancel}>
        {project !== null && place.need === "project" ? "Back" : "Cancel"} <kbd aria-hidden="true">{keysOf(RUN_PROJECT_KEYS, "cancel")}</kbd>
      </button>
      <button class="btn btn-primary shrink-0" data-action="run-project.choose" disabled={saving} onclick={choose}>
        {project === null ? "Choose" : "Save and run"} <kbd aria-hidden="true">{keysOf(RUN_PROJECT_KEYS, "choose")}</kbd>
      </button>
    </footer>
  </div>
</div>

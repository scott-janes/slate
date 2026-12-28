<script lang="ts">
  // WRITE's frontmatter pills (TICK-034, TICK-009): while the YAML is
  // hidden, the header shows the Page's type, status, stage, project and
  // priority as pills (`pills.ts`), and a ticket its wave (read only, from
  // its plan's stack: `PageInfo.wave`). A pill's menu changes it: status and
  // priority through the core (`set_page`, as the Board moves a card), type
  // and stage through `set_page_type` / `set_page_stage`, the project by
  // Move to project; any by showing the YAML at its line. The Frontmatter
  // pill (or `zf` in the editor) shows and hides the YAML itself.
  import { tick } from "svelte";
  import { api, type PageEdit } from "../api";
  import { message } from "../pageSession.svelte";
  import WavePill from "../plan/WavePill.svelte";
  import { showMenu } from "./menus";
  import { fileToProject } from "./overlays";
  import { type PillActions, pillMenu, pillsOf } from "./pills";
  import type { AppWindow } from "./window.svelte";

  let { w, path }: { w: AppWindow; path: string } = $props();

  const pills = $derived(pillsOf(w.session.liveText, path));

  /** A status's dot colour (the Board's column colours). */
  const DOT: Record<string, string> = {
    "awaiting-you": "var(--chips-awaiting-you)",
    doing: "var(--chips-in-progress)",
    blocked: "var(--chips-blocked)",
    done: "var(--chips-done)",
  };

  /** Runs a pill's write as a core edit of the open Page, so the editor shows it in place. */
  async function write(run: (space: string) => Promise<unknown>) {
    const space = w.space?.name;
    if (!space) return;
    try {
      await w.session.coreEdit([path], () => run(space));
    } catch (e) {
      w.toasts.error(message(e));
    }
  }

  const actions: PillActions = {
    set: (edit: PageEdit) => void write((space) => api.setPage(space, path, edit)),
    setType: (t) => void write((space) => api.setPageType(space, path, t)),
    setStage: (s) => void write((space) => api.setPageStage(space, path, s)),
    move: () => fileToProject(w, path),
    edit: (line) => void editAt(line),
  };

  /** Shows the YAML with the cursor on `line` (its first line when the Page doesn't name the key). */
  async function editAt(line: number | null) {
    w.showFrontmatter = true;
    await tick();
    w.editorPane?.goToLine(line ?? 1);
  }

</script>

<!-- The pills keep their room (the breadcrumb gives way); past that they clip before the Frontmatter toggle. -->
<span class="flex min-w-0 shrink-[0.01] items-center gap-1" role="group" aria-label="Frontmatter" data-testid="frontmatter-pills">
  {#if !w.showFrontmatter}
    <span class="flex min-w-0 shrink items-center gap-1 overflow-hidden">
    {#each pills as p (p.key)}
      <button
        class={["pill shrink-0 hover:bg-chrome-hover", (p.value === "blocked" || (p.key === "priority" && p.value === "1")) && "pill-tinted", p.unset && "opacity-70"]}
        style:--pill={p.key === "priority" ? "var(--chips-priority-1)" : "var(--chips-blocked)"}
        data-pill={p.key}
        aria-haspopup="menu"
        aria-label="{p.key}: {p.label}"
        title="{p.key}: {p.unset ? 'not set' : p.value}. Click to change it"
        onclick={(e) => showMenu(w, `Set ${p.key}`, pillMenu(p, actions), e.currentTarget)}
      >
        {#if p.key === "status" && DOT[p.value]}<span class="badge-dot" style:--dot={DOT[p.value]} aria-hidden="true"></span>{/if}
        {p.label}
      </button>
    {/each}
    <WavePill chip={w.info.wave} testid="wave-pill" small={false} />
    </span>
  {/if}
  <button
    class="pill shrink-0 hover:bg-chrome-hover"
    data-action="editor.toggle-frontmatter"
    aria-pressed={w.showFrontmatter}
    title={w.showFrontmatter ? "Hide the YAML: show it as pills (zf)" : "Show the YAML frontmatter (zf)"}
    onclick={() => (w.showFrontmatter = !w.showFrontmatter)}
  >
    Frontmatter
  </button>
</span>

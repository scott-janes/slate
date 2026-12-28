<script lang="ts">
  // WRITE's header over the open Page: back to the mode it came from, the
  // breadcrumb (past three segments: the first and the last two, with a
  // "…" that shows the rest), the frontmatter pills (and the Frontmatter toggle),
  // presence, the plan's session, No project, the save state, the Run button
  // (or the open grill questions), the layout, the grill round's Raw
  // toggle, and the Page actions (zen, pin, Copy, ⋯, close).
  import type { PreviewLayout } from "../api";
  import PresenceBadge from "../agent/PresenceBadge.svelte";
  import RunButton from "../agent/RunButton.svelte";
  import SessionChip from "../agent/SessionChip.svelte";
  import { frontmatterEnd } from "../frontmatter";
  import { modeOf } from "../modes";
  import { runAgent, runOptions, runWorktree } from "./commands";
  import { run } from "./leaderHandlers";
  import { copyItems, leaderKeysOf, moreItems, showMenu } from "./menus";
  import FrontmatterPills from "./FrontmatterPills.svelte";
  import { fileToProject } from "./overlays";
  import type { AppWindow } from "./window.svelte";
  import ArrowLeftIcon from "@lucide/svelte/icons/arrow-left";
  import BrushCleaningIcon from "@lucide/svelte/icons/brush-cleaning";
  import CopyIcon from "@lucide/svelte/icons/copy";
  import EllipsisIcon from "@lucide/svelte/icons/ellipsis";
  import FocusIcon from "@lucide/svelte/icons/focus";
  import PinIcon from "@lucide/svelte/icons/pin";
  import XIcon from "@lucide/svelte/icons/x";

  let { w, path }: { w: AppWindow; path: string } = $props();

  const LAYOUTS: { id: PreviewLayout; label: string }[] = [
    { id: "hidden", label: "Editor" },
    { id: "side-by-side", label: "Split" },
    { id: "preview-only", label: "Preview" },
  ];

  /** A Page's frontmatter: the run button reads the next step again when it changes. */
  const frontmatterOf = (text: string) => text.slice(0, frontmatterEnd(text) ?? 0);

  const space = $derived(w.space);

  /** The path whose "…" was clicked: its breadcrumb shows every segment; another Page's collapses again. */
  let shownWhole = $state<string | null>(null);
  const wholePath = $derived(shownWhole === path);
  /** The segments shown, `null` standing for the collapsed middle. */
  const crumbs = $derived.by((): (string | null)[] => {
    const parts = path.split("/");
    return parts.length <= 3 || wholePath ? parts : [parts[0], null, ...parts.slice(-2)];
  });
  const roundOpen = $derived(w.roundOpen);
</script>

<header class="flex h-10 shrink-0 items-center gap-3 border-b border-chrome-border px-4 text-sm">
  {#if w.jumps.length}
    <button
      class="btn btn-quiet btn-sm"
      data-action="jump-back"
      title="Back to {modeOf(w.jumps[w.jumps.length - 1]).label} (<C-o>)"
      onclick={() => w.goBack()}
    >
      <ArrowLeftIcon size={14} strokeWidth={1.5} aria-hidden="true" />{modeOf(w.jumps[w.jumps.length - 1]).label}
    </button>
  {/if}
  <!-- The folders give way first, then the file name (the frontmatter pills keep their room). -->
  <span class="flex min-w-0 items-center gap-1 overflow-hidden font-mono text-xs" title={path} data-testid="breadcrumb">
    {#each crumbs as part, i (i)}
      {#if i > 0}<span class="shrink-0 text-chrome-muted" aria-hidden="true">›</span>{/if}
      {#if part === null}
        <button type="button" class="shrink-0 text-chrome-muted hover:text-chrome-fg" data-part aria-label="Show the whole path" title={path} onclick={() => (shownWhole = path)}>…</button>
      {:else}
        <span data-part class={i === crumbs.length - 1 ? "min-w-[12ch] truncate whitespace-nowrap text-chrome-fg" : "min-w-0 shrink-[100] truncate text-chrome-muted"}>{part}</span>
      {/if}
    {/each}
  </span>
  <FrontmatterPills {w} {path} />
  <PresenceBadge presence={w.agents.presence} activity={w.agents.activity} space={space?.name ?? null} {path} />
  {#if space}
    <SessionChip agents={w.agents} space={space.name} {path} />
  {/if}
  {#if /^[iI]nbox\//.test(path)}
    <button class="badge hover:bg-chrome-hover" data-unfiled title="Move to project (f in the Files list, or the palette)" onclick={() => fileToProject(w, w.session.page?.path ?? null)}>
      <span class="badge-dot" aria-hidden="true"></span>No project
    </button>
  {/if}
  <span class="text-xs text-chrome-muted" aria-live="polite">{w.session.saveState === "saved" ? "Saved" : w.session.saveState === "saving" ? "Saving…" : "Edited"}</span>
  {#if w.zen}<span class="text-xs text-chrome-muted">zen <kbd>SPC z</kbd></span>{/if}
  <div class="ml-auto flex items-center">
    {#if space && roundOpen}
      <span class="text-xs whitespace-nowrap text-chrome-muted" data-testid="run-waiting" title="Answer the round's questions, then Send answers"
        >Answer {roundOpen} {roundOpen === 1 ? "question" : "questions"}</span
      >
    {:else if space}
      <RunButton
        agents={w.agents}
        space={space.name}
        {path}
        revision={frontmatterOf(w.session.liveText)}
        onrun={(agent, mode, anyway) => void runAgent(w, agent, mode ?? null, anyway)}
        onworktree={() => void runWorktree(w)}
        onoptions={() => void runOptions(w)}
        plans
        oncopy={() => void w.copy.copyForClaude()}
        onstep={(step) => (w.openStep = step)}
      />
    {/if}
  </div>
  <div class="segmented" role="group" aria-label="Layout">
    {#each LAYOUTS as l (l.id)}
      <button aria-pressed={w.layout === l.id} data-action={l.id === "side-by-side" ? "toggle-preview" : undefined} onclick={() => w.setLayout(l.id)}>
        {l.label}
      </button>
    {/each}
  </div>
  {#if w.onGrillRound}
    <div class="segmented">
      <button aria-pressed={w.grillRaw} onclick={() => (w.grillRaw = !w.grillRaw)}>Raw markdown</button>
    </div>
  {/if}
  <span class="flex items-center gap-0.5" role="group" aria-label="Page actions">
    <button class="titlebar-icon" data-action="zen" aria-label="Zen" aria-pressed={w.zen} title="Zen ({leaderKeysOf(w, 'zen')})" onclick={() => run(w, "zen")}>
      <FocusIcon size={14} strokeWidth={1.5} />
    </button>
    <button class="titlebar-icon" data-action="format" aria-label="Format Page" title="Format Page ({leaderKeysOf(w, 'format')})" onclick={() => run(w, "format")}>
      <BrushCleaningIcon size={14} strokeWidth={1.5} />
    </button>
    <button class="titlebar-icon" data-action="harpoon-add" aria-label="Pin this Page" title="Pin this Page ({leaderKeysOf(w, 'harpoon-add')})" onclick={() => run(w, "harpoon-add")}>
      <PinIcon size={14} strokeWidth={1.5} />
    </button>
    <button
      class="titlebar-icon"
      aria-label="Copy"
      aria-haspopup="menu"
      title="Copy link, reference, code block, for Claude ({leaderKeysOf(w, 'copy-link')} …)"
      onclick={(e) => showMenu(w, "Copy", copyItems(w), e.currentTarget)}
    >
      <CopyIcon size={14} strokeWidth={1.5} />
    </button>
    <button class="titlebar-icon" aria-label="More Page actions" aria-haspopup="menu" title="Pin, agents, templates, close" onclick={(e) => showMenu(w, "Page", moreItems(w), e.currentTarget)}>
      <EllipsisIcon size={14} strokeWidth={1.5} />
    </button>
    <button class="titlebar-icon" data-action="close-page" aria-label="Close Page" title="Close Page ({leaderKeysOf(w, 'close-page')})" onclick={() => run(w, "close-page")}>
      <XIcon size={14} strokeWidth={1.5} />
    </button>
  </span>
</header>

<script lang="ts">
  import { PLAN_KEYS, type PlanAction } from "./keys";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import KindIcon, { kindOf } from "../KindIcon.svelte";
  // BOARD's sidebar: the plans tree (each folder holding a plan.md: its
  // plan.md, spec, grill rounds with "6/6" or "3 open", and tickets with
  // their state), or every grill round, or every ticket (sources switched
  // with < >). While it has focus (keys in `PLAN_KEYS`): j/k move, h/l fold
  // and unfold a plan, <cr> opens a Page in WRITE (<C-o> comes back), `/`
  // filters; on the focused row's plan, `a` adds a ticket (Ticket
  // template) and `g` the next grill round (Grill round template); `s`
  // cycles the state of the plan or ticket; `r` renames the Page and `d`
  // trashes it (after y); `f` files the plan (or an Unfiled Page) to a
  // project; `R` runs the row's next step with the default agent. Above the plans, **Unfiled**: the Inbox's plans and notes no
  // project holds yet, with a count. All through slate-core. Reads the plans again
  // whenever the watcher reports a change, and after each of its own.
  import { onMount, tick } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { api, type Plan, type NoProjectPage } from "../api";
  import { columnToken, columnWord } from "../plan/board";
  import { type KeyHandlers, dispatchKey } from "../keymap";
  import { message } from "../pageSession.svelte";
  import { latest } from "../latest";
  import { rowNav } from "./rowNav";
  import AgentsList from "./AgentsList.svelte";
  import { NOT_CONNECTED } from "../agent/agents.svelte";
  import type { SidebarProps } from "./types";

  let { ctx, source }: SidebarProps = $props();

  let plans = $state<Plan[]>([]);
  /** The Agents tab (source `agents`): live sessions across plans. */
  let agentsList = $state<ReturnType<typeof AgentsList>>();
  let unfiled = $state<NoProjectPage[]>([]);
  let host = $state<HTMLElement>();
  let filter = $state("");
  let filtering = $state(false);
  let filterInput = $state<HTMLInputElement>();
  const folded = new SvelteSet<string>();
  /** "Older plans" (those off the Board) unfolded: they start folded. */
  let olderOpen = $state(false);
  /** What a key asks for: a new ticket's title (for a plan folder) or a Page's new name. */
  let prompt = $state<{ kind: "ticket" | "rename"; label: string; value: string; target: string } | null>(null);
  let promptInput = $state<HTMLInputElement>();
  /** The Page waiting for y/n before it is trashed. */
  let confirming = $state<string | null>(null);

  interface Row {
    id: string;
    depth: number;
    label: string;
    /** Shown on the right: its column in words, or a round's count. */
    right?: string;
    /** The chip token colouring `right`. */
    tone?: string;
    /** A Page to open, or a plan folder to fold. */
    path?: string;
    /** `older`: the "Older plans" heading, folding the plans off the Board. */
    kind: "page" | "folder" | "group" | "older";
  }

  const name = (path: string) => path.slice(path.lastIndexOf("/") + 1).replace(/\.md$/, "");
  const roundCount = (r: Plan["rounds"][number]) => (r.open ? `${r.open} open` : `${r.total}/${r.total}`);

  /** Plans off the Board (done outside its Done window), listed apart in the plans source. */
  const older = $derived(source === "plans" ? plans.filter((p) => !p.on_board) : []);

  const rows = $derived.by(() => {
    const out: Row[] = [];
    const match = (text: string) => !filter || text.toLowerCase().includes(filter.toLowerCase());
    const pushPlan = (plan: Plan) => {
      const planName = name(plan.folder);
      if (source === "grill") {
        for (const r of plan.rounds) {
          if (match(r.path))
            out.push({ id: r.path, depth: 0, label: `${planName}/${name(r.path)}`, right: roundCount(r), tone: r.open ? "awaiting-you" : "done", path: r.path, kind: "page" });
        }
        return;
      }
      if (source === "tickets") {
        for (const t of plan.tickets) {
          if (match(`${t.id} ${t.title}`))
            out.push({ id: t.path, depth: 0, label: t.id, right: columnWord(t.column), tone: columnToken(t.column), path: t.path, kind: "page" });
        }
        return;
      }
      const inside: Row[] = [{ id: plan.path, depth: 1, label: "plan.md", path: plan.path, kind: "page" }];
      for (const s of plan.specs) inside.push({ id: s.path, depth: 1, label: `${name(s.path)}.md`, path: s.path, kind: "page" });
      if (plan.rounds.length) {
        inside.push({ id: `${plan.folder}#grill`, depth: 1, label: "grill rounds", kind: "group" });
        for (const r of plan.rounds)
          inside.push({ id: r.path, depth: 2, label: name(r.path), right: roundCount(r), tone: r.open ? "awaiting-you" : "done", path: r.path, kind: "page" });
      }
      if (plan.tickets.length) {
        inside.push({ id: `${plan.folder}#tickets`, depth: 1, label: "tickets", kind: "group" });
        for (const t of plan.tickets)
          inside.push({ id: t.path, depth: 2, label: t.id, right: columnWord(t.column), tone: columnToken(t.column), path: t.path, kind: "page" });
      }
      const shown = filter ? inside.filter((r) => r.kind === "group" || match(r.path ?? "")) : inside;
      if (filter && !match(plan.folder) && !shown.some((r) => r.kind === "page")) return;
      out.push({ id: plan.folder, depth: 0, label: planName, right: columnWord(plan.column), tone: columnToken(plan.column), path: plan.folder, kind: "folder" });
      if (!folded.has(plan.folder) || filter) out.push(...shown);
    };
    for (const plan of source === "plans" ? plans.filter((p) => p.on_board) : plans) pushPlan(plan);
    if (older.length) {
      // A filter looks through them too; otherwise they wait, folded, under their heading.
      out.push({ id: "#older", depth: 0, label: `Older plans (${older.length})`, path: "#older", kind: "older" });
      if (olderOpen || filter) for (const plan of older) pushPlan(plan);
    }
    return out;
  });

  const reads = latest();

  async function load() {
    const space = ctx.space?.name;
    if (!space || !ctx.space?.exists) return;
    const newest = reads.start();
    try {
      const [next, inbox] = await Promise.all([api.plans(space, ctx.boardView?.done), api.noProject(space)]);
      if (ctx.space?.name === space && newest()) {
        plans = next;
        unfiled = inbox;
      }
    } catch (e) {
      ctx.report(message(e));
    }
  }

  $effect(() => {
    void ctx.filed;
    void ctx.boardView?.done;
    if (ctx.space?.name) void load();
  });

  /** The Unfiled Pages the filter leaves (the plans source only). */
  const unfiledShown = $derived(
    source === "plans" ? unfiled.filter((u) => !filter || `${u.title} ${u.path}`.toLowerCase().includes(filter.toLowerCase())) : [],
  );

  onMount(() => {
    const unlisten = api.onPageChanges((batch) => {
      if (batch.space === ctx.space?.name) void load();
    });
    return () => {
      // The sidebar is going away: nothing to do if stopping fails.
      unlisten.then((stop) => stop()).catch(() => {});
    };
  });

  const nav = rowNav(() => host);

  export function focus() {
    if (source === "agents") return agentsList?.focus();
    if (!nav.focusWhere((b) => b.dataset.path === ctx.current)) (nav.rows()[0] ?? host)?.focus();
  }

  /** Focuses the row of `path` once the plans are read again. */
  async function land(path: string | null) {
    await load();
    await tick();
    if (!nav.focusWhere((b) => b.dataset.path === path)) focus();
  }

  function activate(row: Row) {
    if (row.kind === "older") {
      olderOpen = !olderOpen;
    } else if (row.kind === "folder" && row.path) {
      if (folded.has(row.path)) folded.delete(row.path);
      else folded.add(row.path);
    } else if (row.kind === "page" && row.path) {
      void ctx.open(row.path);
    }
  }

  /** The plan folder a row belongs to. */
  function planOf(el: HTMLElement | null): string | null {
    const path = el?.dataset.path ?? el?.dataset.row ?? "";
    return plans.find((p) => path === p.folder || path.startsWith(`${p.folder}/`) || path.startsWith(`${p.folder}#`))?.folder ?? null;
  }

  /** Runs a plan command, reporting a refusal; its result, or null. */
  async function run<T>(command: (space: string) => Promise<T>): Promise<T | null> {
    const space = ctx.space?.name;
    if (!space) return null;
    try {
      const done = await command(space);
      ctx.report(null);
      return done;
    } catch (e) {
      ctx.report(message(e));
      return null;
    }
  }

  /** The focused row's plan folder, or says why there is none. */
  function focusedPlan(): string | null {
    const folder = planOf(nav.focused());
    if (!folder) ctx.report("a and g work on a plan: move to one of its rows first");
    return folder;
  }

  /** The focused row's Page, or says why there is none. */
  function focusedPage(): string | null {
    const row = nav.focused();
    const path = row?.dataset.kind === "page" ? (row.dataset.path ?? null) : null;
    if (!path) ctx.report("r and d work on a Page: move to one first");
    return path;
  }

  async function ask(next: NonNullable<typeof prompt>) {
    prompt = next;
    await tick();
    promptInput?.focus();
  }

  async function submit() {
    const asked = prompt;
    prompt = null;
    const value = asked?.value.trim() ?? "";
    if (!asked || !value) return void (await land(asked?.target ?? null));
    if (asked.kind === "ticket") {
      const path = await run((space) => api.addTicket(space, asked.target, value));
      await land(path ?? asked.target);
    } else {
      const from = asked.target;
      const to = `${from.slice(0, from.lastIndexOf("/") + 1)}${value.endsWith(".md") ? value : `${value}.md`}`;
      const moved = to !== from && (await ctx.files.movePage(from, to));
      await land(moved ? to : from);
    }
  }

  function promptKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      const target = prompt?.target ?? null;
      prompt = null;
      void tick().then(() => nav.focusWhere((b) => b.dataset.path === target) || focus());
    } else if (e.key === "Enter") {
      e.preventDefault();
      void submit();
    }
  }

  async function remove(yes: boolean) {
    const path = confirming;
    confirming = null;
    if (!path) return;
    if (yes) {
      const next = nav.rows()[nav.rows().findIndex((r) => r.dataset.path === path) + 1]?.dataset.path ?? null;
      await ctx.files.deletePage(path);
      await land(next);
    } else {
      await tick();
      if (!nav.focusWhere((b) => b.dataset.path === path)) focus();
    }
  }

  const handlers: KeyHandlers<PlanAction> = {
    move: (e) => nav.step(e.key === "j" ? 1 : -1),
    // A focused row's button takes <cr> itself.
    open: () => false,
    fold: (e) => {
      const folder = planOf(nav.focused());
      if (!folder) return;
      if (e.key === "h") folded.add(folder);
      else folded.delete(folder);
      void tick().then(() => nav.focusWhere((b) => b.dataset.row === folder));
    },
    filter: () => {
      filtering = true;
      void tick().then(() => filterInput?.focus());
    },
    clear: () => {
      if (!filter) return false;
      filter = "";
      filtering = false;
      void tick().then(focus);
    },
    ticket: () => {
      const plan = focusedPlan();
      if (plan) void ask({ kind: "ticket", label: "New ticket", value: "", target: plan });
    },
    round: () => {
      const plan = focusedPlan();
      if (plan) void run((space) => api.addGrillRound(space, plan)).then(land);
    },
    rename: () => {
      const page = focusedPage();
      if (page) void ask({ kind: "rename", label: "Rename", value: name(page), target: page });
    },
    delete: () => {
      const page = focusedPage();
      if (page) confirming = page;
    },
    file: () => {
      const row = nav.focused();
      if (!row) return void ctx.report("f files a plan: move to it first");
      if (row.dataset.unfiled) return ctx.fileToProject(row.dataset.path ?? "");
      const folder = planOf(row);
      const plan = plans.find((p) => p.folder === folder);
      if (plan) ctx.fileToProject(plan.path);
      else ctx.report("f files a plan: move to it first");
    },
    run: () => {
      // The focused row's Page (a plan folder: its plan.md), as the Board's button runs a card.
      const row = nav.focused();
      const path = row?.dataset.kind === "folder" ? plans.find((p) => p.folder === row.dataset.path)?.path : row?.dataset.kind === "page" ? row.dataset.path : undefined;
      const space = ctx.space?.name;
      if (!path || !space) return void ctx.report("R runs a plan or Page's next step: move to one first");
      if (ctx.agents?.connected === false) return ctx.report(`No agent to run: ${NOT_CONNECTED}`);
      void ctx.agents?.run(space, path);
    },
    state: () => {
      const row = nav.focused();
      const path = row?.dataset.kind === "folder" ? plans.find((p) => p.folder === row.dataset.path)?.path : row?.dataset.path;
      if (path) void run((space) => api.cycleState(space, path)).then(() => land(row?.dataset.path ?? null));
    },
  };

  /** Handles a key while the sidebar has focus; true if taken. */
  export function key(e: KeyboardEvent): boolean {
    if (source === "agents") return agentsList?.key(e) ?? false;
    if (e.metaKey || e.ctrlKey || e.altKey || prompt) return false;
    if (confirming) {
      if (e.key === "y" || e.key === "n" || e.key === "Escape") void remove(e.key === "y");
      return true;
    }
    return dispatchKey(PLAN_KEYS, handlers, e);
  }

  function filterKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      filter = "";
      filtering = false;
      void tick().then(focus);
    } else if (e.key === "Enter") {
      e.preventDefault();
      nav.rows()[0]?.focus();
    }
  }
</script>

{#snippet guides(depth: number)}
  {#if depth}<span class="guides" aria-hidden="true">{#each { length: depth }, i (i)}<i></i>{/each}</span>{/if}
{/snippet}

{#if source === "agents"}
  <AgentsList bind:this={agentsList} {ctx} />
{:else}
<div class="flex min-h-0 flex-1 flex-col" bind:this={host}>
  {#if filtering || filter}
    <label class="mx-2 mb-1 flex items-center gap-1 text-sm">
      <span class="text-chrome-accent">/</span>
      <input class="field min-w-0 flex-1" aria-label="Filter" bind:this={filterInput} bind:value={filter} onkeydown={filterKey} />
    </label>
  {/if}
  {#if unfiledShown.length}
    <section aria-label="No project" class="mb-2 px-1">
      <h3 class="section-label flex items-center gap-2 px-2 pt-1 pb-1">
        No project <span class="count" title="{unfiled.length} Inbox {unfiled.length === 1 ? 'Page' : 'Pages'} no project holds yet">{unfiled.length}</span>
        <span class="ml-auto flex items-center gap-1 normal-case tracking-normal"><kbd>f</kbd> file</span>
      </h3>
      <ul class="text-sm">
        {#each unfiledShown as u (u.path)}
          <li>
            <button
              class={["row", u.path === ctx.current && "selected"]}
              data-row={u.path}
              data-path={u.path}
              data-kind="page"
              data-unfiled="true"
              title={u.path}
              onclick={() => void ctx.open(u.path)}
            >
              <KindIcon kind={kindOf(u.path, u.kind)} />
              <span class="truncate">{u.title}</span>
              <span class="row-meta flex items-center gap-1.5">
                {#if columnToken(u.column)}<span class="dot" style:--dot="var(--chips-{columnToken(u.column)})"></span>{/if}{u.state ?? u.kind}
              </span>
            </button>
          </li>
        {/each}
      </ul>
    </section>
    {#if source === "plans"}
      <h3 class="section-label flex items-center gap-2 px-3 pb-1">Plans <span class="count" title="{plans.length} {plans.length === 1 ? 'plan' : 'plans'}">{plans.length}</span></h3>
    {/if}
  {/if}
  <ul class="min-h-0 flex-1 overflow-y-auto px-1 pb-2 text-sm" aria-label={source === "grill" ? "Grill rounds" : source === "tickets" ? "Tickets" : "Plans"}>
    {#each rows as row (row.id)}
      <li>
        {#if row.kind === "group"}
          <p class="row tree-row text-chrome-muted" data-row={row.id}>
            {@render guides(row.depth)}
            <span class="tree-chevron" aria-hidden="true"><ChevronDown size={12} strokeWidth={1.5} /></span>
            <KindIcon kind="folder-open" />
            <span class="truncate">{row.label}</span>
          </p>
        {:else}
          <button
            class={["row tree-row", row.path === ctx.current && "selected"]}
            data-row={row.id}
            data-path={row.path}
            data-kind={row.kind}
            aria-expanded={row.kind === "folder" ? !folded.has(row.path ?? "") : row.kind === "older" ? olderOpen || !!filter : undefined}
            onclick={() => activate(row)}
          >
            {@render guides(row.depth)}
            <span class="tree-chevron" aria-hidden="true">
              {#if row.kind === "folder"}
                {#if folded.has(row.path ?? "")}<ChevronRight size={12} strokeWidth={1.5} />{:else}<ChevronDown size={12} strokeWidth={1.5} />{/if}
              {:else if row.kind === "older"}
                {#if olderOpen || filter}<ChevronDown size={12} strokeWidth={1.5} />{:else}<ChevronRight size={12} strokeWidth={1.5} />{/if}
              {/if}
            </span>
            {#if row.kind !== "older"}<KindIcon kind={row.kind === "folder" ? "plan" : kindOf(row.path ?? "")} />{/if}
            <span class="truncate">{row.label}</span>
            {#if row.right}
              <span class="row-meta flex items-center gap-1.5">
                {#if row.tone}<span class="dot" style:--dot="var(--chips-{row.tone})"></span>{/if}{row.right}
              </span>
            {/if}
          </button>
        {/if}
      </li>
    {:else}
      <li class="empty-state m-2">
        {source === "grill" ? "No grill rounds yet." : source === "tickets" ? "No tickets yet." : "No plans: a plan is a folder holding a plan.md."}
      </li>
    {/each}
  </ul>
  {#if prompt}
    <label class="mx-2 mb-1 flex flex-col gap-0.5 text-xs text-chrome-muted">
      {prompt.label}
      <input class="field text-sm" aria-label={prompt.label} bind:this={promptInput} bind:value={prompt.value} onkeydown={promptKey} />
    </label>
  {/if}
  {#if confirming}
    <div role="alertdialog" aria-label="Delete Page" class="mx-2 mb-1 rounded-md border border-chrome-danger p-3 text-sm">
      <p>Delete {confirming}? <span class="text-chrome-muted">y / n</span></p>
      <div class="mt-1 flex gap-2">
        <button class="btn btn-danger btn-sm" onclick={() => void remove(true)}>Delete</button>
        <button class="btn btn-quiet btn-sm" onclick={() => void remove(false)}>Cancel</button>
      </div>
    </div>
  {/if}
</div>
{/if}

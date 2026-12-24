<script lang="ts">
  // PLAN's sidebar: the plans tree (each folder holding a plan.md: its
  // plan.md, spec, grill rounds with "6/6" or "3 open", and tickets with
  // their state), or every grill round, or every ticket (sources switched
  // with < >). While it has focus: j/k move, h/l fold and unfold a plan,
  // Enter opens a Page in WRITE (<C-o> comes back), `/` filters. Reads the
  // plans again whenever the watcher reports a change.
  import { onMount, tick } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { api, type Plan } from "../api";
  import { message } from "../pageSession.svelte";
  import { latest } from "../latest";
  import type { SidebarProps } from "./types";

  let { ctx, source }: SidebarProps = $props();

  let plans = $state<Plan[]>([]);
  let host = $state<HTMLElement>();
  let filter = $state("");
  let filtering = $state(false);
  let filterInput = $state<HTMLInputElement>();
  const folded = new SvelteSet<string>();

  interface Row {
    id: string;
    depth: number;
    label: string;
    /** Shown on the right: a state or a round's count. */
    right?: string;
    /** The chip token colouring `right`. */
    tone?: string;
    /** A Page to open, or a plan folder to fold. */
    path?: string;
    kind: "page" | "folder" | "group";
  }

  const name = (path: string) => path.slice(path.lastIndexOf("/") + 1).replace(/\.md$/, "");
  const roundCount = (r: Plan["rounds"][number]) => (r.open ? `${r.open} open` : `${r.total}/${r.total}`);
  const TONES: Record<string, string> = {
    done: "done",
    answered: "done",
    doing: "in-progress",
    "in-progress": "in-progress",
    active: "in-progress",
    blocked: "blocked",
    review: "awaiting-you",
    "awaiting-you": "awaiting-you",
  };

  const rows = $derived.by(() => {
    const out: Row[] = [];
    const match = (text: string) => !filter || text.toLowerCase().includes(filter.toLowerCase());
    for (const plan of plans) {
      const planName = name(plan.folder);
      if (source === "grill") {
        for (const r of plan.rounds) {
          if (match(r.path))
            out.push({ id: r.path, depth: 0, label: `${planName}/${name(r.path)}`, right: roundCount(r), tone: r.open ? "awaiting-you" : "done", path: r.path, kind: "page" });
        }
        continue;
      }
      if (source === "tickets") {
        for (const t of plan.tickets) {
          if (match(`${t.id} ${t.title}`))
            out.push({ id: t.path, depth: 0, label: t.id, right: t.state ?? "", tone: TONES[t.state ?? ""], path: t.path, kind: "page" });
        }
        continue;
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
          inside.push({ id: t.path, depth: 2, label: t.id, right: t.state ?? "", tone: TONES[t.state ?? ""], path: t.path, kind: "page" });
      }
      const shown = filter ? inside.filter((r) => r.kind === "group" || match(r.path ?? "")) : inside;
      if (filter && !match(plan.folder) && !shown.some((r) => r.kind === "page")) continue;
      out.push({ id: plan.folder, depth: 0, label: planName, right: plan.state ?? "", tone: TONES[plan.state ?? ""], path: plan.folder, kind: "folder" });
      if (!folded.has(plan.folder) || filter) out.push(...shown);
    }
    return out;
  });

  const reads = latest();

  async function load() {
    const space = ctx.space?.name;
    if (!space || !ctx.space?.exists) return;
    const newest = reads.start();
    try {
      const next = await api.plans(space);
      if (ctx.space?.name === space && newest()) plans = next;
    } catch (e) {
      ctx.report(message(e));
    }
  }

  $effect(() => {
    if (ctx.space?.name) void load();
  });

  onMount(() => {
    const unlisten = api.onPageChanges((batch) => {
      if (batch.space === ctx.space?.name) void load();
    });
    return () => {
      // The sidebar is going away: nothing to do if stopping fails.
      unlisten.then((stop) => stop()).catch(() => {});
    };
  });

  const buttons = () => Array.from(host?.querySelectorAll<HTMLElement>("[data-row]") ?? []);

  function focusedRow(): HTMLElement | null {
    const row = (document.activeElement as HTMLElement | null)?.closest?.<HTMLElement>("[data-row]");
    return row && host?.contains(row) ? row : null;
  }

  export function focus() {
    const current = buttons().find((b) => b.dataset.path === ctx.current);
    (current ?? buttons()[0] ?? host)?.focus();
  }

  function step(by: 1 | -1) {
    const all = buttons();
    const at = all.indexOf(focusedRow() as HTMLElement);
    all[Math.max(0, Math.min(all.length - 1, at + by))]?.focus();
  }

  function activate(row: Row) {
    if (row.kind === "folder" && row.path) {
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

  /** Handles a key while the sidebar has focus; true if taken. */
  export function key(e: KeyboardEvent): boolean {
    if (e.metaKey || e.ctrlKey || e.altKey) return false;
    switch (e.key) {
      case "j":
      case "k":
        step(e.key === "j" ? 1 : -1);
        return true;
      case "h":
      case "l": {
        const folder = planOf(focusedRow());
        if (!folder) return true;
        if (e.key === "h") folded.add(folder);
        else folded.delete(folder);
        void tick().then(() => buttons().find((b) => b.dataset.row === folder)?.focus());
        return true;
      }
      case "/":
        filtering = true;
        void tick().then(() => filterInput?.focus());
        return true;
      case "Escape":
        if (!filter) return false;
        filter = "";
        filtering = false;
        void tick().then(focus);
        return true;
    }
    return false;
  }

  function filterKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      filter = "";
      filtering = false;
      void tick().then(focus);
    } else if (e.key === "Enter") {
      e.preventDefault();
      buttons()[0]?.focus();
    }
  }
</script>

<div class="flex min-h-0 flex-1 flex-col" bind:this={host}>
  {#if filtering || filter}
    <label class="mx-2 mb-1 flex items-center gap-1 text-sm">
      <span class="text-chrome-accent">/</span>
      <input class="field min-w-0 flex-1" aria-label="Filter" bind:this={filterInput} bind:value={filter} onkeydown={filterKey} />
    </label>
  {/if}
  <ul class="min-h-0 flex-1 overflow-y-auto px-1 pb-2 text-sm" aria-label={source === "grill" ? "Grill rounds" : source === "tickets" ? "Tickets" : "Plans"}>
    {#each rows as row (row.id)}
      <li>
        {#if row.kind === "group"}
          <p class="px-2 py-0.5 text-chrome-muted" style:padding-left={`${0.5 + row.depth}rem`} data-row={row.id}>▾ {row.label}</p>
        {:else}
          <button
            class={[
              "flex w-full items-center gap-2 truncate rounded px-2 py-0.5 text-left hover:bg-chrome-hover focus:bg-chrome-hover focus:outline-none",
              row.path === ctx.current && "bg-chrome-selected",
            ]}
            style:padding-left={`${0.5 + row.depth}rem`}
            data-row={row.id}
            data-path={row.path}
            data-kind={row.kind}
            aria-expanded={row.kind === "folder" ? !folded.has(row.path ?? "") : undefined}
            onclick={() => activate(row)}
          >
            {#if row.kind === "folder"}<span aria-hidden="true">{folded.has(row.path ?? "") ? "▸" : "▾"}</span>{/if}
            <span class="truncate">{row.label}</span>
            {#if row.right}
              <span class="ml-auto shrink-0 text-xs" style:color={row.tone ? `var(--chips-${row.tone})` : undefined}>{row.right}</span>
            {/if}
          </button>
        {/if}
      </li>
    {:else}
      <li class="px-3 py-2 text-chrome-muted">
        {source === "grill" ? "No grill rounds yet." : source === "tickets" ? "No tickets yet." : "No plans: a plan is a folder holding a plan.md."}
      </li>
    {/each}
  </ul>
</div>

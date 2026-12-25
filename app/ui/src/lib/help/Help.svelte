<script lang="ts">
  // Help: slate's docs, read like a docs website. Topics on the left (or,
  // while searching, the topics that match with the line that did), the
  // topic in the middle rendered with the preview's styles, its table of
  // contents on the right, and previous/next links under it. Links between
  // topics (`02-modes-and-keys.md`) open that topic. Keys while it has
  // focus: `/` search, `[` `]` previous and next topic, `j` `k` scroll.
  // The content is the bundled `docs/help/*.md` (`topics.ts`).
  import { tick } from "svelte";
  import { renderMarkdown } from "../markdown";
  import { type HelpTopic, TOPICS, findTopic, searchHelp } from "./topics";

  interface Props {
    /** The topic shown first (an id); the first topic if none. */
    topic?: string;
    topics?: HelpTopic[];
  }

  let { topic: initial, topics = TOPICS }: Props = $props();

  /** The topic to show first. */
  const first = () => (initial ? findTopic(topics, initial)?.id : undefined) ?? topics[0]?.id ?? "";
  let current = $state(first());
  let query = $state("");
  let searchInput = $state<HTMLInputElement>();
  let article = $state<HTMLElement>();
  let scroller = $state<HTMLElement>();

  const index = $derived(Math.max(0, topics.findIndex((t) => t.id === current)));
  const shown = $derived(topics[index]);
  const prev = $derived(topics[index - 1] ?? null);
  const next = $derived(topics[index + 1] ?? null);
  const hits = $derived(searchHelp(topics, query));
  const html = $derived(shown ? renderMarkdown(shown.text) : "");

  // The rendered headings get the ids the table of contents links to.
  $effect(() => {
    void html;
    const headings = article?.querySelectorAll<HTMLElement>("h2, h3") ?? [];
    headings.forEach((h, i) => {
      const id = shown?.headings[i]?.id;
      if (id) h.id = id;
    });
  });

  export async function open(id: string) {
    const to = findTopic(topics, id);
    if (!to) return;
    current = to.id;
    await tick();
    scroller?.scrollTo?.({ top: 0 });
  }

  function jump(id: string) {
    article?.querySelector(`#${CSS.escape(id)}`)?.scrollIntoView?.({ block: "start", behavior: "smooth" });
  }

  /** A click in the topic: a link to another topic opens it; nothing else navigates. */
  function click(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest?.("a");
    if (!a) return;
    e.preventDefault();
    const href = a.getAttribute("href") ?? "";
    const file = href.replace(/^\.\//, "").split("#")[0];
    const to = findTopic(topics, file);
    if (to) void open(to.id);
  }

  function searchKey(e: KeyboardEvent) {
    if (e.key === "Enter" && hits[0]) {
      e.preventDefault();
      void open(hits[0].topic.id);
      query = "";
      scroller?.focus();
    } else if (e.key === "Escape" && query) {
      e.preventDefault();
      e.stopPropagation();
      query = "";
    }
  }

  /** Handles a key while Help has focus (not in its search field); true if taken. */
  export function key(e: KeyboardEvent): boolean {
    if (e.metaKey || e.ctrlKey || e.altKey) return false;
    if (e.key === "/") {
      void tick().then(() => searchInput?.focus());
      return true;
    }
    if (e.key === "]" && next) return void open(next.id), true;
    if (e.key === "[" && prev) return void open(prev.id), true;
    if (e.key === "j" || e.key === "k") {
      scroller?.scrollBy?.({ top: e.key === "j" ? 48 : -48 });
      return true;
    }
    return false;
  }
</script>

<div class="flex min-h-0 flex-1" data-testid="help">
  <nav aria-label="Help topics" class="flex w-56 shrink-0 flex-col gap-2 border-r border-chrome-border p-3">
    <input
      class="field w-full"
      type="search"
      placeholder="Search Help"
      aria-label="Search Help"
      bind:this={searchInput}
      bind:value={query}
      onkeydown={searchKey}
    />
    {#if query.trim()}
      <ul class="space-y-1" aria-label="Search results">
        {#each hits as hit (hit.topic.id)}
          <li>
            <button
              class="w-full rounded-md px-2 py-1 text-left hover:bg-chrome-hover"
              onclick={() => {
                void open(hit.topic.id);
                query = "";
              }}
            >
              <span class="block font-medium">{hit.topic.title}</span>
              <span class="block truncate text-xs text-chrome-muted">{hit.snippet}</span>
            </button>
          </li>
        {:else}
          <li class="px-2 py-1 text-xs text-chrome-muted">Nothing in Help matches "{query.trim()}".</li>
        {/each}
      </ul>
    {:else}
      <ul class="space-y-px">
        {#each topics as t, i (t.id)}
          <li>
            <button
              class={[
                "flex w-full items-center gap-2 rounded-md px-2 py-1 text-left hover:bg-chrome-hover",
                t.id === current ? "bg-chrome-selected font-medium text-chrome-fg" : "text-chrome-muted",
              ]}
              aria-current={t.id === current ? "page" : undefined}
              onclick={() => void open(t.id)}
            >
              <span class="w-4 text-right text-xs tabular-nums text-chrome-muted">{i + 1}</span>
              <span class="truncate">{t.title}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </nav>

  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="min-w-0 flex-1 overflow-y-auto focus:outline-none" tabindex="0" bind:this={scroller} data-testid="help-scroll">
    {#if shown}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
      <article
        class="preview help-doc mx-auto max-w-4xl"
        aria-label={shown.title}
        bind:this={article}
        onclick={click}
      >
        {@html html}
      </article>
      <nav aria-label="Previous and next" class="mx-auto flex max-w-4xl gap-3 px-6 pb-10">
        {#if prev}
          <button class="panel flex-1 px-4 py-3 text-left hover:bg-chrome-hover" onclick={() => void open(prev.id)}>
            <span class="block text-xs text-chrome-muted">Previous <kbd>[</kbd></span>
            <span class="block font-medium">{prev.title}</span>
          </button>
        {:else}
          <span class="flex-1"></span>
        {/if}
        {#if next}
          <button class="panel flex-1 px-4 py-3 text-right hover:bg-chrome-hover" onclick={() => void open(next.id)}>
            <span class="block text-xs text-chrome-muted">Next <kbd>]</kbd></span>
            <span class="block font-medium">{next.title}</span>
          </button>
        {:else}
          <span class="flex-1"></span>
        {/if}
      </nav>
    {/if}
  </div>

  {#if shown?.headings.length}
    <nav aria-label="On this page" class="hidden w-52 shrink-0 p-4 min-[1600px]:block">
      <p class="section-label mb-2">On this page</p>
      <ul class="space-y-1 border-l border-chrome-border text-xs">
        {#each shown.headings as h (h.id)}
          <li>
            <a
              href={`#${h.id}`}
              class={["block text-chrome-muted hover:text-chrome-fg", h.level === 3 ? "pl-6" : "pl-3"]}
              onclick={(e) => {
                e.preventDefault();
                jump(h.id);
              }}>{h.text}</a
            >
          </li>
        {/each}
      </ul>
    </nav>
  {/if}
</div>

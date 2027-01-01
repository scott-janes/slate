<script lang="ts">
  // A code review read by commit: each commit with its subject, and once it
  // is opened its files and their diffs (`CodeFileDiff`), as they changed
  // there. A merge is a line of its own, with no files. What is said on a
  // line shows in the commit that changed it; a closed commit says how many
  // open comments it has.
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import ChevronRightIcon from "@lucide/svelte/icons/chevron-right";
  import GitMergeIcon from "@lucide/svelte/icons/git-merge";
  import { when } from "../../time";
  import CodeFileDiff from "./CodeFileDiff.svelte";
  import type { CodeStore } from "./codeStore.svelte";
  import { openTitle } from "./files";
  import type { Highlights } from "./highlight.svelte";

  let { code, highlights }: { code: CodeStore; highlights: Highlights } = $props();
  const commits = $derived(code.commits);
  const parts = $derived(commits.parts ?? []);
</script>

{#each parts as part (part.commit.sha)}
  {const { commit, open, diff, from } = $derived(part)}
  {const said = $derived(code.openIn(commit.sha))}
  <section class="code-commit" aria-label={commit.subject} data-commit={commit.sha}>
    {#snippet about()}
      <span class="commit-subject" title={commit.subject}>{commit.subject}</span>
      <span class="flex-1"></span>
      {#if said.open && !diff}
        <span class={["count flex-none text-center", said.blocking && "blocking"]} title={openTitle(said)}>{said.open}</span>
      {/if}
      <span class="commit-by">{when(commit.time)}</span>
      <span class="commit-by font-mono" title={commit.sha}>{commit.sha.slice(0, 7)}</span>
    {/snippet}
    {#if commit.merge}
      <p class="commit-head" title="What it brought in is in its own commits. By file shows it all"><GitMergeIcon size={14} strokeWidth={1.5} class="shrink-0" aria-label="A merge:" />{@render about()}</p>
    {:else}
      <button class="commit-head" aria-expanded={open} onclick={() => commits.press(part)}>
        {#if open}<ChevronDownIcon size={14} strokeWidth={1.5} class="shrink-0" />{:else}<ChevronRightIcon size={14} strokeWidth={1.5} class="shrink-0" />{/if}
        {@render about()}
      </button>
    {/if}
    {#if open}
      <div class="commit-files">
        {#each diff?.files ?? [] as file, i (file.path)}
          <CodeFileDiff {code} {file} at={from + i} {highlights} />
        {:else}
          <p class="text-xs text-chrome-muted">{diff ? "It changed no file." : "Reading the commit…"}</p>
        {/each}
      </div>
    {/if}
  </section>
{:else}
  <p class="py-8 text-center text-chrome-muted">No commits in this range. By file shows what changed.</p>
{/each}
{#if commits.more}
  <p class="text-chrome-muted">The first {parts.length} commits are here, {commits.more} later ones aren't: By file shows all that changed.</p>
{/if}

<style>
  .commit-head {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-height: 32px;
    padding: 0 10px 0 6px;
    border-radius: var(--radius);
    text-align: left;
    color: var(--chrome-fg);
  }
  button.commit-head:hover {
    background: var(--hover);
  }
  p.commit-head {
    color: var(--chrome-muted);
  }
  .commit-subject {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 600;
  }
  p .commit-subject {
    font-weight: 400;
  }
  .commit-by {
    flex: none;
    color: var(--chrome-muted);
    font-size: 11px;
  }
  .count.blocking {
    background: color-mix(in srgb, var(--chrome-accent) 18%, transparent);
    color: var(--chrome-fg);
  }
  .commit-files {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 6px 0 6px 12px;
  }
</style>

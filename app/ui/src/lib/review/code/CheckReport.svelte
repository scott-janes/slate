<script lang="ts">
  // Check's report on the code under review, when there is one: what it
  // counted, and how many of its findings wait.
  import type { CodeStore } from "./codeStore.svelte";

  interface Props {
    code: CodeStore;
    openPage: (path: string) => void;
  }
  let { code, openPage }: Props = $props();
  const report = $derived(code.review?.check);
  const waiting = $derived(code.findings.open.length);
</script>

{#if report}
  <footer class="code-check">
    <button class="btn btn-quiet btn-sm" title="Open check's report" onclick={() => openPage(report.path)}
      >{report.findings ? `check: ${report.findings.hard} hard, ${report.findings.soft} soft` : "check's report"}</button
    >
    {#if waiting}
      <button class="btn btn-quiet btn-sm" title="Go to the first finding to keep or dismiss" onclick={() => code.findings.show()}>{waiting} to decide</button>
    {/if}
  </footer>
{/if}

<style>
  .code-check {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    justify-content: space-between;
    padding: 4px 6px;
    border-top: var(--line);
  }
</style>

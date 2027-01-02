<script lang="ts">
  // The two ways a code review ends, in its header and after Hunks' last
  // change: Request changes (`gR`) and Approve (`gA`).
  import { pressing } from "../../press";
  import type { CodeStore } from "./codeStore.svelte";

  let { code }: { code: CodeStore } = $props();
</script>

<button
  class="btn btn-secondary btn-sm"
  data-action="code-review.request-changes"
  title="Send your open comments to the agent that built this (gR)"
  disabled={!!code.leaving}
  onclick={pressing("gR")}>Request changes{code.forAgent.length ? ` (${code.forAgent.length})` : ""} <kbd>gR</kbd></button
>
<button
  class="btn btn-primary btn-sm"
  data-action="code-review.approve"
  title="Move this {code.review?.entry.kind} to Done (gA)"
  disabled={!!code.leaving}
  onclick={pressing("gA")}>Approve <kbd>gA</kbd></button
>

<script lang="ts">
  // A changed file's path in its header: what it was called before, and its
  // folder calmer than its name.
  import type { CodeFile } from "../../api";
  import { dirOf, nameOf } from "./files";

  let { file }: { file: CodeFile } = $props();
</script>

<span class="code-file-path" title={file.path}>
  {#if file.old_path}<span class="text-chrome-muted">{`${file.old_path} → `}</span>{/if}<span class="text-chrome-muted">{dirOf(file.path)}</span>{nameOf(file.path)}
</span>

<style>
  .code-file-path {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: 12px/16px var(--font-mono);
    color: var(--chrome-fg);
  }
</style>

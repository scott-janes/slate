<script lang="ts">
  // A plan's Jira badge: its key and issue type, from the plan's own
  // frontmatter and `## Ticket` (slate never calls Jira). A click opens the
  // issue in the browser when the plan has its link.
  import { api, type Jira } from "../api";
  import { message } from "../pageSession.svelte";

  let { jira, report }: { jira: Jira; report: (error: string | null) => void } = $props();

  function open(e: MouseEvent) {
    // On a Board card: the card itself doesn't open.
    e.stopPropagation();
    if (jira.url) void api.openExternal(jira.url).catch((err) => report(message(err)));
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<span
  role={jira.url ? "link" : undefined}
  class="badge jira-badge"
  data-testid="jira"
  title={jira.url ? `Open ${jira.key} in the browser` : `Jira ${jira.key}`}
  onclick={open}
>
  <span class="jira-key">{jira.key}</span>{#if jira.type}<span class="text-chrome-muted">{jira.type}</span>{/if}
</span>

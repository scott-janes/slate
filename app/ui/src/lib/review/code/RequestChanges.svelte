<script lang="ts">
  // Request changes' box: what will be sent, and an optional note on the whole
  // change. ⌘↵ sends, <esc> closes the box and keeps the note.
  import { isCmd, keysHere } from "../../platform";
  import type { CodeStore } from "./codeStore.svelte";
  import { undecided } from "./findings";
  import { isBlank } from "./nit";

  interface Props {
    code: CodeStore;
    /** Gives the code review its keys back. */
    onclose: () => void;
  }
  let { code, onclose }: Props = $props();

  const many = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;
  const nits = $derived(code.forAgent.filter((c) => c.nit).length);
  const comments = $derived(code.forAgent.length - nits);
  /** Open, with the agent's answer last. */
  const answered = $derived(code.page.comments.filter((c) => !c.resolved && !c.for_agent && !undecided(c)).length);
  const findings = $derived(code.findings.open.length);
  const nothing = $derived(!code.forAgent.length && isBlank(code.changes.note));
  const sends = $derived([comments && many(comments, "comment"), nits && many(nits, "nit")].filter(Boolean).join(" and "));

  function cancel() {
    onclose();
    code.changes.cancel();
  }

  function send() {
    if (nothing) return;
    onclose();
    void code.changes.send();
  }

  function key(e: KeyboardEvent) {
    const sending = e.key === "Enter" && isCmd(e);
    if (e.key === "Escape" || sending) {
      e.preventDefault();
      e.stopPropagation();
      if (sending) send();
      else cancel();
    } else if (!e.metaKey && !e.ctrlKey && !e.altKey) e.stopPropagation();
  }
</script>

<div class="scrim z-40 flex items-start justify-center pt-[18vh]" role="presentation" onclick={cancel}>
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    role="dialog"
    aria-modal="true"
    aria-labelledby="request-title"
    aria-describedby="request-what"
    tabindex="-1"
    class="dialog w-[520px] overflow-hidden"
    onclick={(e) => e.stopPropagation()}
    onkeydown={key}
  >
    <header class="px-4 pt-4 pb-3">
      <h2 class="pane-title" id="request-title">Request changes</h2>
      <div class="mt-0.5 text-xs text-chrome-muted" id="request-what">
        <p>{sends ? `Sends ${sends} to the agent that built this.` : "No open comments to send: say here what to change."}</p>
        {#if nits}<p>It may leave a nit.</p>{/if}
        {#if answered}<p>{many(answered, "comment")} the agent has answered {answered === 1 ? "stays" : "stay"} open: reply to send {answered === 1 ? "it" : "them"} too.</p>{/if}
        {#if findings}<p>{many(findings, "finding")} of check's {findings === 1 ? "isn't" : "aren't"} sent: keep {findings === 1 ? "it" : "one"} to send it.</p>{/if}
      </div>
    </header>
    <div class="px-4 pb-3">
      <textarea
        class="field w-full resize-y"
        rows="4"
        aria-label="Note on the whole change"
        placeholder="Note on the whole change (optional)"
        bind:value={code.changes.note}
        {@attach (n) => n.focus()}
      ></textarea>
    </div>
    <footer class="flex items-center justify-end gap-2 border-t border-chrome-border px-4 py-3">
      <button class="btn btn-quiet" onclick={cancel}>Cancel <kbd aria-hidden="true">&lt;esc&gt;</kbd></button>
      <button class="btn btn-primary" disabled={nothing} onclick={send}>Send <kbd aria-hidden="true">{keysHere("⌘↵")}</kbd></button>
    </footer>
  </div>
</div>

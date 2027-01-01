<script lang="ts">
  // The box a comment or a reply of a code review is typed in. What is
  // typed is the store's draft, so closing the box (or losing it to a new
  // change) loses nothing. ⌘↵ saves it, <esc> closes the box.
  import { onMount } from "svelte";
  import { isCmd, keysHere } from "../../platform";
  import type { Box, CodeStore } from "./codeStore.svelte";

  interface Props {
    code: CodeStore;
    box: Box;
  }
  let { code, box }: Props = $props();

  let field: HTMLTextAreaElement;
  const empty = $derived(!code.draft.trim());

  onMount(() => field.focus());

  /** The view has the keys again once the box is gone. */
  const pane = () => field.closest<HTMLElement>("[data-pane]")?.focus({ preventScroll: true });

  function close() {
    pane();
    code.closeBox();
  }

  function save() {
    pane();
    void code.save().then(() => {
      // Not saved: on with the typing.
      if (code.box === box) field?.focus();
    });
  }

  function key(e: KeyboardEvent) {
    const saves = e.key === "Enter" && isCmd(e);
    if (!saves && e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    if (!saves) close();
    else if (!empty) save();
  }
</script>

<div class="comment-box">
  <textarea
    class="field w-full resize-y"
    rows="3"
    aria-label={box.label}
    placeholder={box.label}
    bind:this={field}
    bind:value={code.draft}
    onkeydown={key}
  ></textarea>
  <div class="mt-2 flex items-center gap-2">
    <button class="btn btn-primary btn-sm" disabled={empty || code.saving} onclick={save}>{"reply" in box ? "Reply" : "Comment"} <kbd>{keysHere("⌘↵")}</kbd></button>
    <button class="btn btn-quiet btn-sm" onclick={close}>Cancel <kbd>&lt;esc&gt;</kbd></button>
  </div>
</div>

<style>
  .comment-box {
    padding: 10px 12px;
  }
  .comment-box textarea {
    min-height: 72px;
  }
</style>

<script lang="ts">
  // Comments of a code review as a list to go to them from: what each is on,
  // and its first line.
  import { type Thread, whereOf } from "./threads";

  interface Props {
    label: string;
    threads: Thread[];
    onpick: (thread: Thread) => void;
  }
  let { label, threads, onpick }: Props = $props();

  const where = ({ location }: Thread) =>
    location === null ? "The whole change" : location.line === null ? location.path : `${location.path}, ${whereOf(location)}`;
</script>

<ul aria-label={label}>
  {#each threads as thread (thread.key)}
    <li>
      <button class="row thread-link" title="Go to this comment" onclick={() => onpick(thread)}>
        <span class="thread-at">{where(thread)}</span>
        <span class="w-full truncate"
          >{#if thread.comment.nit}<span class="pill mr-1.5">nit</span>{/if}{thread.comment.text.split("\n")[0]}</span
        >
      </button>
    </li>
  {/each}
</ul>

<style>
  .thread-link {
    height: auto;
    flex-direction: column;
    align-items: flex-start;
    gap: 0;
    padding-block: 6px;
  }
  .thread-at {
    width: 100%;
    overflow: hidden;
    color: var(--chrome-muted);
    font: 11px/16px var(--font-mono);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>

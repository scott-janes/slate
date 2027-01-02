<script lang="ts">
  // A file's diff in a code review. Inline: both line numbers, removed lines
  // above added ones. Side by side (`code.split`): as it was on the left, as
  // it is on the right. The changed words are marked, the code is coloured
  // once that is worked out (`highlight.svelte.ts`), and the unchanged lines
  // away from a change are folded into "Show 40 lines" gaps. The rows are made
  // when a part of them is first drawn (`Lazy.svelte`); the comments under a
  // row are always there, so their height is never guessed. Lines never wrap,
  // for the same reason: side by side both halves stay on screen, and one
  // scrollbar moves the text in both, so a narrow pane still shows them. A
  // click takes a line in hand; the line in hand, and the one under the mouse,
  // have a button to comment on them: in the left half on a removed line as it
  // was, on an unchanged one as it is. A symbol on a line as it is now is asked
  // about when the mouse rests on it (`hovers.svelte.ts`), and a cmd-click goes
  // to its definition (`definitions.svelte.ts`). `around` draws only the lines
  // around one hunk, or a few near each other (Hunks, Tour). What a repository
  // holds is shown as text, never as HTML.
  import PlusIcon from "@lucide/svelte/icons/plus";
  import UnfoldVerticalIcon from "@lucide/svelte/icons/unfold-vertical";
  import type { CodeFile } from "../../api";
  import { type InlineRow, type Row, inlineRows, sideBySide } from "../rows";
  import CodeText from "./CodeText.svelte";
  import Lazy from "./Lazy.svelte";
  import type { CodeStore } from "./codeStore.svelte";
  import type { Highlights } from "./highlight.svelte";
  import type { Around } from "./hunks.svelte";
  import { GAP, ROW, type Segment, heightOf, lineAt, pairOf, rowOfLine, widestOf } from "./segments";
  import { isCmd } from "../../platform";
  import { rowUnder, symbolAt } from "./symbol";
  import Threads from "./Threads.svelte";
  import type { Thread } from "./threads";

  interface Props {
    code: CodeStore;
    file: CodeFile;
    /** Its place in the change. */
    at: number;
    highlights: Highlights;
    /** What to draw of it; default: every hunk. */
    around?: Around | null;
  }
  let { code, file, at, highlights, around = null }: Props = $props();

  type Half = "old" | "now";
  /** A line as it is drawn: a row, or half of one. */
  type Line = Pick<InlineRow, "kind" | "hunk" | "text" | "pieces"> & { row: number; numbers: (number | "")[]; was: boolean; n: number; half?: Half };

  const split = $derived(code.split);
  const segments = $derived(around?.segments ?? code.segmentsAt(at));
  /** Which drawn row an inline row (a line) is in. */
  const drawn = (row: number) => (split ? pairOf(file, row) : row);
  /** What is said under each drawn row. */
  const said = $derived.by(() => {
    const all = new Map<number, Thread[]>();
    for (const [row, threads] of [...code.saidOn(at).rows].sort(([a], [b]) => a - b)) all.set(drawn(row), [...(all.get(drawn(row)) ?? []), ...threads]);
    return all;
  });
  const boxRow = $derived(code.boxRow(at));
  /** The hunk and the row in hand, when this file is. */
  const hunk = $derived(code.file === at ? code.hunk : null);
  const inHand = $derived(code.file === at ? code.row : null);
  /** The line under the mouse. */
  let hovered = $state<string | null>(null);
  /** The half a selection began in: it takes none of the other's text. */
  let selecting = $state<Half | null>(null);
  /** How far the text is scrolled sideways (px). */
  let aside = $state(0);

  // Read only inside a drawn part: a derived nobody reads isn't computed.
  const rows = $derived(inlineRows(file.base, file.head, file.hunks));
  const pairs = $derived(sideBySide(file.base, file.head, file.hunks));
  const before = $derived(highlights.of(file.old_path ?? file.path, file.base));
  const after = $derived(highlights.of(file.path, file.head));
  const marker = { same: " ", del: "-", add: "+" } as const;

  function inlineLine({ kind, hunk, n, old, text, pieces }: InlineRow, row: number): Line {
    const was = kind === "del";
    return { kind, hunk, text, pieces, row, was, n, numbers: was ? [n, ""] : [old ?? "", n] };
  }

  /** A half of a row side by side; null: nothing is there. */
  function halfLine({ hunk, left, right }: Row, half: Half): Line | null {
    const was = half === "old";
    const side = was ? left : right;
    if (!side) return null;
    const row = hunk === null ? rowOfLine(file, right!.n, false) : rowOfLine(file, side.n, was);
    return { kind: hunk === null ? "same" : was ? "del" : "add", hunk, text: side.text, pieces: side.pieces, row: row!, was, n: side.n, numbers: [side.n], half };
  }

  const shows = (s: Segment, row: number | null) => row !== null && drawn(row) >= s.from - 1 && drawn(row) < s.to;
  const keyOf = (line: { row: number | string; half?: string }) => `${line.row}${line.half ?? ""}`;
  const lineUnder = (e: Event) => rowUnder(e)?.dataset;
  function hover(e: MouseEvent) {
    const line = lineUnder(e);
    hovered = line?.row ? keyOf({ row: line.row, half: line.half }) : null;
  }
  const answers = $derived(code.hovers.answers(file));
  /** The symbol under the mouse, on a line as it is now. */
  function pointedAt(e: MouseEvent) {
    const under = answers ? lineUnder(e) : undefined;
    const line = under?.row && under.half !== "old" ? lineAt(file, Number(under.row)) : null;
    const symbol = line && !line.old ? symbolAt(e) : null;
    return line && symbol && { spot: { path: file.path, line: line.n, column: symbol.column }, box: symbol.box };
  }
  function point(e: MouseEvent) {
    const on = e.buttons ? null : pointedAt(e);
    code.hovers.over(on?.spot ?? null, on?.box);
  }
  function click(e: MouseEvent) {
    const row = lineUnder(e)?.row;
    // Not at the end of selecting some of the text.
    if (row && (getSelection()?.isCollapsed ?? true)) code.goToLine(at, Number(row));
    const on = isCmd(e) ? pointedAt(e) : null;
    if (on) void code.definitions.go(on.spot);
  }
  function comment(row: number) {
    code.goToLine(at, row);
    code.comment();
  }
</script>

{#snippet drawLine(line: Line)}
  {const held = $derived(line.row === inHand)}
  <div
    class={["code-row", line.half, line.kind !== "same" && line.kind, line.hunk !== null && line.hunk === hunk && "current", held && "in-hand"]}
    data-kind={line.kind}
    data-row={line.row}
    data-half={line.half}
    data-in-hand={held ? "" : undefined}
  >
    <!-- An unchanged line in hand is in both halves: one button will do. -->
    {#if hovered === keyOf(line) || (held && !(line.was && line.kind === "same"))}
      <button
        class="code-add"
        aria-label="Comment on this line"
        title="Comment on this line (c)"
        data-action="code-review.comment"
        onclick={(e) => {
          e.stopPropagation();
          comment(line.row);
        }}><PlusIcon size={12} strokeWidth={2.5} aria-hidden="true" /></button
      >
    {/if}
    {#each line.numbers as n, i (i)}<span class="code-n">{n}</span>{/each}
    <span class="code-mark">{marker[line.kind]}</span>
    <span class="code-clip"><CodeText text={line.text} pieces={line.pieces} tints={(line.was ? before : after).lines[line.n - 1]} /></span>
  </div>
{/snippet}

<div
  class={["code-rows", split && "split"]}
  role="group"
  aria-label="Changes in {file.path}"
  style:--code-row="{ROW}px"
  style:--code-gap="{GAP}px"
  style:--code-widest={split ? `${widestOf(file, around ? [{ kind: "gap", from: 0, to: around.from }, { kind: "gap", from: around.to, to: Infinity }] : segments)}ch` : undefined}
  style:--code-aside="{aside}px"
  onscroll={(e) => (aside = e.currentTarget.scrollLeft)}
>
  <div class="code-wide">
    <!-- The keys move the line in hand (`j` `k`): a click is the mouse's way. -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions, a11y_mouse_events_have_key_events -->
    <div
      class={["code-lines", selecting && `from-${selecting}`]}
      onclick={click}
      onmousedown={(e) => (selecting = (lineUnder(e)?.half as Half | undefined) ?? null)}
      onmouseover={hover}
      onmousemove={point}
      onmouseleave={() => {
        hovered = null;
        code.hovers.over(null);
      }}
    >
      {#each segments as s (`${split ? "split" : "inline"}:${s.kind}:${s.from}`)}
        {#if s.kind === "gap"}
          <button class="code-gap" onclick={() => code.showMore(file, { gap: s })}>
            <UnfoldVerticalIcon size={12} strokeWidth={1.5} aria-hidden="true" /> Show {s.to - s.from} unchanged lines
          </button>
        {:else}
          <Lazy height={heightOf(s)} now={shows(s, inHand) || (code.kept?.file === at && shows(s, code.kept.row))}>
            {#if split}
              {#each pairs.slice(s.from, s.to) as pair, i (i)}
                <div class="code-pair">
                  {#each ["old", "now"] as const as half (half)}
                    {const line = $derived(halfLine(pair, half))}
                    {#if line}{@render drawLine(line)}{:else}<div class={["code-row none", half]}></div>{/if}
                  {/each}
                </div>
              {/each}
            {:else}
              {#each rows.slice(s.from, s.to) as row, i (i)}
                {@render drawLine(inlineLine(row, s.from + i))}
              {/each}
            {/if}
          </Lazy>
          {const under = $derived(said.get(s.to - 1))}
          {const box = $derived(boxRow !== null && drawn(boxRow) === s.to - 1 ? code.box : null)}
          {#if under || box}
            <div class="code-said"><Threads {code} threads={under ?? []} {box} /></div>
          {/if}
        {/if}
      {/each}
    </div>
  </div>
</div>

<style>
  .code-rows {
    container-type: inline-size;
    overflow-x: auto;
    font: 12.5px / var(--code-row) var(--font-mono);
  }
  /* As wide as the longest line, so a changed line's colour reaches its end. */
  .code-wide {
    width: max-content;
    min-width: 100%;
  }
  .code-row {
    position: relative;
    display: flex;
    /* Clear of the file's header, which stays on top. */
    scroll-margin: 44px 0 24px;
    height: var(--code-row);
    white-space: pre;
    tab-size: 4;
  }
  .code-n {
    width: 44px;
    flex: none;
    padding-right: 8px;
    text-align: right;
    color: var(--chrome-muted);
    user-select: none;
  }
  .code-mark {
    width: 18px;
    flex: none;
    text-align: center;
    user-select: none;
  }
  /* Side by side: as much wider than the screen as the longest line is than its half (62px are the number and the mark), so there is
     that much to scroll, while the lines stay and only their text moves. */
  .split .code-wide {
    width: calc(100cqw + max(0px, var(--code-widest) + 78px - 50cqw));
  }
  .split .code-lines {
    position: sticky;
    left: 0;
    width: 100cqw;
  }
  .code-pair {
    display: flex;
  }
  .code-pair .code-row {
    width: 50%;
    flex: none;
  }
  .code-pair .code-row.old {
    border-right: var(--line);
  }
  .code-pair .code-row.none {
    background: var(--chrome-sidebar);
  }
  .code-pair .code-clip {
    flex: 1;
    min-width: 0;
    overflow: clip;
  }
  .code-pair .code-clip > :global(.code-text) {
    display: inline-block;
    transform: translateX(calc(-1 * var(--code-aside)));
  }
  .from-old .now,
  .from-now .old {
    user-select: none;
  }
  .code-row.del {
    background: color-mix(in srgb, var(--diff-del) 16%, transparent);
  }
  .code-row.del .code-mark {
    color: var(--diff-del);
  }
  .code-row.add {
    background: color-mix(in srgb, var(--diff-add) 13%, transparent);
  }
  .code-row.add .code-mark {
    color: var(--diff-add);
  }
  .code-row.current {
    box-shadow: inset 3px 0 0 var(--diff-change);
  }
  .code-row.in-hand {
    outline: 1px solid color-mix(in srgb, var(--chrome-accent) 55%, transparent);
    outline-offset: -1px;
  }
  .code-add {
    position: absolute;
    top: 1px;
    left: 4px;
    display: grid;
    width: 18px;
    height: 18px;
    place-items: center;
    border-radius: 4px;
    background: var(--chrome-accent);
    color: var(--chrome-accent-fg);
  }
  /* As wide as what is on screen, and staying there, however long the lines are. */
  .code-said {
    position: sticky;
    left: 0;
    width: 100cqw;
    border-block: var(--line);
    background: var(--chrome-bg);
  }
  .code-gap {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    height: var(--code-gap);
    padding-left: 30px;
    background: var(--hover);
    color: var(--chrome-muted);
    font: 11px / var(--code-gap) var(--font-ui);
  }
  .code-gap:hover {
    background: var(--select);
    color: var(--chrome-fg);
  }
</style>

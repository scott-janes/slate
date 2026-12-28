<script lang="ts">
  // The rendered Page beside (or instead of) the editor. Re-renders as the
  // text changes; then Mermaid blocks are drawn and code is highlighted,
  // each loaded only when the Page has such a block. Ticking a task asks
  // the app (`ontoggle`) to tick it through the core; the box itself only
  // changes when the new text comes back. Clicking a `[[wiki link]]` or a
  // relative `.md` link opens that Page (`onopen`); a `slate://` link goes
  // to `onslate` and an http(s) or mailto link to `onexternal` (the
  // default browser); nothing else navigates. Local images (`data-image`)
  // are read through the core as `data:` URLs (see images.ts).
  import { api, type ThemeId } from "./api";
  import { renderMermaid } from "./diagrams";
  import { highlight } from "./highlight";
  import { resolveRelative } from "./links";
  import { lineOf, renderMarkdown } from "./markdown";
  import { blockAtLine } from "./scrollsync";
  import { theme as themeOf } from "./themes";

  interface Props {
    text: string;
    theme: ThemeId;
    /** The font in use (as SettingsView.font). */
    font: string;
    /** Tick or untick the task on 1-based `line`, which reads `lineText`. */
    ontoggle: (line: number, lineText: string) => void;
    /** The Page shown (relative links resolve from its folder). */
    path?: string | null;
    /** The Space the Page is in, for reading its images. */
    space?: string | null;
    /** The Space's Pages, so links to others show as missing. */
    pages?: readonly string[];
    /** A link to the Page at Space-relative `path` was clicked. */
    onopen?: (path: string) => void;
    /** A `slate://` link was clicked. */
    onslate?: (link: string) => void;
    /** An http(s) or mailto link was clicked. */
    onexternal?: (url: string) => void;
    /** Inside another scrolling pane (the picker's): it neither fills nor scrolls itself. */
    embedded?: boolean;
    /** A code block or diagram was redrawn (what a host marked in it is gone). */
    onredraw?: () => void;
  }

  let { text, theme, font, ontoggle, path = null, space = null, pages, onopen, onslate, onexternal, embedded = false, onredraw }: Props = $props();

  let host: HTMLElement;
  const html = $derived(renderMarkdown(text, pages));

  // Finished work, so re-rendering on each keystroke doesn't redo or flash it.
  const highlighted = new Map<string, string | null>();
  const diagrams = new Map<string, { svg?: string; error?: string }>();
  /** Images read through the core, by Space, Page and link: a `data:` URL or why not. */
  const images = new Map<string, Promise<{ url?: string; error?: string }>>();

  $effect(() => {
    // Rerun when the HTML (or, for diagrams, the theme or font) changes.
    void html;
    const tokens = themeOf(theme).tokens;
    const fontNow = font;
    const themeNow = theme;
    for (const pre of host.querySelectorAll<HTMLElement>("pre.code-block")) {
      void highlightBlock(pre);
    }
    for (const block of host.querySelectorAll<HTMLElement>(".mermaid-block")) {
      void drawDiagram(block, `${themeNow}\u0000${fontNow}\u0000${block.dataset.source ?? ""}`, tokens, fontNow);
    }
    const spaceNow = space;
    const pathNow = path;
    for (const img of host.querySelectorAll<HTMLImageElement>("img[data-image]")) {
      if (spaceNow && pathNow) void showImage(img, spaceNow, pathNow, img.dataset.image ?? "");
    }
  });

  async function showImage(img: HTMLImageElement, spaceNow: string, pathNow: string, link: string) {
    const key = `${spaceNow}\u0000${pathNow}\u0000${link}`;
    if (!images.has(key)) {
      images.set(
        key,
        api.pageImage(spaceNow, pathNow, link).then(
          (url) => ({ url }),
          (e) => ({ error: e instanceof Error ? e.message : String(e) }),
        ),
      );
    }
    const done = await images.get(key)!;
    if (!img.isConnected) return;
    if (done.url) img.src = done.url;
    else {
      img.classList.add("missing-image");
      img.title = done.error ?? "";
    }
  }

  async function highlightBlock(pre: HTMLElement) {
    const code = pre.querySelector("code");
    const lang = pre.dataset.lang ?? "";
    if (!code || !lang) return;
    const key = `${lang}\u0000${code.textContent ?? ""}`;
    if (!highlighted.has(key)) {
      try {
        highlighted.set(key, await highlight(code.textContent ?? "", lang));
      } catch {
        highlighted.set(key, null);
      }
    }
    const result = highlighted.get(key);
    if (result != null && code.isConnected) {
      code.innerHTML = result;
      pre.dataset.highlighted = "";
      onredraw?.();
    }
  }

  async function drawDiagram(
    block: HTMLElement,
    key: string,
    tokens: ReturnType<typeof themeOf>["tokens"],
    fontNow: string,
  ) {
    if (!diagrams.has(key)) {
      try {
        diagrams.set(key, { svg: await renderMermaid(block.dataset.source ?? "", tokens, fontNow) });
      } catch (e) {
        diagrams.set(key, { error: e instanceof Error ? e.message : String(e) });
      }
    }
    const done = diagrams.get(key)!;
    if (!block.isConnected) return;
    if (done.svg) {
      block.innerHTML = done.svg;
      block.dataset.rendered = "";
      onredraw?.();
    } else {
      const note = document.createElement("p");
      note.className = "mermaid-error";
      note.setAttribute("role", "note");
      note.textContent = `Mermaid: ${done.error}`;
      block.querySelector(".mermaid-error")?.remove();
      block.prepend(note);
    }
  }

  function click(e: MouseEvent) {
    const target = e.target as HTMLElement;
    if (target instanceof HTMLInputElement && target.classList.contains("task-box")) {
      // The core decides; the box follows the text it writes.
      e.preventDefault();
      const line = Number(target.dataset.line);
      ontoggle(line, lineOf(text, line));
      return;
    }
    // Links must not navigate the app's window away.
    const link = target.closest("a");
    if (!link) return;
    e.preventDefault();
    const href = link.getAttribute("href") ?? "";
    if (link.classList.contains("wiki-link")) {
      if (link.dataset.page) onopen?.(link.dataset.page);
    } else if (href.startsWith("slate://")) onslate?.(href);
    else if (/^(https?:\/\/|mailto:)/i.test(href)) onexternal?.(href);
    else {
      const page = path && resolveRelative(path, href);
      if (page) onopen?.(page);
    }
  }

  /** Scrolls so the block holding 1-based `line` is at the top. */
  export function scrollToLine(line: number) {
    const block = blockAtLine(Array.from(host.querySelectorAll<HTMLElement>("[data-line]")), line);
    if (!block) {
      host.scrollTop = 0;
      return;
    }
    host.scrollTop += block.getBoundingClientRect().top - host.getBoundingClientRect().top;
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<article
  class={["preview outline-none", !embedded && "h-full overflow-y-auto"]}
  aria-label="Preview"
  tabindex="-1"
  data-testid="preview"
  bind:this={host}
  onclick={click}
>
  {@html html}
</article>

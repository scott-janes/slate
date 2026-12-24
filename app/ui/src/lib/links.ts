// Links between Pages, as the preview and the editor follow them: a wiki
// link (`[[Page]]`, `[[folder/Page#heading|text]]`) names a Page by its
// Space-relative name; a markdown link to a relative `.md` file names one
// relative to the linking Page's folder. slate-core's rules (`wiki.rs`
// `link_targets`), kept in step by testing both on the format doc's
// `link-targets` example; the preview and `gd` need them synchronously, so
// they aren't asked of the core over IPC.

/** The Page path a wiki link's inside (`Page#heading|text`) names: `Page.md`. */
export function wikiPath(inner: string): string | null {
  const target = inner.split("|")[0].split("#")[0].trim().replace(/\.md$/, "");
  return target ? `${target}.md` : null;
}

/** The Space-relative path a markdown link's `href` names from the Page at `from`; null if it isn't a relative `.md` link or leaves the Space. */
export function resolveRelative(from: string, href: string): string | null {
  let dest = href.trim().replace(/^<(.*)>$/, "$1").split("#")[0];
  if (!dest || dest.startsWith("/") || /^[a-z][a-z0-9+.-]*:/i.test(dest) || !dest.endsWith(".md")) return null;
  try {
    dest = decodeURIComponent(dest);
  } catch {
    return null;
  }
  const parts = from.split("/").slice(0, -1);
  for (const part of dest.split("/")) {
    if (part === "" || part === ".") continue;
    if (part === "..") {
      if (!parts.length) return null;
      parts.pop();
    } else parts.push(part);
  }
  return parts.join("/");
}

/** The Page the link under 0-based `column` of `line` names, from the Page at `from`; null if there is none. */
export function linkAt(line: string, column: number, from: string): string | null {
  for (const m of line.matchAll(/\[\[([^[\]]+)\]\]/g)) {
    if (column >= m.index && column < m.index + m[0].length) return wikiPath(m[1]);
  }
  for (const m of line.matchAll(/\[[^\]]*\]\(([^)]+)\)/g)) {
    if (column >= m.index && column < m.index + m[0].length) return resolveRelative(from, m[1]);
  }
  return null;
}

// Format (`SPC b f`, the WRITE header's Format): a Page tidied by
// prettier's markdown formatter (`proseWrap: preserve`, so prose lines stay
// as written). Prettier is loaded the first time it is used, kept out of the
// start-up chunks like Shiki and Mermaid. The frontmatter is put back byte
// for byte; prettier leaves `<!-- claude: -->` comments as they are.

/** The frontmatter block (`---` … `---` and its line end) a Page starts with, if any. */
function frontmatter(text: string): string {
  const m = /^---\r?\n[\s\S]*?\r?\n---(?:\r?\n|$)/.exec(text);
  return m ? m[0] : "";
}

/** `text` (a whole Page) formatted: the body by prettier, the frontmatter untouched. */
export async function formatPage(text: string): Promise<string> {
  const [{ format }, markdown] = await Promise.all([import("prettier/standalone"), import("prettier/plugins/markdown")]);
  const head = frontmatter(text);
  const body = text.slice(head.length);
  const tidy = await format(body, { parser: "markdown", plugins: [markdown], proseWrap: "preserve" });
  if (!head) return tidy;
  return tidy ? `${head}\n${tidy}` : head;
}

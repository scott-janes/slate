// The plan "Copy next" continues a grill on once a round is answered: its
// `plan.md` beside the `grill/` folder, or beside the round itself.

/** The plan.md of the round at `round` (Space-relative) among `pages`, or null. */
export function planOfRound(round: string, pages: readonly string[]): string | null {
  const dir = round.split("/").slice(0, -1);
  const candidates = [[...dir.slice(0, -1), "plan.md"], [...dir, "plan.md"]]
    .filter((parts) => parts.length > 1 || dir.length === 0)
    .map((parts) => parts.join("/"));
  return candidates.find((p) => pages.includes(p)) ?? null;
}

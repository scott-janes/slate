// WCAG 2.x contrast between two `#rrggbb` colours (1 to 21), for the
// themes' contrast test.

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** The contrast ratio of `a` against `b`. */
export function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

function hex(n: number): string {
  return Math.round(Math.max(0, Math.min(255, n)))
    .toString(16)
    .padStart(2, "0");
}

/** `a` mixed `amount` (0 to 1) of the way to `b`, in sRGB. */
export function mix(a: string, b: string, amount: number): string {
  const ch = (c: string, i: number) => parseInt(c.slice(i, i + 2), 16);
  return `#${[1, 3, 5].map((i) => hex(ch(a, i) + (ch(b, i) - ch(a, i)) * amount)).join("")}`;
}

/**
 * `color` moved toward `toward` (black or white) in small steps until it
 * reaches `ratio` against every one of `against`; unchanged if it does
 * already.
 */
export function readable(color: string, against: string[], toward: string, ratio = 4.5): string {
  const ok = (c: string) => against.every((bg) => contrast(c, bg) >= ratio);
  for (let step = 0; step <= 50; step++) {
    const c = mix(color, toward, step / 50);
    if (ok(c)) return c;
  }
  return toward;
}

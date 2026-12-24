// Mermaid diagrams for the preview. mermaid.js is loaded on first use (only
// when a Page has a ```mermaid block) and draws with the theme's Mermaid
// tokens and the chosen font.
import { fontStack, type ThemeTokens } from "./themes";

let next = 0;

/** The SVG for Mermaid `source`, in `tokens`' colours and font `font`. */
export async function renderMermaid(source: string, tokens: ThemeTokens, font: string): Promise<string> {
  const { default: mermaid } = await import("mermaid");
  const { svg } = await mermaid.render(`slate-mermaid-${next++}`, source, {
    config: {
      securityLevel: "strict",
      theme: "base",
      themeVariables: { ...tokens.mermaid, darkMode: tokens.dark, fontFamily: fontStack(font) },
    },
  });
  return svg;
}

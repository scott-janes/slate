// Copy link (SPC y, the palette) and Copy for Claude (SPC c) for one
// window: both act on the Page open in WRITE. Copy link gives the Page a
// uid through the core if it has none (a core edit, so it shows in place),
// then copies its stable `slate://` link; Copy for Claude saves the Page,
// then copies the core's `/sw:` command for it.
import { type AppMode, api } from "./api";
import { message, type PageSession } from "./pageSession.svelte";

export interface CopyHost {
  session: Pick<PageSession, "coreEdit" | "flush" | "page">;
  space(): string | null;
  mode(): AppMode;
  /** Shows an error, or clears it with null. */
  report(error: string | null): void;
  /** Says what was copied. */
  notice(text: string): void;
}

export function createCopyActions(host: CopyHost) {
  /** The open Page, or null (and says so) when none is open in WRITE. */
  function pageToCopy(what: "link" | "for Claude"): { space: string; path: string } | null {
    const space = host.space();
    const path = host.session.page?.path;
    if (!space || !path) {
      host.report(`Open a Page to copy ${what === "link" ? "its link" : "it for Claude"}`);
      return null;
    }
    if (host.mode() !== "write") {
      host.report(`Copy ${what} works on the Page open in WRITE (SPC 1)`);
      return null;
    }
    return { space, path };
  }

  async function copied(text: string) {
    await api.setClipboardText(text);
    host.report(null);
    host.notice(`Copied: ${text}`);
  }

  return {
    async copyLink() {
      const page = pageToCopy("link");
      if (!page) return;
      try {
        const link = await host.session.coreEdit([page.path], () => api.copyLink(page.space, page.path));
        if (link !== undefined) await copied(link);
      } catch (e) {
        host.report(message(e));
      }
    },

    async copyForClaude() {
      const page = pageToCopy("for Claude");
      if (!page) return;
      try {
        await host.session.flush();
        await copied(await api.forClaude(page.space, page.path));
      } catch (e) {
        host.report(message(e));
      }
    },
  };
}

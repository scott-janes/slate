// What a symbol is, shown when the mouse rests on it in the code review that
// is open: the app starts the language servers of the change's files when it
// opens, and stops them when it closes (slate-core `lsp.rs`). They know the
// code as it is at the review's last commit, so only the new side is asked
// about, and of a commit's files those no later one changed. A server that
// isn't installed, or doesn't run, is said once, until the window closes, and so
// is why slate couldn't make a checkout at that commit; that there is none shows
// in the toolbar.
import { api, type CodeFile, type CodeServers, type HoverPart, type MissingServer } from "../../api";
import { latest } from "../../latest";
import { message } from "../../pageSession.svelte";
import type { CodeDeps, CodeStore } from "./codeStore.svelte";

/** How long (ms) the mouse rests on a symbol before it is asked about. */
const REST = 300;
/** How long (ms) the tip stays after the mouse left: time to go into it. */
const LINGER = 250;

/** A symbol: the start of its word on a line (from 1) of a file as it is now. */
export interface Spot {
  path: string;
  line: number;
  column: number;
}

/** What is shown, beside the symbol at `box` on screen. */
export interface Tip {
  spot: Spot;
  parts: HoverPart[];
  box: DOMRect;
}

const extensions = (server: MissingServer) => server.extensions.map((e) => `.${e}`).join(", ");

function missing(server: MissingServer): string {
  const files = extensions(server);
  if (server.program === server.name)
    return `Install ${server.name} to see types in ${files} files here, and open the code review again. Settings → Agents → Language servers switches it off`;
  return `\`${server.program}\` isn't on this computer, so there are no types in ${files} files here: it is ${server.name}'s command in Settings → Agents → Language servers`;
}

export class Hovers {
  tip = $state.raw<Tip | null>(null);
  /** The last symbol the mouse was on: the one in hand for `gd`, when it is on the line in hand. */
  pointed: Spot | null = null;
  private servers = $state.raw<CodeServers | null>(null);
  private paths = $derived(new Set(this.servers?.paths));
  /** The symbol the mouse is on. */
  private on: string | null = null;
  private resting: ReturnType<typeof setTimeout> | undefined;
  private lingering: ReturnType<typeof setTimeout> | undefined;
  /** What was asked, by symbol: each once. */
  private asked = new Map<string, Promise<HoverPart[]>>();
  private told = new Set<string>();
  private opens = latest();

  constructor(
    private code: CodeStore,
    private deps: CodeDeps,
  ) {}

  /** The commit no checkout is at, so there is no hover. */
  get noCheckout(): string | null {
    return this.servers?.no_checkout ?? null;
  }

  /** Whether `file`, as it is shown, is what a server knows. */
  answers(file: CodeFile): boolean {
    return this.paths.has(file.path) && this.code.review?.diff.files.find((f) => f.path === file.path)?.head === file.head;
  }

  /** The change that is open was read: its servers start, and those of the one before stop. */
  async open(): Promise<void> {
    const [space, path] = [this.deps.space(), this.code.selected];
    const newest = this.reset();
    if (!space || !path) return;
    try {
      const servers = await api.openCodeServers(space, path, this.code.whole);
      if (!newest()) return;
      this.servers = servers;
      for (const server of servers.missing) this.tell(missing(server), this.deps.notice);
      const why = servers.no_checkout_why;
      if (why) this.tell(`slate couldn't make a checkout of ${servers.no_checkout} for the language server, so there is no hover: ${why}`, this.deps.report);
    } catch (e) {
      if (newest()) this.tell(message(e), this.deps.report);
    }
  }

  close(): void {
    this.reset();
    api.closeCodeServers().catch((e) => this.deps.report(message(e)));
  }

  private reset(): () => boolean {
    this.hide();
    this.pointed = null;
    this.servers = null;
    this.asked.clear();
    return this.opens.start();
  }

  /** The mouse is on a symbol (at `box`), or on none. */
  over(spot: Spot | null, box?: DOMRect): void {
    const key = spot && `${spot.path}:${spot.line}:${spot.column}`;
    if (key === this.on) return;
    this.on = key;
    if (spot) this.pointed = spot;
    clearTimeout(this.resting);
    if (this.tip) this.leave();
    if (spot && box) this.resting = setTimeout(() => void this.show(key!, spot, box), REST);
  }

  private async show(key: string, spot: Spot, box: DOMRect): Promise<void> {
    const parts = await this.ask(key, spot);
    if (this.on !== key || !parts.length) return;
    this.stay();
    this.tip = { spot, parts, box };
  }

  private ask(key: string, { path, line, column }: Spot): Promise<HoverPart[]> {
    const before = this.asked.get(key);
    if (before) return before;
    const asked: Promise<HoverPart[]> = api
      .codeHover(path, line, column)
      .catch((e) => {
        this.tell(message(e), this.deps.report);
        return [];
      })
      .then((parts) => {
        // It may have more to say later: a server reads the repository first.
        if (!parts.length && this.asked.get(key) === asked) this.asked.delete(key);
        return parts;
      });
    this.asked.set(key, asked);
    return asked;
  }

  /** The mouse left the symbol, or the tip. */
  leave(): void {
    clearTimeout(this.lingering);
    this.lingering = setTimeout(() => (this.tip = null), LINGER);
  }

  /** The mouse is in the tip: it stays. */
  stay(): void {
    clearTimeout(this.lingering);
  }

  /** At once: <esc>, or what it is beside moved. */
  hide(): void {
    clearTimeout(this.resting);
    clearTimeout(this.lingering);
    this.on = null;
    this.tip = null;
  }

  private tell(text: string, by: (text: string) => void): void {
    if (this.told.has(text)) return;
    this.told.add(text);
    by.call(this.deps, text);
  }
}

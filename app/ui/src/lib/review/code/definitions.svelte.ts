// Going to where a symbol is defined, in the code review that is open: a
// cmd-click on it, `gd`, or the button beside what hover says of it. slate-core
// (`lsp.rs`) asks the language server, and gives the file as it is at the
// review's last commit; it opens over the review, which stays as it is under
// it, and from there one can go on. Each step back shows what was there before.
import { api } from "../../api";
import { latest } from "../../latest";
import { message } from "../../pageSession.svelte";
import type { CodeDeps, CodeStore } from "./codeStore.svelte";
import type { Spot } from "./hovers.svelte";
import { lineAt } from "./segments";

/** A file opened at a definition (`FileView.svelte`). */
export interface Opened {
  path: string;
  /** From 1. */
  line: number;
  text: string;
  /** Whether its symbols can be asked about. */
  answers: boolean;
  /** The symbol gone from: in hand again on the way back. */
  from: Spot;
}

const same = (a: Spot, b: Spot) => a.path === b.path && a.line === b.line && a.column === b.column;

export class Definitions {
  /** The files opened, each from the one before; the last one shows. */
  views = $state.raw<Opened[]>([]);
  private asks = latest();

  constructor(
    private code: CodeStore,
    private deps: CodeDeps,
  ) {}

  get shown(): Opened | null {
    return this.views.at(-1) ?? null;
  }

  /** The symbol `gd` is about: the one hover shows, else the last one pointed at, in the file opened or on the line in hand. */
  private inHand(): Spot | null {
    const { tip, pointed } = this.code.hovers;
    if (tip) return tip.spot;
    if (!pointed || this.shown) return pointed;
    const file = this.code.files[this.code.file];
    const line = file && this.code.row !== null ? lineAt(file, this.code.row) : null;
    const on = line && !line.old && file.path === pointed.path && line.n === pointed.line && this.code.hovers.answers(file);
    return on ? pointed : null;
  }

  /** Opens the file `spot` is defined in, at the line. */
  async go(spot = this.inHand()): Promise<void> {
    if (!spot) return this.deps.notice(this.whyNone());
    const newest = this.asks.start();
    try {
      const found = await api.codeDefinition(spot.path, spot.line, spot.column);
      if (!newest()) return;
      if (found.kind === "unknown") return this.deps.notice("No definition found. If the code review was just opened, the language server may still be reading the repo");
      if (found.kind === "outside") return this.deps.notice("That is defined outside this repo's code (the standard library, a package or a generated file), which slate doesn't open");
      if (same(found, spot)) return this.deps.notice("This is its definition");
      const { path, line, text, answers } = found;
      this.show([...this.views, { path, line, text, answers, from: spot }], null);
    } catch (e) {
      if (newest()) this.deps.report(message(e));
    }
  }

  /** What there is to do when no symbol is in hand. */
  private whyNone(): string {
    const file = this.code.files[this.code.file];
    const answers = this.shown ? this.shown.answers : file && this.code.hovers.answers(file);
    if (answers) return `Point at a name ${this.shown ? "" : "on the line in hand "}first, then press gd`;
    return "No language server answers for this file here, so there are no definitions to go to";
  }

  /** To the file before, or the code review. */
  back(): void {
    const { shown } = this;
    if (shown) this.show(this.views.slice(0, -1), shown.from);
  }

  private show(views: Opened[], pointed: Spot | null): void {
    this.asks.start();
    this.code.hovers.hide();
    this.code.hovers.pointed = pointed;
    this.views = views;
  }

  /** The review closed, or shows another change. */
  reset(): void {
    this.asks.start();
    if (this.views.length) this.views = [];
  }
}

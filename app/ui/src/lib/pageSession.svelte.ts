// The Page open in a window: opening and closing it, saving as you type,
// changes made outside slate, the conflict between them, and ticking tasks
// from the preview.
//
// A save is based on the text the app last knew was on disk; the core
// refuses it if the disk has something else by then, and that is a
// conflict like an outside change arriving while there are unsaved edits:
// the edits stay in the editor, saving waits, and the notice offers
// "Reload from disk" or "Keep my edits". Either button first keeps the
// side it drops in the Space's data folder, and says where.
import { api, type PageChange } from "./api";
import { SAVE_DELAY_MS, createAutosave, type Autosave } from "./autosave";
import type Editor from "./Editor.svelte";

/**
 * How long opening another Page waits for the open one's save. A save waits
 * for the disk, which can take seconds on a slow one; then it goes on behind
 * the next Page.
 */
export const SAVE_WAIT_MS = 300;

type EditorPane = ReturnType<typeof Editor>;

export interface PageText {
  path: string;
  text: string;
}

/** What the session needs from the window around it. */
export interface PageSessionHost {
  /** This window's Space now; null until it has loaded. */
  space(): string | null;
  /** The editor showing the Page, once it is on screen. */
  editor(): EditorPane | undefined;
  /** Shows an error, or clears it with null. */
  report(error: string | null): void;
  /** Shows a notice (a toast): where a dropped side was kept, a Page gone outside slate. */
  notice(text: string): void;
  /** slate wrote the Page (its git state may have changed). */
  wrote(): void;
}

/** A core edit under way, as the editor keeps it. */
interface CoreEdit {
  edit: ReturnType<EditorPane["startCoreEdit"]>;
}

export const message = (e: unknown) => (typeof e === "string" ? e : e instanceof Error ? e.message : String(e));

export class PageSession {
  /** The open Page as opened: a new object means a newly opened Page. */
  page = $state<PageText | null>(null);
  /** The open Page's text as it is in the editor now (the preview shows it). */
  liveText = $state("");
  saveState = $state<"saved" | "unsaved" | "saving">("saved");
  /** The open Page changed on disk while it had unsaved edits: the disk's text. */
  conflict = $state<PageText | null>(null);

  readonly #host: PageSessionHost;
  readonly #autosave: Autosave;
  /** The open Page's Space and its text as the app last knew it on disk (read, saved or written by the core). */
  #synced: (PageText & { space: string }) | null = null;
  /**
   * The core edits under way on the open Page. Each starts from `#synced`'s
   * text, whatever is saved meanwhile (a Build may wait for the Git server):
   * from an older one, what was saved since would be put in twice.
   */
  readonly #inFlight = new Set<CoreEdit>();
  /** Pages left while their last edits were still being saved, by path: as `#synced` was for them. */
  readonly #leaving = new Map<string, PageText & { space: string }>();

  constructor(host: PageSessionHost) {
    this.#host = host;
    this.#autosave = createAutosave(
      (path, text) => this.#save(path, text),
      SAVE_DELAY_MS,
      (e) => {
        this.saveState = "unsaved";
        this.#host.report(`Couldn't save: ${message(e)}`);
      },
    );
  }

  /** The open Page has a conflict waiting: the banner shows. */
  get conflictShown(): boolean {
    return !!this.page && this.conflict?.path === this.page.path;
  }

  /** The editor's text now (what Keep my edits would save). */
  get bufferText(): string {
    return this.#host.editor()?.text() ?? this.liveText;
  }

  /** True, with a reminder shown, while the conflict notice waits for a choice. */
  blockedByConflict(): boolean {
    if (!this.conflict) return false;
    this.#host.report(`First choose "Reload from disk" or "Keep my edits" for ${this.conflict.path}`);
    return true;
  }

  /** Saves pending edits now, waiting for any save under way. */
  flush(): Promise<void> {
    return this.#autosave.flush();
  }

  /** Opens the Page at `path`, saving the open one first. False if it didn't open. */
  async open(path: string): Promise<boolean> {
    if (this.page?.path === path || this.blockedByConflict()) return false;
    const saved = this.flush();
    // The Page asked for may itself still be saving: its text is on its way.
    if (this.#autosave.busy(path)) await saved;
    else await Promise.race([saved, new Promise((r) => setTimeout(r, SAVE_WAIT_MS))]);
    if (this.blockedByConflict()) return false;
    const space = this.#host.space();
    if (!space) return false;
    try {
      const text = await api.readPage(space, path);
      if (this.#host.space() !== space) return false;
      this.#inFlight.clear();
      this.#leave();
      this.page = { path, text };
      this.liveText = text;
      this.#synced = { space, path, text };
      this.saveState = "saved";
      this.#host.report(null);
      return true;
    } catch (e) {
      this.#host.report(message(e));
      return false;
    }
  }

  /** The open Page is being left for another: what isn't saved of it yet still is. */
  #leave() {
    const left = this.#synced;
    if (!left || !this.#autosave.busy(left.path)) return;
    this.#leaving.set(left.path, left);
    void this.flush().finally(() => this.#leaving.delete(left.path));
  }

  /** Closes the open Page, saving it first. False if it couldn't (a conflict waits). */
  async close(): Promise<boolean> {
    if (!this.page || this.blockedByConflict()) return false;
    await this.flush();
    if (this.blockedByConflict()) return false;
    this.clear();
    return true;
  }

  /** Forgets the open Page, without saving (e.g. once the window shows another Space). */
  clear() {
    this.#autosave.cancel();
    this.#inFlight.clear();
    this.page = null;
    this.#synced = null;
    this.liveText = "";
    this.saveState = "saved";
    this.conflict = null;
  }

  /** The editor's text changed: save it once typing pauses. */
  changed(path: string, text: string) {
    this.saveState = "unsaved";
    this.liveText = text;
    this.#autosave.change(path, text);
  }

  /** `#synced` has a new text: the core edits under way go on from it. */
  #rebase(text: string) {
    const editor = this.#host.editor();
    for (const edit of this.#inFlight) {
      editor?.cancelCoreEdit(edit.edit);
      if (editor) edit.edit = editor.startCoreEdit(text);
    }
  }

  /**
   * Shows `disk`, which changed while a core edit is under way, with what
   * was typed since: that edit's own write, or one that came with it. False
   * (nothing done) with none under way.
   */
  #merge(disk: string): boolean {
    const [first] = this.#inFlight;
    const editor = this.#host.editor();
    if (!first || !editor || !this.#synced || !editor.finishCoreEdit(first.edit, disk)) return false;
    this.#synced = { ...this.#synced, text: disk };
    this.liveText = editor.text();
    this.#rebase(disk);
    return true;
  }

  async #save(path: string, text: string): Promise<void> {
    // Held while a conflict is unresolved; the edits stay in the editor.
    if (this.conflict?.path === path) return;
    const synced = this.#synced?.path === path ? this.#synced : this.#leaving.get(path);
    if (!synced) throw `${path} isn't open any more`;
    if (this.#synced === synced) this.saveState = "saving";
    let saved;
    try {
      saved = await api.savePage(synced.space, path, synced.text, text);
    } catch (e) {
      if (this.#synced === synced) throw e;
      // The Page was left meanwhile, so its edits are nowhere else.
      const file = await api.keepConflict(synced.space, path, text);
      this.#host.report(`Couldn't save ${path}: ${message(e)}; your last edits are kept at ${file}`);
      return;
    }
    if (saved.kind === "changed" && saved.disk !== text) {
      if (this.#synced === synced) {
        if (this.#merge(saved.disk)) return this.#save(path, this.liveText);
        this.conflict = { path, text: saved.disk };
        this.saveState = "unsaved";
      } else {
        // The Page closed meanwhile: keep the edits rather than drop them.
        const file = await api.keepConflict(synced.space, path, text);
        this.#host.report(`${path} changed outside slate, so your last edits weren't saved; they are kept at ${file}`);
      }
      return;
    }
    if (this.#synced === synced) {
      this.#synced = { ...synced, text };
      this.#rebase(text);
      this.saveState = this.liveText === text ? "saved" : "unsaved";
      this.#host.report(null);
    } else if (this.#leaving.get(path) === synced) {
      this.#leaving.set(path, { ...synced, text });
    }
    this.#host.wrote();
  }

  /** Pages changed outside slate in `space`: the open one reloads in place, or, with unsaved edits, becomes a conflict. */
  async outside(space: string, changes: PageChange[]) {
    const path = this.page?.path;
    const mine = changes.find((c) => c.path === path);
    if (!path || !mine || this.#synced?.space !== space) return;
    if (mine.kind === "removed") {
      this.#host.notice(`${path} was deleted or moved outside slate; its text is still here, and typing saves it again`);
      return;
    }
    // The window may have moved on (another Page or Space) while reading.
    const stillOpen = () => this.page?.path === path && this.#synced?.space === space && this.#host.space() === space;
    let disk: string;
    try {
      disk = await api.readPage(space, path);
    } catch (e) {
      if (stillOpen()) this.#host.report(message(e));
      return;
    }
    if (!stillOpen()) return;
    const editor = this.#host.editor()?.text() ?? this.liveText;
    // Already showing it, or it's slate's own write coming back.
    if (disk === editor || (this.#synced?.text === disk && !this.conflict)) {
      this.#synced = { space, path, text: disk };
      if (disk === editor) this.conflict = null;
      return;
    }
    if (!this.conflict && this.#merge(disk)) {
      if (this.liveText !== disk) this.changed(path, this.liveText);
      return;
    }
    if (this.saveState !== "saved" || this.conflict) {
      this.conflict = { path, text: disk };
      return;
    }
    this.#host.editor()?.reload(disk);
    this.liveText = disk;
    this.#synced = { space, path, text: disk };
  }

  /** Takes the disk's text over the unsaved edits, keeping the edits in the data folder first. */
  async reloadFromDisk() {
    const conflict = this.conflict;
    const synced = this.#synced;
    if (!conflict || !synced || synced.path !== conflict.path) return;
    const mine = this.#host.editor()?.text() ?? this.liveText;
    const file = await this.#keep(synced.space, conflict.path, mine, "your edits");
    if (!file || this.conflict !== conflict) return;
    this.#autosave.cancel();
    this.#host.editor()?.reload(conflict.text);
    this.liveText = conflict.text;
    this.#synced = { space: synced.space, ...conflict };
    this.conflict = null;
    this.saveState = "saved";
    this.#host.notice(`Your edits are kept at ${file}`);
  }

  /** Saves the unsaved edits over the outside change, keeping the disk's text in the data folder first. */
  async keepMyEdits() {
    const conflict = this.conflict;
    const synced = this.#synced;
    if (!conflict || !synced || synced.path !== conflict.path) return;
    const file = await this.#keep(synced.space, conflict.path, conflict.text, "the version from disk");
    if (!file || this.conflict !== conflict) return;
    // Saved over the disk's text as it was shown; if it changed again, that is a new conflict.
    this.#synced = { space: synced.space, ...conflict };
    this.conflict = null;
    this.#host.notice(`The version from disk is kept at ${file}`);
    this.#autosave.change(conflict.path, this.#host.editor()?.text() ?? this.liveText);
    await this.flush();
  }

  /** Keeps `text` in the Space's data folder; null (with the error shown) if that failed, so nothing is dropped. */
  async #keep(space: string, path: string, text: string, what: string): Promise<string | null> {
    try {
      return await api.keepConflict(space, path, text);
    } catch (e) {
      this.#host.report(`Couldn't keep ${what}, so nothing was dropped: ${message(e)}`);
      return null;
    }
  }

  /**
   * Runs `run`, a core edit (a Card or todo changed from a view or a
   * sidebar) that may write the Pages at `paths`. If one of them is open,
   * its unsaved edits are saved first (refused, returning undefined, while
   * a conflict waits); afterwards the editor shows what the core wrote in
   * place, keeping the cursor and anything typed meanwhile: slate's own
   * write is never a conflict. Errors from `run` are thrown on.
   */
  async coreEdit<T>(paths: string[], run: () => Promise<T>): Promise<T | undefined> {
    const path = this.page?.path;
    if (!path || !paths.includes(path)) return run();
    if (this.blockedByConflict()) return undefined;
    await this.flush();
    const space = this.#synced?.space;
    if (!space || this.page?.path !== path || this.blockedByConflict()) return undefined;
    const editor = this.#host.editor();
    const own: CoreEdit | undefined = editor && { edit: editor.startCoreEdit() };
    if (own) this.#inFlight.add(own);
    const forget = () => {
      if (!own) return;
      this.#inFlight.delete(own);
      editor?.cancelCoreEdit(own.edit);
    };
    // Opened again meanwhile, it is another opening: this edit isn't its.
    const stillOpen = () =>
      this.page?.path === path && this.#synced?.space === space && this.#host.space() === space && (!own || this.#inFlight.has(own));
    let result: T;
    let disk: string | null = null;
    try {
      result = await run();
      // What was typed meanwhile, saved first: a save and the read below
      // would answer in either order.
      if (stillOpen()) await this.flush();
      while (disk === null && stillOpen() && !this.conflict) {
        const synced = this.#synced;
        try {
          const text = await api.readPage(space, path);
          if (this.#synced === synced) disk = text;
        } catch (e) {
          this.#host.report(message(e));
          break;
        }
      }
    } catch (e) {
      forget();
      throw e;
    }
    if (disk === null || !stillOpen()) {
      forget();
      return result;
    }
    this.#synced = { space, path, text: disk };
    if (editor && own) {
      this.#inFlight.delete(own);
      editor.finishCoreEdit(own.edit, disk);
      this.#rebase(disk);
      const now = editor.text();
      this.liveText = now;
      if (now !== disk) this.changed(path, now);
    } else {
      this.page = { path, text: disk };
      this.liveText = disk;
    }
    this.#host.wrote();
    return result;
  }

  /**
   * Ticks a task from the preview through the core, then shows its text,
   * merged with anything typed while the tick was in flight. If the task's
   * own line was edited meanwhile, the typed text stays (and is saved),
   * with the tick one undo step back.
   */
  async toggleTask(line: number, lineText: string) {
    const editor = this.#host.editor();
    if (!this.page || !editor || this.blockedByConflict()) return;
    const path = this.page.path;
    await this.flush();
    const space = this.#synced?.space;
    if (!space || this.page?.path !== path || this.blockedByConflict()) return;
    const edit = editor.startCoreEdit();
    try {
      const toggled = await api.toggleTask(space, path, line, lineText);
      if (this.page?.path !== path || this.#synced?.space !== space) {
        editor.cancelCoreEdit(edit);
        return;
      }
      this.#synced = { space, path, text: toggled.text };
      const merged = editor.finishCoreEdit(edit, toggled.text, line);
      const now = editor.text();
      this.liveText = now;
      if (now !== toggled.text) this.changed(path, now);
      this.#host.report(
        merged
          ? null
          : "Didn't tick the task: its line was edited while it was being ticked; tick it again (undo brings the tick back)",
      );
    } catch (e) {
      editor.cancelCoreEdit(edit);
      this.#host.report(`Couldn't tick the task: ${message(e)}`);
    }
  }
}

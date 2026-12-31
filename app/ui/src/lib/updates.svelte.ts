// A newer slate, as a window shows it: the notice with its button (Restart
// to update, or Download where slate can't replace itself), what Settings →
// Updates shows, and installing it. The app looks for one by itself
// (`app/src/app/updates.rs`); nothing is installed until a button here says
// so. Before slate restarts, every window is asked to save its Page.
import { api, type UpdateView } from "./api";
import { message } from "./pageSession.svelte";
import type { Toasts } from "./toasts.svelte";

export interface UpdatesHost {
  toasts: Toasts;
  /** Saves the open Page; the Page if it couldn't (a conflict waits, the disk is full). */
  save: () => Promise<string | null>;
}

export class Updates {
  view = $state<UpdateView | null>(null);
  busy = $state<"checking" | "installing" | null>(null);
  readonly #host: UpdatesHost;

  constructor(host: UpdatesHost) {
    this.#host = host;
  }

  /** Listens, and tells of an update found before this window opened. */
  start(): () => void {
    const { toasts } = this.#host;
    const listening = [
      api.onUpdateFound((view) => this.#found(view)),
      api.onSavePages(async (asking) => {
        const unsaved = await this.#host.save();
        await api.pagesSaved(asking, unsaved).catch((e) => toasts.error(message(e)));
      }),
    ];
    api.updateView().then(
      (view) => this.#found(view),
      (e) => toasts.error(message(e)),
    );
    // The window is going away: nothing to do if stopping fails.
    return () => listening.forEach((l) => void l.then((stop) => stop()).catch(() => {}));
  }

  #found(view: UpdateView) {
    this.view = view;
    if (!view.newer) return;
    const more = { label: "What's new", run: () => this.whatsNew() };
    if (view.installs) {
      this.#host.toasts.info(`slate ${view.newer} is ready`, { label: "Restart to update", run: () => void this.install() }, { more, stay: true });
    } else {
      this.#host.toasts.info(`slate ${view.newer} is out`, { label: "Download", run: () => this.whatsNew() }, { stay: true });
    }
  }

  /** The release's page: what's new, and the downloads. */
  whatsNew() {
    if (this.view) api.openExternal(this.view.page).catch((e) => this.#host.toasts.error(message(e)));
  }

  /** Check for updates: says what it finds, also nothing. */
  async check() {
    if (this.busy) return;
    this.busy = "checking";
    try {
      const view = await api.checkForUpdates();
      this.#found(view);
      if (!view.newer) this.#host.toasts.info(`slate ${view.current} is the newest`);
    } catch (e) {
      this.#host.toasts.error(message(e));
    } finally {
      this.busy = null;
    }
  }

  /** Restart to update. If that closes something (a run), it says so first; `anyway` goes on. */
  async install(anyway = false) {
    if (this.busy || !this.view?.newer) return;
    const { toasts } = this.#host;
    const newer = this.view.newer;
    this.busy = "installing";
    const under = toasts.info(`Getting slate ${newer}. slate saves your Pages and restarts when it has it.`, undefined, { stay: true });
    try {
      const closes = await api.installUpdate(anyway);
      if (closes) toasts.info(closes, { label: "Restart anyway", run: () => void this.install(true) }, { stay: true });
    } catch (e) {
      toasts.error(message(e));
    } finally {
      toasts.dismiss(under);
      this.busy = null;
    }
  }
}

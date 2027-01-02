// Every Space's todo lists for one window, shared by TODAY, its sidebar
// and the Board: read while a view uses them (again on every change in any
// Space), and the todo commands. Each command is a core edit of the Page it
// writes (`ModeContext.coreEdit`: the open Page saves first and shows the
// write in place), then the lists read again. Commands throw the core's
// refusal; a command refused because the open Page has a conflict waiting
// returns undefined.
import type { UnlistenFn } from "@tauri-apps/api/event";
import { api, type Card, type TodoList } from "./api";
import { latest } from "./latest";
import { TODO_PAGE, planOf } from "./todos";

type CoreEdit = <T>(paths: string[], run: () => Promise<T>) => Promise<T | undefined>;

export interface TodoStoreHost {
  coreEdit: CoreEdit;
  /** Shows an error, or clears it with null. */
  report(error: string | null): void;
  /** The folder of the Space `name`, if this window knows it. */
  root(name: string): string | null;
}

export class TodoStore {
  lists = $state<TodoList[]>([]);

  readonly #host: TodoStoreHost;
  readonly #reads = latest();
  #users = 0;
  #listening: Promise<UnlistenFn> | null = null;

  constructor(host: TodoStoreHost) {
    this.#host = host;
  }

  /** The todo list of `space`, if read. */
  of(space: string | null): TodoList | null {
    return this.lists.find((l) => l.space === space) ?? null;
  }

  /** Keeps the lists read (and following every Space) while a view uses them; returns its stop. */
  use(): () => void {
    if (this.#users++ === 0) this.#listening = api.onSpaceChanges(() => void this.load());
    void this.load();
    return () => {
      if (--this.#users > 0) return;
      // The views are going away: nothing to do if stopping fails.
      this.#listening?.then((stop) => stop()).catch(() => {});
      this.#listening = null;
    };
  }

  async load() {
    const newest = this.#reads.start();
    try {
      const lists = await api.todos();
      if (newest()) this.lists = lists;
    } catch (e) {
      this.#host.report(e instanceof Error ? e.message : String(e));
    }
  }

  async #edit<T>(paths: string[], run: () => Promise<T>): Promise<T | undefined> {
    const done = await this.#host.coreEdit(paths, run);
    await this.load();
    return done;
  }

  /** Ticks or unticks a todo (its Done date follows); the Card as it is now. */
  toggle(card: Card) {
    return this.#edit([card.path], () => api.setTask(card.space, card.id, { done: !card.done }));
  }

  /** Sets a todo due tomorrow; the Card as it is now. */
  push(card: Card) {
    return this.#edit([card.path], () => api.pushTodo(card.space, card.id));
  }

  /** Deletes a todo (only its line). True once deleted. */
  async remove(card: Card): Promise<boolean> {
    const done = await this.#edit([card.path], async () => {
      await api.deleteTodo(card.space, card.id);
      return true;
    });
    return !!done;
  }

  /** Adds a todo to `space`'s `todo.md`; returns `todo.md`. */
  add(space: string, title: string) {
    return this.#edit([TODO_PAGE], () => api.addTodo(space, title));
  }

  /** Makes an Inbox plan from a todo, ticking it with a link to the plan; returns the plan's path. */
  makePlan(card: Card) {
    return this.#edit([card.path], () => api.makePlan(card.space, card.id));
  }

  /**
   * "Grill with Claude": makes the todo's plan unless it is one already,
   * then copies the grill step for it, with the plan's `slate://` link
   * (`copy_for_agent`); returns what it copied.
   */
  async grill(card: Card): Promise<string | undefined> {
    if (!this.#host.root(card.space)) throw new Error(`${card.title} is in ${card.space}: grill it from that Space's window`);
    const plan = planOf(card) ?? (await this.makePlan(card));
    if (!plan) return undefined;
    const command = await this.#host.coreEdit([plan], () => api.copyForAgent(card.space, plan, "grill"));
    if (command === undefined) return undefined;
    await api.setClipboardText(command);
    return command;
  }
}

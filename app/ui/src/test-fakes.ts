// A fake slate backend for component tests: Tauri `invoke` answered by
// mockIPC from in-memory Pages (kept per Space), Spaces and settings,
// recording every call. Like the app, commands on Pages name the Space they
// mean and are refused if the window shows another one by then.
// The parts: `test-fakes/defaults.ts` (settings, options), `rules.ts` (the
// rough stand-ins for slate-core's rules), `state.ts` (one backend's state)
// and a file of commands per area (`pages`, `history`, `code`, `board`, `agents`,
// `updates`).
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { agentsCommands } from "./test-fakes/agents";
import { boardCommands } from "./test-fakes/board";
import { codeCommands } from "./test-fakes/code";
import { historyCommands } from "./test-fakes/history";
import { pagesCommands } from "./test-fakes/pages";
import { updatesCommands } from "./test-fakes/updates";
import { type FakeOptions } from "./test-fakes/defaults";
import { UNHANDLED, fakeState } from "./test-fakes/state";
import { AGENT_EVENT, type Activity, type AgentEvent, type GitState, HISTORY_EVENT, PAGE_CHANGES_EVENT, type PageChange, type Presence, QUICK_CAPTURE_EVENT, SPACE_CHANGES_EVENT } from "./lib/api";
import { emit } from "@tauri-apps/api/event";

export * from "./test-fakes/defaults";
export * from "./test-fakes/rules";

const AREAS = [pagesCommands, historyCommands, codeCommands, boardCommands, agentsCommands, updatesCommands];

export function fakeBackend(pages: Record<string, string>, options: FakeOptions = {}) {
  const F = fakeState(pages, options);
  mockIPC(async (cmd, payload) => {
    const args = (payload ?? {}) as Record<string, unknown>;
    F.calls.push({ cmd, args });
    await F.held.get(cmd);
    if (F.failing.has(cmd)) throw F.failing.get(cmd);
    for (const area of AREAS) {
      const answer = area(F, cmd, args);
      if (answer !== UNHANDLED) return answer;
    }
    throw new Error(`unexpected command ${cmd}`);
  }, { shouldMockEvents: true });
  mockWindows("main");

  return {
    calls: F.calls,
    /** The first Space's Pages. */
    pages: F.pages,
    /** A Space's Pages. */
    pagesOf: F.pagesOf,
    /** The conflicts' losing sides kept so far. */
    kept: F.kept,
    /** Harpoon pins by Space name. */
    pins: F.pins,
    /** Image files saved in the first Space, by Space-relative path (base64). */
    images: F.images,
    /** The system clipboard. */
    system: F.system,
    /** Changes the Space's git state (as a commit or edit outside slate would). */
    setGit(state: GitState | null) {
      F.git = state;
    },
    /** Tickets' repo status by path (what `repo_status` answers). */
    repo: F.repo,
    /** The calls of one command. */
    of: (cmd: string) => F.calls.filter((c) => c.cmd === cmd),
    /** Refuses every `cmd` call with `error` (null: works again), as a failing disk would. */
    fail(cmd: string, error: string | null) {
      if (error === null) F.failing.delete(cmd);
      else F.failing.set(cmd, error);
    },
    /** Makes `search_indexing` say the index is (`true`) or isn't being built. */
    indexing(on: boolean) {
      F.indexing.on = on;
    },
    /** Holds every `cmd` call until the returned function is called. */
    hold(cmd: string): () => void {
      let release = () => {};
      F.held.set(cmd, new Promise<void>((r) => (release = r)));
      return () => {
        F.held.delete(cmd);
        release();
      };
    },
    /**
     * Writes (or, with `null`, deletes) Pages as Claude or git would, then
     * sends the change event the app's watcher would, for `space` (this
     * window's Space unless given).
     */
    async outside(changed: Record<string, string | null>, space = F.current): Promise<void> {
      const here = F.pagesOf(space);
      const changes: PageChange[] = Object.entries(changed).map(([path, text]) => {
        const kind = text === null ? "removed" : path in here ? "changed" : "added";
        // Written last: the most recently modified.
        delete here[path];
        if (text !== null) here[path] = text;
        return { path, kind, origin: "outside" };
      });
      await emit(PAGE_CHANGES_EVENT, { space, changes });
      await emit(SPACE_CHANGES_EVENT, { space, changes });
    },
    /** The runs so far (`agent_run`, …). */
    agentRuns: F.agentRuns,
    /** Sends an agent event, as the app's runner would. */
    async agentEvent(event: AgentEvent): Promise<void> {
      if (event.kind === "run") {
        const i = F.agentRuns.findIndex((r) => r.id === event.run.id);
        if (i >= 0) F.agentRuns[i] = event.run;
      }
      await emit(AGENT_EVENT, event);
    },
    /** The system-wide quick-capture shortcut, pressed: the app tells this window. */
    async quickCapture(): Promise<void> {
      await emit(QUICK_CAPTURE_EVENT);
    },
    /** The Space's history (heads, commits, REVIEW's changed Pages): change it as a commit would. */
    history: F.history,
    /** What is said in each code review, by its ticket or plan: change it as an agent would, then send a change of its Page (`outside`). */
    codePages: F.codePages,
    /** The Pages the review gate holds: take one out as a review of it would. */
    reviewGate: F.reviewGate,
    /** Sends `history-changed` for the Space, as the app does after a commit. */
    async committed(space = F.current): Promise<void> {
      await emit(HISTORY_EVENT, space);
    },
    /** Semantic search's state: `enabled`, and whether the model is `downloaded`. */
    semantic: F.semantic,
    /** Replaces the agent sessions `presence` lists. */
    setPresence(next: Presence[]) {
      F.presence = next;
    },
    /** Replaces what `agent_activity` lists. */
    setActivity(next: Activity[]) {
      F.activity = next;
    },
  };
}


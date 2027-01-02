// The fake backend's state (one per `fakeBackend`): every Space's Pages,
// the settings, history, REVIEW, agents, pins, and the helpers over them.
import { type Activity, type AgentKind, type AgentRun, type AgentSessionInfo, type AppMode, type ConnectStatus, type Density, type LiveSession, type Presence, type RepoStatus, type ReviewDiff, type ReviewState, type RunMode, type RunPlace, type SettingsView, type SpaceView } from "../lib/api";
import { countLines, diffLines } from "../lib/diff";
import { type Call, type FakeHistory, type FakeOptions, type FakeReviewPage, type Kept, FAKE_MODEL_BYTES, defaultSettings, fakeCatalog, spaceInfo } from "./defaults";

/** What a command handler answers for a command that isn't its area's. */
export const UNHANDLED = Symbol("unhandled");

export function fakeState(pages: Record<string, string>, options: FakeOptions) {
  const calls: Call[] = [];
  let settings = options.settings ?? defaultSettings();
  const fonts = options.fonts ?? ["Menlo", "Monaspace Neon NF"];
  let spaces = options.spaces ?? [spaceInfo("notes", { default: true })];
  /** This window's Space. */
  let current = spaces[0].name;
  /** Every Space's Pages, by Space name. */
  const store: Record<string, Record<string, string>> = { ...options.spacePages, [current]: pages };
  const pagesOf = (space: string) => (store[space] ??= {});
  const kept: Kept[] = [];
  /** Folders made with `create_folder` (the others come from the Pages' paths). */
  const madeFolders: Record<string, Set<string>> = {};
  const foldersOf = (space: string) => {
    const all = new Set(madeFolders[space] ?? []);
    for (const path of Object.keys(pagesOf(space))) {
      const parts = path.split("/");
      for (let i = 1; i < parts.length; i++) all.add(parts.slice(0, i).join("/"));
    }
    return [...all].sort();
  };
  let reopen = options.page ?? null;
  let mode: AppMode = options.mode ?? "write";
  let density: Density = options.density ?? "comfortable";
  let git = options.git ?? null;
  const system = { clipboard: options.clipboard ?? "" };
  const images: Record<string, string> = { ...options.images };
  /** Page UIDs handed out by `copy_link` so far (`fake0001`, …). */
  let uids = 0;
  const pins: Record<string, string[]> = structuredClone(options.pins ?? {});
  const agentPaths: Partial<Record<AgentKind, string>> = options.agentPaths ?? { claude: "/opt/homebrew/bin/claude" };
  const agentRuns: AgentRun[] = [];
  let runPlace: RunPlace | null = options.runPlace ?? null;
  let presence: Presence[] = options.presence ?? [];
  let activity: Activity[] = options.activity ?? [];
  const sessions: Record<string, Omit<AgentSessionInfo, "current">[]> = structuredClone(options.sessions ?? {});
  const transcripts = options.transcripts ?? {};
  const currentSessions: Record<string, string> = { ...(options.currentSessions ?? {}) };
  const update = options.update ?? {};
  const live: LiveSession[] = options.live ?? [];
  const history: FakeHistory = structuredClone(options.history ?? {});
  const repo: Record<string, RepoStatus | null> = structuredClone(options.repo ?? {});
  const reviewGate = new Set(options.reviewGate ?? []);
  /** The code reviews' own Pages, by the path of their ticket or plan. */
  const codePages: Record<string, FakeReviewPage> = {};
  for (const [path, said] of Object.entries(options.codeComments ?? {})) {
    const comments = (said.comments ?? []).map((c, i) => ({ id: `${i + 1}:c${i + 1}`, location: null, quote: null, at: null, resolved: false, replies: [], ...c }));
    codePages[path] = { path: reviewPageOf(path), comments, viewed: (said.viewed ?? []).map((path) => ({ path, at: null })) };
  }
  const codeRounds = structuredClone(options.codeRounds ?? {});
  const guards = options.guards ?? {};
  const ticketRuns = options.ticketRuns ?? {};
  const runChoices = options.runChoices ?? {};
  const semantic = { enabled: options.semantic ?? false, downloaded: options.semantic ?? false };
  /** slate-core `embedding::CATALOG`, as `semantic_model_list` sends it. */
  const MODEL_ROWS = [
    { id: "all-MiniLM-L6-v2", label: "all-MiniLM-L6-v2 — the small fast default · 91 MB", dims: 384, bytes: 91_102_036 },
    { id: "nomic-embed-text-v1.5", label: "nomic-embed-text-v1.5 — best quality/size, 8k context · 137 MB", dims: 768, bytes: 137_000_000 },
    { id: "EmbeddingGemma-300M", label: "EmbeddingGemma-300M — Google's newest small model · 309 MB", dims: 768, bytes: 309_000_000 },
    { id: "jina-embeddings-v2-base-code", label: "jina-embeddings-v2-base-code — tuned for code · 642 MB", dims: 768, bytes: 642_000_000 },
    { id: "multilingual-e5-small", label: "multilingual-e5-small — for notes in many languages · 470 MB", dims: 384, bytes: 470_000_000 },
    { id: "mxbai-embed-large-v1", label: "mxbai-embed-large-v1 — the biggest, best quality · 1.34 GB", dims: 1024, bytes: 1_340_000_000 },
  ];
  /** The models "downloaded" into the fake cache. */
  const modelFiles = new Set(options.downloadedModels ?? (options.semantic ? ["all-MiniLM-L6-v2"] : []));
  /** The `[semantic] model` as saved (empty: the default model). */
  const modelChoice = () => settings.semantic?.model || "all-MiniLM-L6-v2";
  const modelRows = () =>
    MODEL_ROWS.map((row) => ({ ...row, downloaded: modelFiles.has(row.id), active: row.id === modelChoice() }));
  const semanticStatus = () => ({
    enabled: semantic.enabled,
    model: modelChoice(),
    bytes: MODEL_ROWS.find((row) => row.id === modelChoice())?.bytes ?? FAKE_MODEL_BYTES,
    downloaded: semantic.downloaded,
    downloading: null,
    folder: "/Users/me/Library/Caches/slate/.models",
  });
  /**
   * A rough stand-in for slate-core's semantic ranking (tested in Rust with
   * a fake embedder): a Page scores by the words its best paragraph shares
   * with `words` (stop words aside); the hit shows that paragraph's first line.
   */
  const STOP = new Set(["a", "an", "the", "of", "and", "or", "to", "in", "on", "for", "is", "it", "by"]);
  const wordsOf = (text: string) => new Set([...text.toLowerCase().matchAll(/[\p{L}\p{N}]+/gu)].map((m) => m[0]).filter((w) => !STOP.has(w) && !/^\d+$/.test(w)));
  function closest(space: string, words: Set<string>, skip: string | null, limit: number, least = 1) {
    const hits = Object.entries(pagesOf(space))
      .filter(([path]) => path !== skip)
      .flatMap(([path, text]) => {
        const lines = text.split("\n");
        const body = /^---\n[\s\S]*?\n---\n/.exec(text)?.[0].split("\n").length ?? 1;
        let best = { score: 0, line: 0 };
        lines.forEach((line, i) => {
          if (i < body - 1 || /^\s*#/.test(line) || !line.trim()) return;
          const shared = [...wordsOf(line)].filter((w) => words.has(w)).length;
          if (shared > best.score) best = { score: shared, line: i };
        });
        if (best.score < least) return [];
        const heading = lines.find((l) => l.startsWith("# "));
        const title = heading ? heading.slice(2).trim() : (path.split("/").pop() ?? path).replace(/\.md$/, "");
        return [{ path, title, line: best.line + 1, snippet: lines[best.line].trim(), ranges: [], score: best.score / Math.max(1, words.size) }];
      })
      .sort((a, b) => b.score - a.score || a.path.localeCompare(b.path));
    return { hits: hits.slice(0, limit), total: hits.length };
  }
  /** REVIEW's state per Page once you acted on it: what you reviewed, and how. */
  const reviewed: Record<string, { base: string; state: ReviewState; added: number; removed: number }> = {};
  for (const [path, r] of Object.entries(history.review ?? {})) {
    if (r.reviewed) reviewed[path] = { base: pages[path] ?? "", ...r.reviewed };
  }
  const reviewDiff = (path: string): ReviewDiff => {
    const change = history.review?.[path];
    const text = pagesOf(current)[path] ?? "";
    const done = reviewed[path];
    const base = done?.base ?? change?.base ?? history.heads?.[path] ?? "";
    const hunks = diffLines(base, text);
    const { added, removed } = countLines(hunks);
    const state: ReviewState = hunks.length ? "pending" : (done?.state ?? "accepted");
    return {
      entry: {
        path,
        by: change?.by ?? "you",
        who: change?.who ?? "you",
        time: change?.time ?? 0,
        added: state === "pending" ? added : (done?.added ?? 0),
        removed: state === "pending" ? removed : (done?.removed ?? 0),
        state,
        ...fakePlanOf(pagesOf(current), path),
      },
      base_label: done ? "last reviewed" : "HEAD a5bed79",
      base,
      current: text,
      hunks: state === "pending" ? hunks : [],
    };
  };
  /** Marks a REVIEW action, keeping the counts the change had. */
  const reviewing = (path: string, d: ReviewDiff, patch: Partial<{ base: string; state: ReviewState }>) => {
    const before = reviewed[path];
    reviewed[path] = {
      base: patch.base ?? before?.base ?? d.base,
      state: before?.state === "accepted" || patch.state === "accepted" ? "accepted" : (patch.state ?? before?.state ?? "accepted"),
      added: before?.added ?? d.entry.added,
      removed: before?.removed ?? d.entry.removed,
    };
  };
  /** Connect's state per agent: which checks pass. */
  const connected: Record<AgentKind, Record<string, boolean>> = {
    claude: { cli: !!agentPaths.claude, mcp: false, skills: true, ...options.connected?.claude },
    opencode: { cli: !!agentPaths.opencode, mcp: false, skills: false, ...options.connected?.opencode },
    t3: { cli: !!agentPaths.t3, mcp: false, skills: false, ...options.connected?.t3 },
  };
  const connectStatus = (agent: AgentKind): ConnectStatus => ({
    agent,
    checks: (["cli", "mcp", "skills"] as const).map((id) => ({
      id,
      label: { cli: "CLI found", mcp: "slate MCP connected", skills: "sw skills available" }[id],
      ok: connected[agent][id],
      detail: connected[agent][id] ? `${id} ok` : `${id} missing`,
      fix: connected[agent][id]
        ? null
        : {
            command:
              id === "mcp" && agent === "claude"
                ? "/opt/homebrew/bin/claude mcp add --scope user slate -- /Users/me/.local/bin/slate mcp"
                : id === "skills" && agent === "claude"
                  ? "/opt/homebrew/bin/claude plugin marketplace add '/Users/me/Library/Application Support/slate/.plugin'\n/opt/homebrew/bin/claude plugin install sw@slate"
                  : `fix ${id}`,
            runnable: id === "mcp" || (id === "skills" && agent === "claude"),
            diff:
              id === "mcp" && agent === "opencode"
                ? '+     "slate": { "type": "local" }'
                : id === "mcp" && agent === "t3"
                  ? '+   "slate": { "command": "/Users/me/.local/bin/slate", "args": ["mcp"] }'
                  : null,
            note:
              id === "skills" && agent === "claude"
                ? "Install: slate copies its sw plugin first, then runs these. Restart open Claude sessions to load the /sw: commands."
                : "",
          },
    })),
  });
  /** The plan.md above a Page, as `Space::plan_of`. */
  const planOf = (space: string, path: string): string | null => {
    const parts = path.split("/");
    for (let i = parts.length - 1; i >= 0; i--) {
      const plan = [...parts.slice(0, i), "plan.md"].join("/");
      if (plan in pagesOf(space)) return plan;
    }
    return null;
  };
  /** The Page whose sessions `path` shares, as `Space::session_page`: a grill
   * round's `page:` (else the Page), then its plan, else itself; null when missing. */
  const sessionPage = (space: string, path: string): string | null => {
    const text = pagesOf(space)[path];
    const about = text?.match(/^type: grill-round$/m) ? text.match(/^page: (.+)$/m)?.[1] : undefined;
    const subject = about ?? path;
    return planOf(space, subject) ?? (pagesOf(space)[subject] === undefined ? null : subject);
  };
  /** The Page's `uid:`, given one first when it has none (`fake0001`, …), as `Space::ensure_uid`. */
  const ensureUid = (space: string, path: string): string => {
    const here = pagesOf(space);
    let uid = here[path].match(/^uid: (.+)$/m)?.[1];
    if (!uid) {
      uid = `fake${String(++uids).padStart(4, "0")}`;
      here[path] = here[path].startsWith("---\n") ? here[path].replace(/\n---\n/, `\nuid: ${uid}\n---\n`) : `---\nuid: ${uid}\n---\n${here[path]}`;
    }
    return uid;
  };
  const startRun = (space: string, path: string, agent: AgentKind, mode: RunMode, prompt: string): AgentRun => {
    const run: AgentRun = {
      id: agentRuns.length + 1,
      space,
      page: path,
      plan: planOf(space, path),
      agent,
      mode,
      command: `${agent} ${mode === "headless" ? "-p" : ""} ${prompt}`.replace(/  +/g, " "),
      prompt,
      session: "u1",
      started: 1000,
      ended: mode !== "headless" ? 1000 : null,
      exit_code: mode !== "headless" ? 0 : null,
      pages: [],
      running: mode === "headless",
    };
    agentRuns.push(run);
    return run;
  };
  const view = (): SettingsView => ({
    settings,
    fonts,
    font: settings.appearance.font_family ?? "Monaspace Neon NF",
    default_font: "Monaspace Neon NF",
    default_keys: defaultSettings().keys,
    ...fakeCatalog(),
  });
  const spaceView = (): SpaceView => {
    const info = spaces.find((s) => s.name === current)!;
    return {
      name: current,
      path: info.path,
      exists: info.exists,
      pages: info.exists ? Object.keys(pagesOf(current)).sort() : [],
      folders: info.exists ? foldersOf(current) : [],
      private: (options.projectPrivacy ?? []).filter((p) => p.private).map((p) => `projects/${p.name}`),
      page: reopen,
      mode,
    };
  };

  /** The window's Space, which a command for `space` must be on (as `Windows::space_checked`). */
  const shown = (space: unknown): string => {
    if (space !== current) throw `this window shows Space \`${current}\` now, not \`${space}\``;
    return current;
  };

  /** Commands held until released (see `hold`). */
  const held = new Map<string, Promise<void>>();
  /** Commands refused with an error (see `fail`). */
  const failing = new Map<string, string>();
  /** Whether `search_indexing` says the Space's index is being built (see `indexing`). */
  const indexing = { on: false };

  return {
    calls,
    get settings() {
      return settings;
    },
    set settings(v) {
      settings = v;
    },
    fonts,
    get spaces() {
      return spaces;
    },
    set spaces(v) {
      spaces = v;
    },
    get current() {
      return current;
    },
    set current(v) {
      current = v;
    },
    store,
    pagesOf,
    kept,
    madeFolders,
    foldersOf,
    get reopen() {
      return reopen;
    },
    set reopen(v) {
      reopen = v;
    },
    get mode() {
      return mode;
    },
    set mode(v) {
      mode = v;
    },
    get density() {
      return density;
    },
    set density(v) {
      density = v;
    },
    get git() {
      return git;
    },
    set git(v) {
      git = v;
    },
    system,
    images,
    get uids() {
      return uids;
    },
    set uids(v) {
      uids = v;
    },
    pins,
    agentPaths,
    agentRuns,
    get runPlace() {
      return runPlace;
    },
    set runPlace(v) {
      runPlace = v;
    },
    get presence() {
      return presence;
    },
    set presence(v) {
      presence = v;
    },
    get activity() {
      return activity;
    },
    set activity(v) {
      activity = v;
    },
    sessions,
    currentSessions,
    transcripts,
    live,
    history,
    repo,
    reviewGate,
    codePages,
    codeRounds,
    guards,
    ticketRuns,
    runChoices,
    semantic,
    update,
    semanticStatus,
    modelRows,
    modelFiles,
    STOP,
    wordsOf,
    closest,
    reviewed,
    reviewDiff,
    reviewing,
    connected,
    connectStatus,
    planOf,
    sessionPage,
    ensureUid,
    startRun,
    view,
    spaceView,
    shown,
    held,
    failing,
    indexing,
    pages,
    options,
  };
}

/** The fake backend's state and helpers, as the command handlers see them. */
export type FakeState = ReturnType<typeof fakeState>;

/** Where slate-core makes the code review's own Page of a ticket (or plan). */
export function reviewPageOf(path: string): string {
  const folder = path.replace(/(\/tickets)?\/[^/]+$/, "");
  const stem = /TICK-\d+/.exec(path)?.[0].toLowerCase() ?? "plan";
  return `${folder}/reviews/2026-12-24-${stem}-code.md`;
}

/** slate-core's plan of a Page for REVIEW: the nearest folder above it holding a plan.md, titled by its heading, else its folder. */
function fakePlanOf(here: Record<string, string>, path: string): { plan: string | null; plan_title: string | null } {
  const parts = path.split("/");
  for (let i = parts.length - 1; i >= 0; i--) {
    const plan = [...parts.slice(0, i), "plan.md"].join("/");
    if (plan in here) {
      const heading = here[plan].replace(/^---\n[\s\S]*?\n---\n/, "").split("\n").find((l) => l.startsWith("# "))?.slice(2).trim();
      return { plan, plan_title: heading || (parts.slice(0, i).at(-1) ?? "plan") };
    }
  }
  return { plan: null, plan_title: null };
}

// Spaces and Pages: the window's Space, a save's outcome, search,
// backlinks, templates and the watcher's change batches.
// Types only, as the app's commands send them; `lib/api.ts` re-exports them.
import type { AppMode } from "./settings";

/** The Space shown in this window. */
export interface SpaceView {
  name: string;
  /** The Space's folder. */
  path: string;
  /** Whether the folder is there; if not, the app offers to create it. */
  exists: boolean;
  /** Space-relative Page paths, sorted. */
  pages: string[];
  /** Every folder, empty ones included, sorted. */
  folders: string[];
  /** The private projects' folders (`projects/<name>`). */
  private: string[];
  /** The Page to reopen: the one this window had open last session. */
  page: string | null;
  /** This window's app mode, from the session. */
  mode: AppMode;
}

/** What `slate mcp` (Claude) may do in a Space. */
export type McpAccess = "read-write" | "read-only";

/** A configured Space, for the switcher and Settings. */
export interface SpaceInfo {
  name: string;
  path: string;
  default: boolean;
  mcp: McpAccess;
  exists: boolean;
}

export interface ToggledTask {
  /** The box is now ticked. */
  done: boolean;
  /** The Page's whole text as written. */
  text: string;
}

/** What became of a save: written, or refused because the Page changed on disk since the text it was based on. */
export type Saved = { kind: "saved" } | { kind: "changed"; /** The Page's text on disk now. */ disk: string };

/** One Page full-text search found (slate-core `SearchHit`). */
export interface SearchHit {
  path: string;
  /** Its first `# ` heading, else its file name. */
  title: string;
  /** The 1-based line of `snippet`. */
  line: number;
  /** That line, trimmed (a long one cut around the match, with `…`). */
  snippet: string;
  /** The matched words in `snippet`: `[from, to)` in characters (code points, not UTF-16 units). */
  ranges: [number, number][];
  score: number;
}

export interface SearchResults {
  hits: SearchHit[];
  /** How many Pages matched in all. */
  total: number;
}

/** Semantic search's state (app `SemanticStatus`), for Settings → Search. */
export interface SemanticStatus {
  enabled: boolean;
  /** `all-MiniLM-L6-v2`. */
  model: string;
  /** What the download weighs. */
  bytes: number;
  downloaded: boolean;
  /** Bytes so far while it downloads, else null. */
  downloading: number | null;
  /** Where the model is kept (slate's cache). */
  folder: string;
}

/** One embedder model of Settings → Search's list (app `SemanticModelRow`). */
export interface SemanticModelRow {
  /** The `[semantic] model` value (`all-MiniLM-L6-v2`). */
  id: string;
  /** As the list shows it: id, what it is for, its size. */
  label: string;
  dims: number;
  /** What the download weighs. */
  bytes: number;
  downloaded: boolean;
  /** The one `[semantic] model` names. */
  active: boolean;
}

/** A Page linking to another (slate-core `wiki::Backlink`). */
export interface Backlink {
  /** The linking Page. */
  path: string;
  /** Its first `# ` heading, else its file name without `.md`. */
  title: string;
  /** The 1-based line the link is on. */
  line: number;
  /** That line, trimmed. */
  text: string;
}

/** Another Page naming a Page's title without linking it (slate-core `mentions::Mention`). */
export interface Mention {
  /** The mentioning Page. */
  path: string;
  /** Its first `# ` heading, else its file name without `.md`. */
  title: string;
  /** The 1-based line the mention is on. */
  line: number;
  /** That line, trimmed. */
  text: string;
  /** The mention's byte offset in the (untrimmed) line: the core finds it again by this. */
  column: number;
  /** The title as written there. */
  found: string;
}

/** A Page's title and its unlinked mentions (slate-core `mentions::UnlinkedMentions`). */
export interface UnlinkedMentions {
  /** Its first `# ` heading; null, and nothing can mention it. */
  title: string | null;
  mentions: Mention[];
}

/** A template "New from template" offers (app `TemplateView`). */
export interface Template {
  name: string;
  source: "built-in" | "space";
  /** A Space template's Page. */
  path: string | null;
  text: string;
}

/** A batch of Pages changed outside slate in one Space. */
export interface PageChanges {
  space: string;
  changes: PageChange[];
}

/** A Page changed outside slate (slate-core `watcher::Change`). */
export interface PageChange {
  /** Space-relative path. */
  path: string;
  kind: "added" | "changed" | "removed";
  origin: "own" | "outside";
}

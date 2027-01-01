// Language servers, for hover in a code review (slate-core `lsp`).
// Types only, as the app's commands send them; `lib/api.ts` re-exports them.

/** A part of what a server says of a symbol (slate-core `lsp::HoverPart`): code, or prose as plain text. */
export type HoverPart = { kind: "code"; code: string; language: string } | { kind: "text"; text: string };

/** A server the change needs that isn't on this computer. */
export interface MissingServer {
  name: string;
  /** The program looked for: the server's own, or the one set in Settings. */
  program: string;
  extensions: string[];
}

/** What hover can do in the code review that opened (slate-core `lsp::CodeServers`). */
export interface CodeServers {
  /** The files of the change a server answers for. */
  paths: string[];
  missing: MissingServer[];
  /** The commit, shortened, that no checkout is at: no server runs. */
  no_checkout: string | null;
}

/** What the user set of a server (slate-core `lsp::ServerSettings`, `[code_review.servers.<name>]`). */
export interface ServerSettings {
  /** Its program and arguments; empty: the built-in ones. */
  command: string;
  off: boolean;
}

/** A server as Settings lists it (slate-core `lsp::ServerRow`). */
export interface LanguageServer {
  name: string;
  extensions: string[];
  /** The built-in command. */
  command: string;
  /** Its program, when it is on this computer. */
  found: string | null;
}

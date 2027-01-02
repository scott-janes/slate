// Language servers, for hover and go to definition in a code review (slate-core `lsp`).
// Types only, as the app's commands send them; `lib/api.ts` re-exports them.

/** A part of what a server says of a symbol (slate-core `lsp::HoverPart`): code, or prose as plain text. */
export type HoverPart = { kind: "code"; code: string; language: string } | { kind: "text"; text: string };

/** Where a symbol is defined (slate-core `lsp::Definition`): in a file of the repository, with its text at the review's last commit; only outside it; or the server names no place. */
export type Definition =
  | {
      kind: "here";
      path: string;
      /** From 1, and a string offset. */
      line: number;
      column: number;
      text: string;
      /** Whether its own symbols can be asked about. */
      answers: boolean;
    }
  | { kind: "outside" }
  | { kind: "unknown" };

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
  /** Why slate couldn't make one. */
  no_checkout_why: string | null;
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

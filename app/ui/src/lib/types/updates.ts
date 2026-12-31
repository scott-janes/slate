// Updating slate (`app/src/app/updates.rs`). Types only, as the app's
// commands send them; `lib/api.ts` re-exports them.

/** Which slate this is, and a newer one if one was found. */
export interface UpdateView {
  current: string;
  newer: string | null;
  /** slate can install it (else `page` is where to get it). */
  installs: boolean;
  /** How this slate is updated. */
  how: string;
  /** The newer release's page: what's new, and the downloads. */
  page: string;
}

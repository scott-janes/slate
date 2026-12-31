// The links slate gives the Spaces on a server it set up: only computers
// slate gave a key get in with one, so another needs the server's login.
/** A Space on a server slate set up: the server's address, and its name there. */
export interface OnServer {
  address: string;
  from: string;
}

/** Where `url` is, when it has the form of the ones slate gives its servers' Spaces. */
export function onOwnServer(url: string): OnServer | null {
  const found = /^ssh:\/\/git@(\[[^\]]+\]|[^/:]+):\d+\/slate\/([^/]+?)(?:\.git)?\/?$/.exec(url);
  return found ? { address: found[1]!, from: found[2]! } : null;
}

/** Whether git's `problem` is a server that doesn't know this computer (or the other way round), not one that is away. */
export const noKey = (problem: string) => /Host key verification failed|Permission denied/i.test(problem);

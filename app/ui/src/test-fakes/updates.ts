// The fake backend's commands for updating slate: what `options.update`
// says of a newer one. `install_update` answers `closes` (what a restart
// would close) unless told `anyway`; the real one ends slate.
import type { UpdateView } from "../lib/api";
import { type FakeState, UNHANDLED } from "./state";

export interface FakeUpdate extends Partial<UpdateView> {
  closes?: string;
  /** Only Check for updates finds the newer one. */
  onCheck?: boolean;
}

export function updatesCommands(F: FakeState, cmd: string, args: Record<string, unknown>): unknown {
  const { closes, onCheck, ...found } = F.update;
  const none: UpdateView = {
    current: "0.4.0",
    newer: null,
    installs: false,
    how: "slate installs a new version when you choose Restart to update.",
    page: "https://github.com/scott-janes/slate/releases",
  };
  const all = { ...none, ...found };
  switch (cmd) {
    case "update_view":
      return onCheck ? none : all;
    case "check_for_updates":
      return all;
    case "install_update":
      return (!args.anyway && closes) || null;
    case "pages_saved":
      return null;
    default:
      return UNHANDLED;
  }
}

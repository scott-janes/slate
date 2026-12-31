// The fake backend's commands for git, history and REVIEW.
import { type Commit, type ReviewEntry } from "../lib/api";
import { diffLines } from "../lib/diff";
import { revertHunk, applyHunk } from "./defaults";
import { type FakeState, UNHANDLED } from "./state";

/** Answers `cmd` if it is one of this area's commands, else `UNHANDLED`. */
export function historyCommands(F: FakeState, cmd: string, args: Record<string, unknown>): unknown {
  switch (cmd) {
    case "git_state":
      return F.git;
    case "history_info":
      F.shown(args.space);
      return {
        repo: !!F.git,
        remote: !!F.history.remote,
        auto_commit: !(F.settings.history?.off ?? []).includes(F.current),
        upstream: F.history.upstream ?? false,
        ahead: F.history.ahead ?? 0,
        behind: F.history.behind ?? 0,
      };
    case "sync": {
      if (!F.history.remote) throw "this Space has no remote to sync with";
      const ahead = F.history.ahead ?? 0;
      const behind = F.history.behind ?? 0;
      const pulled = behind > 0;
      const pushed = ahead > 0 || !F.history.upstream;
      if (pulled) F.history.behind = 0;
      if (pushed) {
        F.history.ahead = 0;
        F.history.upstream = true;
      }
      // The counts as the pull found them (slate-core's `PullOutcome`).
      return { pulled, pushed, ahead, behind };
    }
    case "space_remote":
      return F.history.remoteUrl ?? null;
    case "set_space_remote": {
      const url = String(args.url);
      F.history.remoteUrl = url;
      F.history.remote = true;
      return null;
    }
    case "test_space_remote":
      if (String(args.url).includes("bad")) throw "remote unreachable";
      return null;
    case "clone_space": {
      const name = String(args.name);
      if (F.spaces.some((sp) => sp.name === name)) throw `\`${name}\` is listed twice`;
      F.spaces = [...F.spaces, { name, path: String(args.folder), default: false, mcp: "read-write", exists: true }];
      return F.spaces;
    }
    case "project_privacy":
      return (F.options.projectPrivacy ?? []).map((p) => ({ ...p }));
    case "set_project_private": {
      const found = F.options.projectPrivacy?.find((p) => p.name === args.project);
      if (!found) throw `there is no project \`${args.project}\` in projects/`;
      found.private = args.on as boolean;
      if (found.private) found.synced = false;
      return F.options.projectPrivacy!.map((p) => ({ ...p }));
    }
    case "server_key":
      if (String(args.address).includes("bad")) throw "Can't connect to bad:22: no answer";
      return { fingerprint: "SHA256:box", trusted: F.history.serverTrusted ?? null };
    case "upload_to_server":
    case "get_new_from_server":
    case "get_from_server": {
      const login = args.login as { password: string };
      if (login.password === "wrong") throw "box:22 didn't accept that username and password";
      if (cmd === "upload_to_server") {
        F.history = { ...F.history, remote: true, remoteUrl: `ssh://git@box:2222/slate/${args.space}.git` };
        return null;
      }
      if (cmd === "get_new_from_server") {
        F.spaces = [...F.spaces, { name: String(args.name), path: String(args.folder), default: false, mcp: "read-write", exists: true }];
        return F.spaces;
      }
      F.spaces = F.spaces.map((s) => (s.name === F.current ? { ...s, exists: true } : s));
      return F.spaceView();
    }
    case "git_init":
      F.shown(args.space);
      F.git = { branch: "main", uncommitted: 0, pages: [] };
      return null;
    case "push":
      F.shown(args.space);
      return null;
    case "page_history":
      F.shown(args.space);
      return F.history.commits?.[args.path as string] ?? [];
    case "space_history": {
      F.shown(args.space);
      const all = Object.entries(F.history.commits ?? {}).flatMap(([path, list]) => list.map((c) => ({ ...c, path })));
      return all
        .filter((c, i) => all.findIndex((o) => o.hash === c.hash) === i)
        .sort((a, b) => b.time - a.time)
        .map(({ path: _path, ...c }) => ({ ...c, pages: all.filter((o) => o.hash === c.hash).map((o) => o.path).sort() }));
    }
    case "commit_diff": {
      F.shown(args.space);
      const path = args.path as string;
      const list = F.history.commits?.[path] ?? [];
      const at = list.findIndex((c) => c.hash === args.hash);
      if (at < 0) throw `no commit \`${args.hash}\` changes this Page`;
      const after = F.history.texts?.[`${list[at].hash}:${path}`] ?? "";
      const before = list[at + 1] ? (F.history.texts?.[`${list[at + 1].hash}:${path}`] ?? "") : "";
      return { commit: list[at], before, after, hunks: diffLines(before, after) };
    }
    case "page_head":
      F.shown(args.space);
      return F.history.heads?.[args.path as string] ?? null;
    case "page_blame":
      F.shown(args.space);
      return F.history.blame?.[args.path as string] ?? [];
    case "restore_page": {
      const space = F.shown(args.space);
      const path = args.path as string;
      const commit = (F.history.commits?.[path] ?? []).find((c) => c.hash === args.hash);
      if (!commit) throw `no commit \`${args.hash}\` changes this Page`;
      F.pagesOf(space)[path] = F.history.texts?.[`${commit.hash}:${path}`] ?? "";
      const made: Commit = { ...commit, hash: "restored0000", short: "restore", by: "you", subject: `slate: restore ${path} to ${commit.short}`, time: commit.time + 1 };
      (F.history.commits ??= {})[path] = [made, ...(F.history.commits[path] ?? [])];
      return made;
    }
    case "review_list": {
      F.shown(args.space);
      return Object.keys(F.history.review ?? {})
        .filter((p) => p in F.pagesOf(F.current))
        .map((p) => F.reviewDiff(p).entry)
        .filter((e) => e.state !== "pending" || e.added + e.removed > 0)
        // slate-core's Review::list: Pages under a plan done more than 7 days ago drop out.
        .filter((e) => !fakeFinished(F.pagesOf(F.current)[e.plan ?? ""]))
        .sort((a, b) => b.time - a.time || a.path.localeCompare(b.path)) satisfies ReviewEntry[];
    }
    case "diff_texts":
      return diffLines(args.old as string, args.new as string);
    case "review_diff":
      F.shown(args.space);
      return F.reviewDiff(args.path as string);
    case "review_accept": {
      F.shown(args.space);
      const path = args.path as string;
      const d = F.reviewDiff(path);
      const hunk = args.hunk as number | null;
      if (hunk !== null && !d.hunks[hunk]) throw `there is no hunk ${hunk + 1} to review: the Page changed, look again`;
      F.reviewing(path, d, { base: hunk === null ? d.current : applyHunk(d.base, d.hunks[hunk]), state: "accepted" });
      return F.reviewDiff(path);
    }
    case "review_revert": {
      const space = F.shown(args.space);
      const path = args.path as string;
      const d = F.reviewDiff(path);
      const hunk = args.hunk as number | null;
      if (args.reviewed !== d.current) throw `\`${path}\` in Space \`${space}\` changed on disk since it was read; nothing was written`;
      if (hunk !== null && !d.hunks[hunk]) throw `there is no hunk ${hunk + 1} to review: the Page changed, look again`;
      F.pagesOf(space)[path] = hunk === null ? d.base : revertHunk(d.current, d.hunks[hunk]);
      F.reviewing(path, d, { state: "reverted" });
      return F.reviewDiff(path);
    }
    default:
      return UNHANDLED;
  }
}

/** Whether a plan.md's text says done, with a `done:` date more than 7 days before today. */
function fakeFinished(plan: string | undefined): boolean {
  if (!plan || !/^status:\s*done\s*$/m.test(plan)) return false;
  const done = /^done:\s*(\d{4}-\d{2}-\d{2})\s*$/m.exec(plan)?.[1];
  if (!done) return false;
  const week = new Date();
  week.setDate(week.getDate() - 7);
  return done < week.toISOString().slice(0, 10);
}

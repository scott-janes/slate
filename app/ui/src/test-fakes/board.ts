// The fake backend's commands for the Board, plans, Cards,
// grill rounds, todos, Today and INSIGHTS.
import { type Board, type BoardFilter, type Card, type CardEdit, type DoneWindow, type PageEdit, type Plan } from "../lib/api";
import { attributesOf } from "../lib/chips";
import { emptyInsights, FAKE_TODAY } from "./defaults";
import { bulletEnd, fakeQuestions, FAKE_TOMORROW, fakeCards, fakePageCard, fakePipeline, fakeStack, fakeLinkedCards, front, byPriority, DONE_SINCE, setFront, removeFront, setAttr, fakeMigrate, fakeStatus, fakeLabel } from "./rules";
import { type FakeState, UNHANDLED } from "./state";

/** Answers `cmd` if it is one of this area's commands, else `UNHANDLED`. */
export function boardCommands(F: FakeState, cmd: string, args: Record<string, unknown>): unknown {
  switch (cmd) {
    case "board": {
      // Rough stand-in for the core's Board (tested in Rust): Page cards
      // in the Agent view, todos (line Cards) in Personal, both in All.
      const space = F.shown(args.space);
      const filter = args.filter as BoardFilter;
      const here = F.pagesOf(space);
      const view = filter.view ?? "agent";
      const facet = (c: Card) =>
        (!filter.project || c.project === filter.project) &&
        (!filter.agent || c.agent === filter.agent) &&
        (!filter.kind || c.kind === filter.kind);
      const lines = view === "agent" ? [] : Object.keys(here).flatMap((path) => fakeCards(space, path, here[path]));
      const pageCards = view === "personal" ? [] : fakeLinkedCards(space, here).filter((c) => !c.page!.rolled_up);
      // slate-core's review gate: a held card's step waits, saying why; so does its plan's (whose Build or Make tickets would run it).
      const heldPlans = new Set(fakeLinkedCards(space, here).filter((c) => F.reviewGate.has(c.path) && c.page!.plan).map((c) => c.page!.plan!));
      for (const c of pageCards) {
        if (!c.page!.run) continue;
        if (F.reviewGate.has(c.path)) Object.assign(c.page!, { run: null, blocked_run: "Review first: open it in REVIEW and accept it" });
        else if (c.kind === "plan" && heldPlans.has(c.path))
          Object.assign(c.page!, { run: null, blocked_run: "Review first: a ticket or spec of this plan has a change nobody reviewed; accept it in REVIEW" });
      }
      // slate-core's in-progress guard: a guarded card loses its step; a plan card's rows carry theirs.
      for (const c of pageCards) {
        for (const t of c.page!.tickets?.tickets ?? []) t.guard = F.guards[t.path] ?? null;
        const guard = F.guards[c.path];
        if (guard) Object.assign(c.page!, { run: null, guard });
      }
      const todos = lines.filter((c) => c.personal && facet(c));
      const pagesIn = pageCards.filter(facet);
      const inWindow = (c: Card) => fakeInDoneWindow(filter.done, c.done_date);
      const newest = (a: Card, b: Card) => (b.done_date ?? "").localeCompare(a.done_date ?? "");
      const column = (col: string) => pagesIn.filter((c) => c.page!.column === col).sort(byPriority);
      const uniq = (v: (string | null)[]) => [...new Set(v.filter((x): x is string => !!x))].sort();
      const everything = [...pageCards, ...lines];
      // The Pages most recently written first.
      const recent = Object.keys(here)
        .reverse()
        .flatMap((path) => [
          ...pagesIn.filter((c) => c.path === path && !c.done),
          ...todos.filter((c) => c.path === path && !c.done),
        ]);
      const board: Board = {
        todo: [...column("todo"), ...todos.filter((c) => !c.done && c.status !== "in-progress").sort(byPriority)],
        awaiting: column("awaiting-you"),
        in_progress: [...column("doing"), ...todos.filter((c) => !c.done && c.status === "in-progress").sort(byPriority)],
        blocked: column("blocked"),
        done: [
          ...pagesIn.filter((c) => c.done && inWindow(c)).sort(newest),
          ...todos.filter((c) => c.done && inWindow(c)).sort(newest),
        ],
        recent,
        // The Pages most recently written last: a minute apart, the last a minute ago.
        modified: Object.fromEntries(
          Object.keys(here).map((path, i, all) => [path, Math.floor(Date.now() / 1000) - (all.length - i) * 60]),
        ),
        facets: {
          projects: uniq(everything.map((c) => c.project)),
          agents: uniq(everything.map((c) => c.agent)),
          kinds: uniq(everything.map((c) => c.kind)),
        },
      };
      return board;
    }
    case "insights": {
      const days = args.days as number;
      const space = (args.space as string | null) ?? null;
      if (![7, 14, 30, 90].includes(days)) throw `the range is 7, 14, 30 or 90 days, not ${days}`;
      if (F.options.insights) return F.options.insights(days, space);
      return emptyInsights(days, space ? [space] : F.spaces.filter((s) => s.exists).map((s) => s.name));
    }
    case "weekly_review": {
      // The core names the ISO week and writes the page (tested in Rust); the fake's today is in 2026-W52.
      const here = F.pagesOf(F.shown(args.space));
      const path = "reviews/weekly/2026-W52.md";
      if (path in here) return { path, created: false };
      here[path] = "---\ntype: review\nreview: weekly\nweek: 2026-W52\n---\n# Weekly review: 2026-W52\n";
      return { path, created: true };
    }
    case "plan_pipeline":
      return fakePipeline(F.pagesOf(F.shown(args.space)), args.path as string);
    case "plan_stack":
      return fakeStack(F.pagesOf(F.shown(args.space)), args.path as string);
    case "repo_status":
      F.shown(args.space);
      return F.repo[args.path as string] ?? null;
    case "plans": {
      const here = F.pagesOf(F.shown(args.space));
      const heading = (text: string) => text.split("\n").find((l) => l.startsWith("# "))?.slice(2).trim();
      const plans: Plan[] = Object.keys(here)
        .filter((p) => p.endsWith("/plan.md"))
        .sort()
        .reverse()
        .map((path) => {
          const folder = path.slice(0, -"/plan.md".length);
          const inside = Object.keys(here)
            .filter((p) => p.startsWith(`${folder}/`) && p !== path)
            .sort();
          const name = (p: string) => p.slice(p.lastIndexOf("/") + 1, -3);
          return {
            folder,
            path,
            title: heading(here[path]) ?? folder.slice(folder.lastIndexOf("/") + 1),
            state: fakeLabel(path, here[path]),
            column: fakeStatus(path, here[path]).column,
            done_date: front(here[path], "done"),
            // slate-core's plans_on_board: open, or done inside the Board's Done window.
            on_board: fakeStatus(path, here[path]).column !== "done" || fakeInDoneWindow((args.done as DoneWindow | undefined) ?? "this-week", front(here[path], "done")),
            specs: inside
              .filter((p) => front(here[p], "type") === "spec")
              .map((p) => ({ path: p, title: heading(here[p]) ?? name(p) })),
            rounds: inside
              .filter((p) => front(here[p], "type") === "grill-round")
              .map((p) => {
                const qs = fakeQuestions(here[p]);
                const open = qs.filter((q) => q.state === "open").length;
                return {
                  path: p,
                  title: heading(here[p]) ?? name(p),
                  status: front(here[p], "status") ?? (open ? "awaiting-you" : "answered"),
                  open,
                  total: qs.length,
                };
              }),
            tickets: inside
              .filter((p) => front(here[p], "type") === "ticket")
              .map((p) => ({
                path: p,
                id: front(here[p], "id") ?? name(p),
                title: heading(here[p]) ?? name(p),
                state: fakeLabel(p, here[p]),
                column: fakeStatus(p, here[p]).column,
              })),
          };
        });
      return plans;
    }
    case "no_project": {
      // Rough stand-in for the core's Space::unfiled (tested in Rust).
      const here = F.pagesOf(F.shown(args.space));
      const inbox = Object.keys(here)
        .filter((p) => /^[iI]nbox\//.test(p) && !/^[iI]nbox\/cards\.md$/.test(p))
        .sort();
      const planFolders = inbox.filter((p) => p.endsWith("/plan.md")).map((p) => p.slice(0, -"/plan.md".length));
      return inbox
        .filter((p) => p.endsWith("/plan.md") || !planFolders.some((f) => p.startsWith(`${f}/`)))
        .map((path) => {
          const plan = path.endsWith("/plan.md") || front(here[path], "type") === "plan";
          const name = path.endsWith("/plan.md") ? path.slice(0, -"/plan.md".length) : path.slice(0, -3);
          return {
            path,
            title: here[path].split("\n").find((l) => l.startsWith("# "))?.slice(2).trim() ?? name.slice(name.lastIndexOf("/") + 1),
            kind: plan ? "plan" : "note",
            state: fakeLabel(path, here[path]),
            column: plan || fakeStatus(path, here[path]).named ? fakeStatus(path, here[path]).column : null,
          };
        });
    }
    case "projects": {
      const space = F.shown(args.space);
      const here = F.pagesOf(space);
      const names = new Set(
        [...Object.keys(here), ...F.foldersOf(space).map((f) => `${f}/`)]
          .map((p) => /^[pP]rojects\/([^/]+)\//.exec(p)?.[1])
          .filter((n): n is string => !!n),
      );
      return [...names].sort().map((name) => ({
        name,
        folder: `projects/${name}`,
        plans: Object.keys(here).filter((p) => p.startsWith(`projects/${name}/`) && p.endsWith("/plan.md")).length,
      }));
    }
    case "file_plan": {
      // Rough stand-in for the core's file_plan (tested in Rust): the plan's
      // folder (or Page) moves to projects/<p>/plans/<name>/ with project: set.
      const here = F.pagesOf(F.shown(args.space));
      const [plan, project] = [args.plan as string, args.project as string];
      if (!(plan in here)) throw `no Page \`${plan}\` in Space \`${F.current}\``;
      if (!project || project.includes("/")) throw `\`${project}\` isn't a project name`;
      const folder = plan.endsWith("/plan.md") ? plan.slice(0, -"/plan.md".length) : null;
      let name = (folder ?? plan.slice(0, -3)).replace(/^.*\//, "").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
      if (!/^\d{4}-\d{2}-\d{2}-/.test(name)) name = `2026-12-24-${name}`;
      const target = `projects/${project}/plans/${name}`;
      if (Object.keys(here).some((p) => p.startsWith(`${target}/`))) throw `\`${target}\` is already there`;
      const moves: [string, string][] = folder
        ? Object.keys(here).filter((p) => p.startsWith(`${folder}/`)).map((p) => [p, `${target}${p.slice(folder.length)}`])
        : [[plan, `${target}/plan.md`]];
      for (const [from, to] of moves) {
        here[to] = here[from];
        delete here[from];
      }
      const text = here[`${target}/plan.md`];
      here[`${target}/plan.md`] = text.startsWith("---\n")
        ? text.replace(/\n---\n/, `\nproject: ${project}\n---\n`)
        : `---\nproject: ${project}\n---\n${text}`;
      return `${target}/plan.md`;
    }
    case "add_ticket": {
      // Rough stand-in for the core's add_ticket (tested in Rust).
      const here = F.pagesOf(F.shown(args.space));
      const plan = args.plan as string;
      const taken = Object.keys(here).filter((p) => p.startsWith(`${plan}/tickets/`)).length;
      const id = `TICK-${String(taken + 1).padStart(3, "0")}`;
      const slug = (args.title as string).toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
      const path = `${plan}/tickets/${id}-${slug}.md`;
      here[path] = `---\ntype: ticket\nid: ${id}\nstatus: todo\n---\n# ${id}: ${args.title}\n`;
      return path;
    }
    case "add_grill_round": {
      const here = F.pagesOf(F.shown(args.space));
      const plan = args.plan as string;
      const numbers = Object.keys(here)
        .filter((p) => p.startsWith(`${plan}/grill/round-`))
        .map((p) => Number(/round-(\d+)\.md$/.exec(p)?.[1] ?? 0));
      const next = Math.max(0, ...numbers) + 1;
      const path = `${plan}/grill/round-${String(next).padStart(2, "0")}.md`;
      here[path] = `---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill — round ${next}\n\n* [ ] **Q1 — ?**\n  * answer:\n`;
      return path;
    }
    case "cycle_state": {
      const here = F.pagesOf(F.shown(args.space));
      const path = args.path as string;
      const text = here[path] ?? "";
      const type = front(text, "type");
      const states =
        type === "plan" ? ["awaiting-you", "doing", "blocked", "done"] : type === "ticket" ? ["todo", "doing", "awaiting-you", "done"] : null;
      if (!states) throw `\`${path}\` isn't a plan or a ticket, so it has no status to cycle`;
      const read = fakeStatus(path, text);
      const next = states[(states.indexOf(read.named ? read.column : "") + 1) % states.length];
      delete here[path];
      here[path] = setFront(fakeMigrate(path, text), "status", next);
      return next;
    }
    case "recent_pages": {
      // The Pages most recently written first.
      const here = F.pagesOf(F.shown(args.space));
      const ages = F.options.ages;
      if (ages)
        return Object.entries(ages)
          .filter(([path]) => path in here)
          .sort((a, b) => a[1] - b[1])
          .slice(0, args.limit as number)
          .map(([path, age]) => ({ path, modified: Math.floor(Date.now() / 1000) - age }));
      return Object.keys(here)
        .reverse()
        .slice(0, args.limit as number)
        .map((path, i) => ({ path, modified: 1_800_000_000 - i * 60 }));
    }
    case "set_page_type":
    case "set_page_stage": {
      // Rough stand-in for the core's set_type / set_stage (tested in Rust): one line.
      const space = F.shown(args.space);
      const here = F.pagesOf(space);
      const path = args.path as string;
      if (here[path] === undefined) throw `There's no Page \`${path}\` in Space \`${space}\``;
      here[path] = cmd === "set_page_type" ? setFront(here[path], "type", args.kind as string) : setFront(here[path], "stage", args.stage as string);
      return null;
    }
    case "set_page": {
      // Rough stand-in for the core's set_page (tested in Rust).
      const space = F.shown(args.space);
      const here = F.pagesOf(space);
      const path = args.path as string;
      const edit = args.edit as PageEdit;
      let text = here[path];
      if (text === undefined) throw `There's no Page \`${path}\` in Space \`${space}\``;
      const card = fakePageCard(space, path, text);
      const target = edit.column ?? (edit.done === true ? "done" : edit.done === false && card?.done ? "todo" : undefined);
      if (front(text, "type") === "grill-round" && (target || edit.done !== undefined))
        throw `\`${path}\` is a grill round: it moves to Done by itself once every question is answered (answer them in the grill form, or with answer_grill), and isn't moved by hand`;
      if (target) {
        text = setFront(fakeMigrate(path, text), "status", target);
        if (target === "done") {
          if (!front(text, "done")) text = setFront(text, "done", FAKE_TODAY);
        } else text = removeFront(text, "done");
      }
      if (edit.priority) text = setFront(text, "priority", String(edit.priority));
      delete here[path];
      here[path] = text;
      return fakePageCard(space, path, text);
    }
    case "approve_spec": {
      // Rough stand-in for the core's approve_spec (tested in Rust).
      const space = F.shown(args.space);
      const here = F.pagesOf(space);
      const path = args.path as string;
      let text = here[path];
      if (text === undefined) throw `There's no Page \`${path}\` in Space \`${space}\``;
      if (front(text, "type") !== "spec") throw `\`${path}\` isn't a spec (\`type: spec\`): only a spec is approved`;
      text = setFront(setFront(fakeMigrate(path, text), "status", "todo"), "stage", "ready");
      delete here[path];
      here[path] = text;
      return fakePageCard(space, path, text);
    }
    case "add_card": {
      const here = F.pagesOf(F.shown(args.space));
      const title = (args.title as string).trim();
      if (!title) throw "a card's title is one line of text, not ``";
      const path = `inbox/${title}.md`;
      if (path in here) throw `\`${path}\` already exists in Space \`notes\``;
      here[path] = `---\nstatus: awaiting-you\ncreated: ${FAKE_TODAY}\n---\n# ${title}\n`;
      return path;
    }
    case "set_task": {
      const space = F.shown(args.space);
      const here = F.pagesOf(space);
      const id = args.id as string;
      const edit = args.edit as CardEdit;
      const [path, lineNo] = id.split(":");
      const card = fakeCards(space, path, here[path] ?? "").find((c) => c.id === id);
      if (!card) throw `line ${lineNo} of \`${path}\` has changed since it was read; read the tasks again`;
      if (card.round) throw `\`${path}\` is a grill round: its Card changes as its questions are answered; use answer_grill`;
      const lines = here[path].split("\n");
      let line = lines[card.line - 1];
      if (edit.status) line = setAttr(line, "status", edit.status);
      if (edit.priority) line = setAttr(line, "priority", String(edit.priority));
      if (edit.done === true && !card.done) line = setAttr(line.replace(/\[ \]/, "[x]"), "done", FAKE_TODAY);
      if (edit.done === false && card.done) line = line.replace(/\[[xX]\]/, "[ ]").replace(/ ?\[done: [^\]]*\]/, "");
      lines[card.line - 1] = line;
      here[path] = lines.join("\n");
      return fakeCards(space, path, here[path]).find((c) => c.line === card.line);
    }
    case "grill_questions": {
      const here = F.pagesOf(F.shown(args.space));
      const text = here[args.path as string];
      if (front(text ?? "", "type") !== "grill-round") throw `\`${args.path}\` isn't a grill round`;
      return fakeQuestions(text);
    }
    case "answer_grill": {
      const here = F.pagesOf(F.shown(args.space));
      const path = args.path as string;
      const q = fakeQuestions(here[path]).find((q) => q.id === args.question);
      if (!q) throw `no question \`${args.question}\` in \`${path}\``;
      if (q.state !== "open") throw `\`${q.id}\` in \`${path}\` is already answered`;
      const answer = (args.answer as string | null)?.trim() || null;
      if (!answer && !q.suggestion) throw `\`${q.id}\` in \`${path}\` has no suggestion to accept; give an answer`;
      const lines = here[path].split("\n");
      lines[q.line - 1] = lines[q.line - 1].replace("[ ]", "[x]");
      if (answer) {
        let j = q.line;
        while (j < lines.length && /^\s+\S/.test(lines[j]) && !/^\s+[-*+] answer:/.test(lines[j])) j++;
        if (/^\s+[-*+] answer:/.test(lines[j] ?? "")) lines[j] = lines[j].replace(/answer:.*$/, `answer: ${answer}`);
        else lines.splice(j, 0, `  * answer: ${answer}`);
      }
      here[path] = lines.join("\n");
      if (fakeQuestions(here[path]).every((q) => q.state !== "open"))
        here[path] = here[path].replace(/^status: .*$/m, `status: answered\ndone: ${FAKE_TODAY}`);
      return fakeQuestions(here[path]);
    }
    case "grill_round": {
      const text = args.text as string;
      if (front(text, "type") !== "grill-round") return null;
      const questions = fakeQuestions(text);
      const status =
        front(text, "status") ?? (questions.length && questions.every((q) => q.state !== "open") ? "answered" : "awaiting-you");
      return { status, questions };
    }
    case "reopen_grill": {
      const here = F.pagesOf(F.shown(args.space));
      const path = args.path as string;
      const q = fakeQuestions(here[path] ?? "").find((q) => q.id === args.question);
      if (!q) throw `no question \`${args.question}\` in \`${path}\``;
      if (q.state === "open") throw `\`${q.id}\` in \`${path}\` is already open`;
      const lines = here[path].split("\n");
      lines[q.line - 1] = lines[q.line - 1].replace(/\[[xX]\]/, "[ ]");
      // The answer is cleared (the bullet stays), so Accept records the suggestion.
      for (let j = q.line; j < lines.length && /^\s+\S/.test(lines[j]); j++)
        if (/^\s+[-*+] answer:/.test(lines[j])) {
          lines.splice(j + 1, bulletEnd(lines, j) - j - 1);
          lines[j] = lines[j].replace(/answer:.*$/, "answer:");
        }
      here[path] = lines.join("\n");
      if (front(here[path], "status") === "answered")
        here[path] = here[path].replace(/^status: .*$/m, "status: awaiting-you").replace(/^done: .*\n/m, "");
      return fakeQuestions(here[path]);
    }
    case "rephrase_grill": {
      const here = F.pagesOf(F.shown(args.space));
      const path = args.path as string;
      const q = fakeQuestions(here[path] ?? "").find((q) => q.id === args.question);
      if (!q) throw `no question \`${args.question}\` in \`${path}\``;
      if (q.state !== "open") throw `\`${q.id}\` in \`${path}\` is already answered; reopen it to ask for a rephrase`;
      if (!q.rephrase) {
        const lines = here[path].split("\n");
        let j = q.line;
        while (j < lines.length && /^\s+\S/.test(lines[j])) j++;
        lines.splice(j, 0, "  * rephrase: please");
        here[path] = lines.join("\n");
      }
      return fakeQuestions(here[path]);
    }
    case "add_task": {
      const here = F.pagesOf(F.shown(args.space));
      const title = (args.title as string).trim();
      if (!title) throw "a task's title is one line of text, not ``";
      const path = "inbox/cards.md";
      const line = `* [ ] ${title} [status: awaiting-you]\n`;
      const before = here[path] ?? "";
      delete here[path];
      here[path] = before + line;
      return path;
    }
    case "today_date":
      return FAKE_TODAY;
    case "today":
      return F.spaces
        .filter((s) => s.exists)
        .map((s) => {
          const cards = Object.entries(F.pagesOf(s.name))
            .flatMap(([path, text]) => fakeCards(s.name, path, text))
            .filter((c) => !c.done && !c.personal);
          const open = (status: string) => cards.filter((c) => c.status === status).sort(byPriority);
          const board = fakeLinkedCards(s.name, F.pagesOf(s.name));
          // slate-core's in-progress guard, as on the Board: a guarded card loses its step.
          for (const c of board) if (F.guards[c.path]) Object.assign(c.page!, { run: null, guard: F.guards[c.path] });
          const column = (id: string) => board.filter((p) => p.page?.column === id).sort(byPriority);
          const pages = column("awaiting-you");
          // A grill round is a line Card and a Page card: shown once.
          const once = (cs: Card[]) => cs.filter((c) => c.kind !== "grill" || !pages.some((p) => p.path === c.path));
          // Doing and Blocked are the Board's: a line Card on a Page card shown here counts as that card.
          const pagesInProgress = column("doing");
          const pagesBlocked = column("blocked");
          const shown = [...pages, ...pagesInProgress, ...pagesBlocked];
          const offBoard = (cs: Card[]) => cs.filter((c) => !shown.some((p) => p.path === c.path));
          return {
            space: s.name,
            pages,
            pages_in_progress: pagesInProgress,
            pages_blocked: pagesBlocked,
            awaiting: once(open("awaiting-you")),
            in_progress: offBoard(open("in-progress")),
            blocked: offBoard(open("blocked")),
          };
        });
    case "todos":
      // Rough stand-in for the core's todo lists (tested in Rust).
      return F.spaces
        .filter((s) => s.exists)
        .map((s) => {
          const here = F.pagesOf(s.name);
          const paths = Object.keys(here).sort((a, b) => Number(a !== "todo.md") - Number(b !== "todo.md") || a.localeCompare(b));
          const cards = paths.flatMap((path) => fakeCards(s.name, path, here[path])).filter((c) => c.personal);
          return {
            space: s.name,
            path: "todo.md",
            today: cards.filter((c) => !c.done && (!c.due || c.due <= FAKE_TODAY)),
            upcoming: cards
              .filter((c) => !c.done && !!c.due && c.due > FAKE_TODAY)
              .sort((a, b) => a.due!.localeCompare(b.due!)),
            done_today: cards.filter((c) => c.done && c.done_date === FAKE_TODAY),
          };
        });
    case "add_todo": {
      const here = F.pagesOf(F.shown(args.space));
      const title = (args.title as string).trim();
      if (!title) throw "a task's title is one line of text, not ``";
      const before = here["todo.md"] ?? "";
      delete here["todo.md"];
      here["todo.md"] = `${before}* [ ] ${title}\n`;
      return "todo.md";
    }
    case "push_todo": {
      const space = F.shown(args.space);
      const here = F.pagesOf(space);
      const id = args.id as string;
      const path = id.split(":")[0];
      const card = fakeCards(space, path, here[path] ?? "").find((c) => c.id === id);
      if (!card) throw `line ${id.split(":")[1]} of \`${path}\` has changed since it was read; read the tasks again`;
      const lines = here[path].split("\n");
      lines[card.line - 1] = setAttr(lines[card.line - 1], "due", FAKE_TOMORROW);
      here[path] = lines.join("\n");
      return fakeCards(space, path, here[path]).find((c) => c.line === card.line);
    }
    case "delete_todo": {
      const space = F.shown(args.space);
      const here = F.pagesOf(space);
      const id = args.id as string;
      const path = id.split(":")[0];
      const card = fakeCards(space, path, here[path] ?? "").find((c) => c.id === id);
      if (!card) throw `line ${id.split(":")[1]} of \`${path}\` has changed since it was read; read the tasks again`;
      if (!card.personal) throw `Task \`${id}\` isn't a todo (on \`todo.md\`, or \`status: todo\`)`;
      const lines = here[path].split("\n");
      lines.splice(card.line - 1, 1);
      here[path] = lines.join("\n");
      return null;
    }
    case "make_plan": {
      const space = F.shown(args.space);
      const here = F.pagesOf(space);
      const id = args.id as string;
      const path = id.split(":")[0];
      const card = fakeCards(space, path, here[path] ?? "").find((c) => c.id === id);
      if (!card) throw `line ${id.split(":")[1]} of \`${path}\` has changed since it was read; read the tasks again`;
      const plan = `inbox/${card.title}.md`;
      if (plan in here) throw `\`${plan}\` already exists in Space \`${space}\`; give another title or \`path\``;
      // As the Plan template (core/templates/plan.md) has it.
      here[plan] = `---\ntype: plan\nstatus: awaiting-you\nstage: draft\n---\n# ${card.title}\n\n* [ ] Grill ${card.title} [status: awaiting-you]\n\n## Problem\n\n## Decisions\n`;
      const lines = here[path].split("\n");
      const attrs = attributesOf(lines[card.line - 1]).filter((a) => a.key !== "done");
      lines[card.line - 1] =
        `${/^\s*[-*+] /.exec(lines[card.line - 1])![0]}[x] [[${plan.slice(0, -3)}]]` +
        attrs.map((a) => ` [${a.key}: ${a.value}]`).join("") +
        ` [done: ${FAKE_TODAY}]`;
      here[path] = lines.join("\n");
      return plan;
    }
    default:
      return UNHANDLED;
  }
}

/** slate-core's DoneRange::includes for something done on `date`, as of FAKE_TODAY (a Thursday; its week from Monday 2026-12-21). */
function fakeInDoneWindow(window: DoneWindow, date: string | null): boolean {
  if (window === "all") return true;
  if (!date) return false;
  return window === "this-week" ? date >= DONE_SINCE : date >= "2026-12-14" && date < DONE_SINCE;
}

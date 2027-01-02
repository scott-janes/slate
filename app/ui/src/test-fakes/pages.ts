// The fake backend's commands for Spaces, Pages, settings,
// links, templates, search, pins, images and quick capture.
import { type AppMode, type Capture, type Density, type Card, type McpAccess, SEMANTIC_PROGRESS_EVENT, type Settings } from "../lib/api";
import { emit } from "@tauri-apps/api/event";
import { resolveRelative } from "../lib/links";
import { BUILT_IN_TEMPLATES, fakeKeysProblem, spaceInfo, SEMANTIC_OFF, FAKE_MODEL_BYTES } from "./defaults";
import { front } from "./rules";
import { type FakeState, UNHANDLED } from "./state";

/** Answers `cmd` if it is one of this area's commands, else `UNHANDLED`. */
export function pagesCommands(F: FakeState, cmd: string, args: Record<string, unknown>): unknown {
  switch (cmd) {
    case "space":
      return F.spaceView();
    case "spaces":
      return F.spaces;
    case "open_space":
      return null;
    case "switch_space":
      F.current = args.name as string;
      F.reopen = null;
      return F.spaceView();
    case "create_space":
      F.spaces = F.spaces.map((s) => (s.name === F.current ? { ...s, exists: true } : s));
      return F.spaceView();
    case "clone_missing_space":
      if (String(args.url).includes("bad")) throw "remote unreachable";
      F.spaces = F.spaces.map((s) => (s.name === F.current ? { ...s, exists: true } : s));
      return F.spaceView();
    case "add_space": {
      // The core's checks are tested in Rust; these stand in for them.
      const name = args.name as string;
      if (!/^[a-z0-9][a-z0-9-]*$/.test(name) || name === "page" || name === "open")
        throw `\`${name}\` isn't a valid Space name`;
      if (F.spaces.some((s) => s.name === name)) throw `\`${name}\` is listed twice`;
      F.spaces = [...F.spaces, spaceInfo(name, { path: args.path as string })];
      return F.spaces;
    }
    case "set_mcp_access":
      F.spaces = F.spaces.map((s) => (s.name === args.name ? { ...s, mcp: args.access as McpAccess } : s));
      return F.spaces;
    case "pick_folder":
      return F.options.picked ?? null;
    case "set_open_page":
      return null;
    case "set_mode":
      F.mode = args.mode as AppMode;
      return null;
    case "board_density":
      return F.density;
    case "set_board_density":
      F.density = args.density as Density;
      return null;
    case "read_page":
      return F.pagesOf(F.shown(args.space))[args.path as string];
    case "save_page": {
      // Refused, as the core does, when the disk no longer has the text the edits were based on.
      const here = F.pagesOf(F.shown(args.space));
      const path = args.path as string;
      const disk = here[path];
      if (disk !== undefined && disk !== args.base) return { kind: "changed", disk };
      here[path] = args.text as string;
      return { kind: "saved" };
    }
    case "toggle_task": {
      // Flips the box like the core does (its Done dates are tested in Rust).
      const here = F.pagesOf(F.shown(args.space));
      const path = args.path as string;
      const lines = here[path].split("\n");
      const i = (args.line as number) - 1;
      if (lines[i] !== args.text) throw `line ${args.line} of \`${path}\` has changed since it was read`;
      const done = /^\s*[*+-] \[ \]/.test(lines[i]);
      lines[i] = lines[i].replace(/\[[ xX]\]/, done ? "[x]" : "[ ]");
      here[path] = lines.join("\n");
      return { done, text: here[path] };
    }
    // Stand-ins for the core's Page files (its path checks are tested in Rust).
    case "create_page": {
      const here = F.pagesOf(F.shown(args.space));
      const path = args.path as string;
      if (path in here) throw `there is already a Page \`${path}\` in Space \`${F.current}\``;
      here[path] = "";
      return null;
    }
    case "move_page": {
      const here = F.pagesOf(F.shown(args.space));
      const [from, to] = [args.from as string, args.to as string];
      if (!(from in here)) throw `no Page \`${from}\` in Space \`${F.current}\``;
      if (to in here) throw `there is already a Page \`${to}\` in Space \`${F.current}\``;
      here[to] = here[from];
      delete here[from];
      // The pin follows the Page (slate-core's move_page).
      const moved = F.pins[F.shown(args.space)];
      if (moved) F.pins[F.shown(args.space)] = moved.map((p) => (p === from ? to : p));
      return null;
    }
    case "delete_page": {
      const here = F.pagesOf(F.shown(args.space));
      const path = args.path as string;
      if (!(path in here)) throw `no Page \`${path}\` in Space \`${F.current}\``;
      delete here[path];
      const unpinned = F.pins[F.shown(args.space)];
      if (unpinned) F.pins[F.shown(args.space)] = unpinned.filter((p) => p !== path);
      return `/data/${F.current}/trash/${path.replace(/\.md$/, "")}.2026-12-24T09-30-00.md`;
    }
    case "create_folder": {
      const space = F.shown(args.space);
      const path = args.path as string;
      if (F.foldersOf(space).includes(path)) throw `there is already a folder \`${path}\` in Space \`${space}\``;
      (F.madeFolders[space] ??= new Set()).add(path);
      return null;
    }
    case "keep_conflict": {
      const space = F.shown(args.space);
      const path = args.path as string;
      const file = `/data/${space}/conflicts/${path.replace(/\.md$/, "")}.2026-12-24T09-30-00.md`;
      F.kept.push({ space, path, text: args.text as string, file });
      return file;
    }
    case "page_counts": {
      // Rough stand-ins for the core's Card and grill parsing (tested in Rust).
      const lines = (args.text as string).split("\n");
      const round = lines.includes("type: grill-round");
      return {
        cards: lines.filter((l) => /^\s*[-*+] \[ \] .*\[status: /.test(l)).length,
        questions: round ? lines.filter((l) => /^[-*+] \[ \] /.test(l)).length : 0,
      };
    }
    // Rough stand-ins for Copy link, Copy for agent and links (the core's rules are tested in Rust).
    case "copy_link": {
      const space = F.shown(args.space);
      const here = F.pagesOf(space);
      const path = args.path as string;
      if (!(path in here)) throw `no Page \`${path}\` in Space \`${space}\``;
      return `slate://${space}/page/${F.ensureUid(space, path)}`;
    }
    case "copy_for_agent": {
      const space = F.shown(args.space);
      const path = args.path as string;
      const text = F.pagesOf(space)[path] ?? "";
      const type = front(text, "type");
      const state = front(text, "state") ?? front(text, "status");
      const plan = type === "plan" ? ({ draft: "grill", grilled: "spec" } as Record<string, string>)[state ?? ""] : undefined;
      const byType: Record<string, string> = { "grill-round": "grill", spec: "tickets", ticket: "build", handoff: "pickup" };
      const command = (args.step as string | null) ?? plan ?? byType[type ?? ""] ?? (/^[Ii]nbox\//.test(path) ? "triage" : null);
      if (!command)
        throw `Copy for agent has no \`/sw:\` command for \`${path}\` (${type ? `\`type: ${type}\`` : "no `type:`"}); it knows draft and grilled plans, grill rounds, specs, tickets, handoffs and Inbox Pages`;
      return `/sw:${command} "slate://${space}/page/${F.ensureUid(space, path)}"`;
    }
    case "open_link":
    case "open_external":
      return null;
    case "clipboard_text":
      return F.system.clipboard;
    case "set_clipboard_text":
      F.system.clipboard = args.text as string;
      return null;
    case "settings":
      return F.view();
    case "save_settings": {
      const problem = fakeKeysProblem((args.settings as Settings).keys);
      if (problem) throw problem;
      // Like the app: `[semantic].enabled` is switched only by
      // enable/disable_semantic; `[semantic].model` saves with the settings.
      F.settings = { ...(args.settings as Settings), semantic: (args.settings as Settings).semantic ?? F.settings.semantic };
      return F.view();
    }
    // Stand-ins for the core's templates (tested in Rust).
    case "templates": {
      const here = F.pagesOf(F.shown(args.space));
      const own = Object.keys(here)
        .filter((p) => /^templates\/[^/]+\.md$/.test(p) && front(here[p], "type") === "template")
        .sort();
      const name = (p: string) => p.slice("templates/".length, -3);
      return [
        ...BUILT_IN_TEMPLATES.map((n) => {
          const over = own.find((p) => name(p).toLowerCase() === n.toLowerCase());
          return over
            ? { name: n, source: "space", path: over, text: here[over] }
            : { name: n, source: "built-in", path: null, text: `---\ntype: ${n.toLowerCase()}\n---\n# {{title}}\n` };
        }),
        ...own
          .filter((p) => !BUILT_IN_TEMPLATES.some((n) => n.toLowerCase() === name(p).toLowerCase()))
          .map((p) => ({ name: name(p), source: "space", path: p, text: here[p] })),
      ];
    }
    case "create_from_template": {
      const here = F.pagesOf(F.shown(args.space));
      const title = (args.title as string).trim();
      if (!title) throw "the title is empty; give the new Page a title";
      const path = (args.path as string | null) ?? `inbox/${title.replace(/[/\\]/g, "-")}.md`;
      if (path in here) throw `\`${path}\` already exists in Space \`${F.current}\`; give another title or \`path\``;
      here[path] = `# ${title}\n\nFrom ${args.template}.\n`;
      return path;
    }
    case "create_template": {
      const here = F.pagesOf(F.shown(args.space));
      const name = (args.name as string).trim();
      if (!name) throw "the name is empty; give the new template a name";
      const path = `templates/${name}.md`;
      if (path in here) throw `\`${path}\` already exists in Space \`${F.current}\`; give another title or \`path\``;
      here[path] = '---\ntype: template\ncreated: "{{date}}"\n---\n# {{title}}\n\n';
      return path;
    }
    // Stand-in for the core's links graph (tested in Rust): wiki links and relative .md links.
    case "search": {
      // A rough stand-in for slate-core's index (its rules are tested in
      // Rust): every word must be in the Page (any case, the last as a
      // prefix) outside its frontmatter, which plain words never match
      // (`fm:` isn't faked); the hit's line is the first with the most of them.
      const here = F.pagesOf(F.shown(args.space));
      const query = (args.query as string).toLowerCase();
      const words = query.split(/[^\p{L}\p{N}]+/u).filter(Boolean);
      const typing = !/\s$/.test(query);
      if (!words.length) return { hits: [], total: 0 };
      const tokens = (line: string) => [...line.matchAll(/[\p{L}\p{N}]+/gu)];
      const hits = Object.entries(here)
        .sort(([a], [b]) => a.localeCompare(b))
        .flatMap(([path, text]) => {
          const is = (token: string, w: number) =>
            token === words[w] || (typing && w === words.length - 1 && token.startsWith(words[w]));
          const lines = text.split("\n");
          const fence = lines[0] === "---" ? lines.indexOf("---", 1) : -1;
          if (fence > 0) lines.fill("", 0, fence + 1);
          const found = (line: string) => new Set(tokens(line.toLowerCase()).flatMap((t) => words.flatMap((_, w) => (is(t[0], w) ? [w] : []))));
          const all = found(`${path} ${lines.join("\n")}`);
          if (all.size < words.length) return [];
          let best = -1;
          lines.forEach((line, i) => {
            if (found(line).size > (best < 0 ? 0 : found(lines[best]).size)) best = i;
          });
          const raw = lines[Math.max(best, 0)];
          const snippet = raw.trim();
          const lead = Array.from(raw).length - Array.from(raw.trimStart()).length;
          const ranges = tokens(raw.toLowerCase())
            .filter((t) => words.some((_, w) => is(t[0], w)))
            .map((t) => {
              const from = Array.from(raw.slice(0, t.index)).length - lead;
              return [from, from + Array.from(t[0]).length] as [number, number];
            });
          const heading = lines.find((l) => l.startsWith("# "));
          const title = heading ? heading.slice(2).trim() : (path.split("/").pop() ?? path).replace(/\.md$/, "");
          return [{ path, title, line: Math.max(best, 0) + 1, snippet, ranges, score: 1 }];
        });
      return { hits: hits.slice(0, (args.limit as number | undefined) ?? 50), total: hits.length };
    }
    case "search_indexing":
      return F.indexing.on;
    case "semantic_status":
      return F.semanticStatus();
    case "enable_semantic":
      return (async () => {
        // The download's progress, as the app sends it.
        if (!F.semantic.downloaded) {
          await emit(SEMANTIC_PROGRESS_EVENT, [FAKE_MODEL_BYTES / 2, FAKE_MODEL_BYTES]);
          await emit(SEMANTIC_PROGRESS_EVENT, [FAKE_MODEL_BYTES, FAKE_MODEL_BYTES]);
        }
        F.semantic.enabled = F.semantic.downloaded = true;
        F.settings = { ...F.settings, semantic: { enabled: true, model: F.settings.semantic?.model ?? "" } };
        return F.semanticStatus();
      })();
    case "disable_semantic":
      F.semantic.enabled = false;
      F.settings = { ...F.settings, semantic: { enabled: false, model: F.settings.semantic?.model ?? "" } };
      return F.semanticStatus();
    case "semantic_model_list":
      return F.modelRows();
    case "semantic_model_download":
      return (async () => {
        const id = args.id as string;
        const row = F.modelRows().find((r) => r.id === id);
        if (!row) throw `no embedder model \`${id}\``;
        // The download's progress, as the app sends it.
        if (!F.modelFiles.has(id)) {
          await emit(SEMANTIC_PROGRESS_EVENT, [row.bytes / 2, row.bytes]);
          await emit(SEMANTIC_PROGRESS_EVENT, [row.bytes, row.bytes]);
        }
        F.modelFiles.add(id);
        return F.semanticStatus();
      })();
    case "semantic_model_delete": {
      const id = args.id as string;
      const active = F.settings.semantic?.model || "all-MiniLM-L6-v2";
      if (id === active)
        throw `\`${id}\` is the model semantic search uses: pick another model in Settings → Search first`;
      if (!F.modelRows().some((r) => r.id === id))
        throw `no embedder model \`${id}\`: ${F.modelRows().map((r) => r.id).join(", ")}`;
      F.modelFiles.delete(id);
      return F.semanticStatus();
    }
    case "semantic_search": {
      if (!F.semantic.enabled) throw SEMANTIC_OFF;
      const query = args.query as string;
      if (!query.trim()) return { hits: [], total: 0 };
      return F.closest(F.shown(args.space), F.wordsOf(query), null, (args.limit as number | undefined) ?? 50);
    }
    case "similar_pages": {
      if (!F.semantic.enabled) throw SEMANTIC_OFF;
      const here = F.pagesOf(F.shown(args.space));
      const text = here[args.path as string];
      if (text === undefined) return { hits: [], total: 0 };
      const body = text.replace(/^---\n[\s\S]*?\n---\n/, "").split("\n").filter((l) => !/^\s*#/.test(l)).join("\n");
      return F.closest(F.shown(args.space), F.wordsOf(body), args.path as string, (args.limit as number | undefined) ?? 20, 2);
    }
    case "backlinks": {
      const here = F.pagesOf(F.shown(args.space));
      const target = (args.path as string).replace(/(\.md)?$/, ".md");
      const out: { path: string; title: string; line: number; text: string }[] = [];
      for (const [path, text] of Object.entries(here).sort(([a], [b]) => a.localeCompare(b))) {
        if (path === target) continue;
        const title = headingOf(text) ?? path.replace(/^.*\//, "").replace(/\.md$/, "");
        text.split("\n").forEach((line, i) => {
          const wiki = [...line.matchAll(/\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|[^\]]*)?\]\]/g)].map((m) => `${m[1].trim()}.md`);
          const rel = [...line.matchAll(/\]\(([^)]+)\)/g)].map((m) => resolveRelative(path, m[1]));
          for (const t of [...wiki, ...rel]) if (t === target) out.push({ path, title, line: i + 1, text: line.trim() });
        });
      }
      return out;
    }
    case "unlinked_mentions": {
      // A rough stand-in for slate-core's `mentions` (its rule is tested in
      // Rust): the title, any case, on word boundaries, outside links,
      // inline code, fences and frontmatter.
      const here = F.pagesOf(F.shown(args.space));
      const target = args.path as string;
      const heading = headingOf(here[target] ?? "");
      if (!heading) return { title: null, mentions: [] };
      const wanted = new RegExp(`(?<![\\p{L}\\p{N}_])${heading.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(?![\\p{L}\\p{N}_])`, "giu");
      const out: unknown[] = [];
      for (const [path, text] of Object.entries(here).sort(([a], [b]) => a.localeCompare(b))) {
        if (path === target) continue;
        const title = headingOf(text) ?? path.replace(/^.*\//, "").replace(/\.md$/, "");
        let fenced = false;
        const lines = text.split("\n");
        const fence = lines[0] === "---" ? lines.indexOf("---", 1) : -1;
        lines.forEach((raw, i) => {
          if (i <= fence) return;
          if (/^\s{0,3}(```|~~~)/.test(raw)) return void (fenced = !fenced);
          if (fenced) return;
          const open = raw.replace(/\[\[[^\]]*\]\]|\[[^\]]*\]\([^)]*\)|`[^`]*`|<[^>]*:\/\/[^>]*>|https?:\/\/\S*/g, (m) => " ".repeat(m.length));
          for (const m of open.matchAll(wanted))
            out.push({ path, title, line: i + 1, text: raw.trim(), column: new TextEncoder().encode(raw.slice(0, m.index)).length, found: raw.slice(m.index, m.index + m[0].length) });
        });
      }
      return { title: heading, mentions: out };
    }
    case "link_mention": {
      const here = F.pagesOf(F.shown(args.space));
      const m = args.mention as { path: string; line: number; text: string; column: number; found: string };
      const lines = here[m.path].split("\n");
      const raw = lines[m.line - 1];
      const at = new TextDecoder().decode(new TextEncoder().encode(raw).slice(0, m.column)).length;
      if (raw.slice(at, at + m.found.length) !== m.found) throw `\`${m.path}\` changed: line ${m.line} no longer says "${m.found}" there`;
      lines[m.line - 1] = `${raw.slice(0, at)}[[${(args.target as string).replace(/\.md$/, "")}|${m.found}]]${raw.slice(at + m.found.length)}`;
      here[m.path] = lines.join("\n");
      return null;
    }
    case "pins":
      return F.pins[args.space as string] ?? [];
    case "pin_page": {
      const list = (F.pins[args.space as string] ??= []);
      const path = args.path as string;
      if (!list.includes(path)) {
        if (list.length >= 4) throw `Space \`${args.space}\` already has 4 pins; remove one first (SPC h h)`;
        list.push(path);
      }
      return [...list];
    }
    case "save_image": {
      // Rough stand-in for slate-core's `save_image` (tested in Rust).
      F.shown(args.space);
      const page = args.path as string;
      const ext = (args.ext as string).toLowerCase();
      if (!["png", "jpg", "jpeg", "gif", "webp"].includes(ext)) throw `slate saves png, jpg, jpeg, gif and webp images, not \`${ext}\``;
      const folder = page.slice(0, page.lastIndexOf("/") + 1);
      const slug = page.slice(folder.length, -3).toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "page";
      let n = 1;
      while (Object.keys(F.images).some((p) => p.startsWith(`${folder}assets/${slug}-${n}.`))) n++;
      F.images[`${folder}assets/${slug}-${n}.${ext}`] = args.data as string;
      return `assets/${slug}-${n}.${ext}`;
    }
    case "page_image": {
      F.shown(args.space);
      const page = args.path as string;
      const path = page.slice(0, page.lastIndexOf("/") + 1) + decodeURIComponent(args.link as string);
      const data = F.images[path];
      if (data === undefined) throw `\`${args.link}\` isn't an image file inside Space \`${args.space}\``;
      const ext = path.slice(path.lastIndexOf(".") + 1);
      return `data:image/${ext === "jpg" ? "jpeg" : ext};base64,${data}`;
    }
    case "set_pins":
      F.pins[args.space as string] = [...(args.pins as string[])];
      return [...F.pins[args.space as string]];
    case "take_capture": {
      const asked = F.options.startedByCapture ?? false;
      F.options.startedByCapture = false;
      return asked;
    }
    case "capture_target":
    case "capture": {
      // Rough stand-in for slate-core's quick capture (tested in Rust):
      // the default Space's todo.md, or its Inbox's slug-named note.
      const capture = args.capture as Capture;
      const text = capture.text.trim();
      if (!text || text.includes("\n")) throw `a task's title is one line of text, not \`${text}\``;
      const space = (F.spaces.find((s) => s.default) ?? F.spaces[0]).name;
      const here = F.pagesOf(space);
      let path = "todo.md";
      if (capture.kind === "note") {
        const inbox = Object.keys(here).some((p) => p.startsWith("Inbox/")) ? "Inbox" : "inbox";
        const name = text.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "note";
        path = `${inbox}/${name}.md`;
        for (let n = 2; path in here; n++) path = `${inbox}/${name}-${n}.md`;
      }
      if (cmd === "capture") {
        if (capture.kind === "todo") {
          const before = here["todo.md"] ?? "";
          delete here["todo.md"];
          here["todo.md"] = `${before}* [ ] ${text}\n`;
        } else {
          here[path] = `---\ntype: note\nstage: needs-triage\ncategory: note\ncreated: 2026-12-24\n---\n# ${text}\n`;
        }
      }
      return { space, path };
    }
    default:
      return UNHANDLED;
  }
}

/** A Page's first `# ` heading, as slate-core reads its title. */
function headingOf(text: string): string | null {
  return /^# (.+)$/m.exec(text.replace(/^---\n[\s\S]*?\n---\n/, ""))?.[1].trim() ?? null;
}

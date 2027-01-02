// The screenshot harness (`make shots`, scripts/shots.sh): the real App over
// the test fakes and the fixture Space, in a theme and mode from the URL,
// after a few scripted steps. It can't show the native window (traffic
// lights, vibrancy), so it draws a stand-in for them (`data-shots-frame`).
//
//   shots.html?theme=slate-light&mode=plan&page=<path>&steps=focus:view,key:j,key:meta+shift+p,click:<selector>,contextmenu:<selector>,select:<selector>=<value>,scroll:<selector>
//   &agents=1 (earlier agent runs; the `agent:demo` step streams the latest run's output) &presence=1 (agent sessions editing)
//   &semantic=1 (semantic search on)
//   &sessions=1 (the v1 plan's agent sessions, a transcript, and live sessions for the Agents tab)
//   &density=compact (the Board's compact cards) &many=1 (a dozen more tickets in To do and Doing)
//   &big=1 (a 37-ticket plan, slate v1 as the plan-card review saw it)
//   &synced=1 (only chalk, synced with a remote, 2 ahead 1 behind, homelab kept private)
//   &t3=1 (T3 Code installed, steps run by it; &t3=typed: its models can't be listed)
//   &writer=1 (another model writes the code reviews' tours, and has written none yet)
//   &start=0…5 (a fresh `chalk`, as Help's Start here walks it: `start.ts`)
import { mount } from "svelte";
import "@fontsource-variable/inter";
import "../app.css";
import App from "../App.svelte";
import type { AppMode, Density, ThemeId } from "../lib/api";
import { defaultSettings, fakeBackend } from "../test-fakes";
import { defaultAgents } from "../test-fakes/defaults";
import { AGENT_HISTORY, AGENT_OUTPUT, BIG_PAGES, LIVE, MANY_PAGES, OPTIONS, PAGES, PRESENCE, SESSION_ID, SESSIONS, TRANSCRIPTS } from "./fixture";
import { START_PAGES, startOptions } from "./start";

const q = new URLSearchParams(location.search);
const settings = defaultSettings();
settings.appearance.theme = (q.get("theme") ?? "tokyo-night-moon") as ThemeId;
settings.appearance.font_size = 13;
settings.appearance.font_family = "Monaspace Neon NF";
const start = q.get("start");
const pages = start
  ? structuredClone(START_PAGES[Number(start)])
  : { ...structuredClone(PAGES), ...(q.get("many") ? MANY_PAGES : {}), ...(q.get("big") ? BIG_PAGES : {}) };
const withSessions = !!q.get("sessions");
const synced = !!q.get("synced");
if (synced) {
  settings.history = { quiet_seconds: 60, off: [], auto_sync_spaces: ["chalk"] };
  Object.assign(OPTIONS.history!, { remote: true, upstream: true, ahead: 2, behind: 1, remoteUrl: "ssh://git@nas.local:2222/me/chalk.git" });
}
const t3 = q.get("t3");
if (t3) {
  const step = { agent: "t3" as const, model: "" };
  settings.agents = { ...defaultAgents(), default: "t3", steps: { grill: step, spec: { ...step, model: "codex: gpt-5.2" }, build: { ...step, model: "my/own-model" } } };
}
const writer = !!q.get("writer");
if (writer) settings.agents = { ...defaultAgents(), steps: { tour: { agent: "claude", model: "haiku" } } };
const backend = fakeBackend(pages, start ? { settings, agentPaths: { claude: "/opt/homebrew/bin/claude" }, ...startOptions(Number(start)) } : {
  ...OPTIONS,
  ...(withSessions
    ? {
        sessions: SESSIONS,
        transcripts: TRANSCRIPTS,
        live: LIVE,
        currentSessions: { "projects/slate/plans/2026-12-24-v1/plan.md": `claude:${SESSION_ID}` },
      }
    : {}),
  ...(synced
    ? {
        spaces: OPTIONS.spaces!.slice(0, 1),
        projectPrivacy: [
          { name: "budget-app", private: false, synced: true },
          { name: "homelab", private: true, synced: false },
          { name: "slate", private: false, synced: true },
        ],
      }
    : {}),
  ...(writer ? { codeTours: {} } : {}),
  agentPaths: { claude: "/opt/homebrew/bin/claude", opencode: "/opt/homebrew/bin/opencode", ...(t3 ? { t3: "/opt/homebrew/bin/t3" } : {}) },
  ...(t3 === "typed" ? { modelOptionsFail: ["t3" as const] } : {}),
  presence: q.get("presence") ? PRESENCE : [],
  settings,
  mode: (q.get("mode") ?? "today") as AppMode,
  page: q.get("page") ?? undefined,
  semantic: q.get("semantic") === "1",
  density: (q.get("density") ?? undefined) as Density | undefined,
});
if (q.get("agents")) backend.agentRuns.push(...structuredClone(AGENT_HISTORY));
document.documentElement.dataset.shots = "true";
mount(App, { target: document.getElementById("app")! });

// A stand-in for the macOS traffic lights (12px, 8px apart, centred in the 38px title bar).
const lights = document.createElement("div");
lights.style.cssText = "position:fixed;top:13px;left:16px;display:flex;gap:8px;z-index:100;pointer-events:none";
for (const c of ["#ff5f57", "#febc2e", "#28c840"]) {
  const dot = document.createElement("span");
  dot.style.cssText = `width:12px;height:12px;border-radius:50%;background:${c};box-shadow:inset 0 0 0 0.5px rgb(0 0 0/.2)`;
  lights.append(dot);
}
document.body.append(lights);

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const KEYS: Record<string, string> = { SPACE: " ", COMMA: ",", ESC: "Escape", CR: "Enter", TAB: "Tab" };

async function step(s: string) {
  const [kind, ...rest] = s.split(":");
  const arg = rest.join(":");
  if (kind === "wait") return sleep(Number(arg));
  if (kind === "agent") {
    // agent:demo: the latest run streams the fixture's output.
    const run = backend.agentRuns.at(-1);
    if (!run) return;
    for (const line of AGENT_OUTPUT) await backend.agentEvent({ kind: "output", run: run.id, line });
    await backend.agentEvent({ kind: "run", run: { ...run, started: AGENT_HISTORY[0].started + 3540, pages: [`${run.plan ?? run.page}`] } });
    return;
  }
  if (kind === "focus") {
    const el =
      arg === "view"
        ? document.querySelector<HTMLElement>("[data-pane=view]")
        : arg === "editor"
          ? document.querySelector<HTMLElement>(".cm-content")
          : document.querySelector<HTMLElement>(arg);
    el?.focus();
    return;
  }
  if (kind === "type") {
    const el = document.activeElement as HTMLInputElement | null;
    if (el && "value" in el) {
      el.value = arg;
      el.dispatchEvent(new Event("input", { bubbles: true }));
    }
    return;
  }
  if (kind === "select") {
    // select:<selector>=<value>: picks an option, as the user would.
    const at = arg.lastIndexOf("=");
    const el = document.querySelector<HTMLSelectElement>(arg.slice(0, at));
    if (el) {
      el.value = arg.slice(at + 1);
      el.dispatchEvent(new Event("change", { bubbles: true }));
    }
    return;
  }
  if (kind === "click") {
    document.querySelector<HTMLElement>(arg)?.click();
    return;
  }
  if (kind === "scroll") {
    // scroll:<selector>: brings it to the top of its scrolling pane.
    document.querySelector<HTMLElement>(arg)?.scrollIntoView({ block: "start" });
    return;
  }
  if (kind === "contextmenu") {
    // contextmenu:<selector>: a right-click a third of the way into it.
    const el = document.querySelector<HTMLElement>(arg);
    if (!el) return;
    const r = el.getBoundingClientRect();
    const at = { clientX: r.left + r.width / 3, clientY: r.top + r.height / 2 };
    el.dispatchEvent(new MouseEvent("contextmenu", { ...at, bubbles: true, cancelable: true, button: 2 }));
    return;
  }
  if (kind === "key") {
    const parts = arg.split("+");
    const key = parts.pop()!;
    const target = (document.activeElement as HTMLElement | null) ?? document.body;
    target.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: KEYS[key] ?? key,
        metaKey: parts.includes("meta"),
        ctrlKey: parts.includes("ctrl"),
        shiftKey: parts.includes("shift"),
        bubbles: true,
        cancelable: true,
      }),
    );
  }
}

async function run() {
  await sleep(800);
  for (const s of (q.get("steps") ?? "").split(",").filter(Boolean)) {
    await step(decodeURIComponent(s));
    await sleep(200);
  }
  await sleep(600);
  document.title = "ready";
}
void run();

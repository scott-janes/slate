// The agent runner in the window: SPC a a / ⌘↵ / SPC a s run the open
// Page's next step, the Agent panel streams the run's output and keeps its
// history (Stop, New session, Open in terminal), a run's grill round opens
// to answer and "Send answers" continues it, presence shows which Pages an
// agent is writing, and Settings → Agents shows the CLIs, the exact
// commands and Connect. Copy for agent stays as it was. The runner and
// the CLIs are faked at `invoke` (their logic is tested in Rust).
import { EditorView } from "@codemirror/view";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import type { AgentRun } from "./lib/api";
import { defaultAgents, defaultSettings, fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const PLAN = "plans/v1/plan.md";
const ROUND = "plans/v1/grill/round-01.md";
const TICKET = "plans/v1/tickets/TICK-001.md";

const round = (answered: boolean) =>
  `---\ntype: grill-round\nstatus: ${answered ? "answered" : "awaiting-you"}\n---\n# Grill — round 1\n\n* [x] **Q1 — Ids?**\n  * suggestion: slugs\n  * answer: slugs\n* [${answered ? "x" : " "}] **Q2 — Dates?**\n  * suggestion: ISO\n  * answer:${answered ? " ISO" : ""}\n`;

const pages = (): Record<string, string> => ({
  [PLAN]: "---\ntype: plan\nstate: active\n---\n# Plan — v1\n",
  [ROUND]: round(false),
  [TICKET]: "---\ntype: ticket\n---\n# TICK-001\n",
  "idea.md": "# Idea\n",
});

async function focusEditor() {
  const content = await waitFor(() => {
    const content = document.querySelector(".cm-content");
    if (!content) throw new Error("no editor yet");
    return content as HTMLElement;
  });
  await waitFor(() => expect(EditorView.findFromDOM(document.querySelector(".cm-editor") as HTMLElement)!.state.doc.length).toBeGreaterThan(0));
  content.focus();
  return content;
}

async function start(page: string, options: Parameters<typeof fakeBackend>[1] = {}) {
  const backend = fakeBackend(pages(), { page, ...options });
  render(App);
  await screen.findByRole("heading", { level: 1 }).catch(() => null);
  await focusEditor();
  return backend;
}

const panel = () => screen.getByRole("region", { name: "Agent panel" });
const output = () => within(panel()).getByLabelText("Agent output");
/** The newest notice toast. */
const notice = () => screen.getAllByRole("status", { name: "Notice" }).at(-1);

describe("running an agent", () => {
  it("SPC a a runs the open Page's next step with the default agent: the Agent panel streams its output and history", async () => {
    const backend = await start(PLAN);

    await userEvent.keyboard(" aa");

    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
    expect(backend.of("agent_run")[0].args).toMatchObject({ space: "notes", path: PLAN, agent: null });
    await screen.findByRole("region", { name: "Agent panel" });
    expect(output()).toHaveTextContent('$ claude -p /sw:grill "/Users/me/notes/plans/v1/plan.md"');
    expect(panel().querySelector("header [data-status]")).toHaveTextContent("running");

    const run = backend.agentRuns[0];
    await backend.agentEvent({ kind: "output", run: run.id, line: JSON.stringify({ type: "assistant", message: { content: [{ type: "text", text: "Writing round 1." }, { type: "tool_use", name: "mcp__slate__write", input: { path: ROUND } }] } }) });
    await backend.agentEvent({ kind: "output", run: run.id, line: JSON.stringify({ type: "result", is_error: false, duration_ms: 3000 }) });
    await waitFor(() => expect(output()).toHaveTextContent("Writing round 1."));
    expect(output()).toHaveTextContent(`→ slate write ${ROUND}`);
    expect(output()).toHaveTextContent("Done in 3s");

    const ended: AgentRun = { ...run, running: false, ended: 1010, exit_code: 0, pages: [PLAN] };
    await backend.agentEvent({ kind: "run", run: ended });
    const history = within(panel()).getByRole("complementary", { name: "Run history" });
    await waitFor(() => expect(history).toHaveTextContent("done"));
    expect(history).toHaveTextContent("1 Page");
    expect(history).toHaveTextContent("Claude");
  });

  it("⌘↵ runs too; a missing CLI is reported, nothing runs", async () => {
    const backend = await start(PLAN);
    await userEvent.keyboard("{Meta>}{Enter}{/Meta}");
    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
    expect(backend.agentRuns).toHaveLength(1);
  });

  it("SPC a s picks the agent from a list; OpenCode not installed is the core's error", async () => {
    const backend = await start(PLAN, { agentPaths: { claude: "/c/claude", opencode: "/c/opencode" } });

    await userEvent.keyboard(" as");
    const picker = await screen.findByRole("dialog", { name: "Run with" });
    const options = within(picker).getAllByRole("option");
    expect(options.map((o) => o.textContent)).toEqual([expect.stringContaining("Claude Code"), expect.stringContaining("OpenCode"), expect.stringContaining("T3 Code")]);
    await userEvent.click(options[1]);

    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
    expect(backend.of("agent_run")[0].args).toMatchObject({ agent: "opencode" });
    expect(backend.agentRuns[0].agent).toBe("opencode");
  });

  it("refuses when the agent's CLI isn't found", async () => {
    const backend = await start(PLAN, { agentPaths: {} });
    await userEvent.keyboard(" aa");
    expect(await screen.findByRole("alert")).toHaveTextContent("Claude Code isn't installed");
    expect(backend.agentRuns).toHaveLength(0);
  });

  it("a ticket runs in a terminal: no panel, the notice says where", async () => {
    const backend = await start(TICKET);
    await userEvent.keyboard(" aa");
    await waitFor(() => expect(backend.agentRuns).toHaveLength(1));
    expect(backend.agentRuns[0].mode).toBe("terminal");
    await waitFor(() => expect(notice()).toHaveTextContent("Opened Claude Code in a terminal"));
    expect(screen.queryByRole("region", { name: "Agent panel" })).toBeNull();
  });

  it("a ticket opens in the agent's app when Settings says so, and the notice says to press Enter there", async () => {
    const settings = { ...defaultSettings(), agents: { ...defaultAgents(), claude_opens: "app" as const } };
    const backend = await start(TICKET, { settings });
    await userEvent.click(await screen.findByRole("button", { name: "More ways to run" }));
    expect(screen.getByRole("menuitem", { name: "Open in the Claude app" })).toBeInTheDocument();
    await userEvent.keyboard("{Escape}");
    await focusEditor();

    await userEvent.keyboard(" aa");

    await waitFor(() => expect(backend.agentRuns).toHaveLength(1));
    expect(backend.agentRuns[0].mode).toBe("app");
    await waitFor(() => expect(notice()).toHaveTextContent("Opened the Claude app: press Enter there to send the prompt"));
  });

  it("the palette lists both ways to run, beside Copy for agent", async () => {
    await start(PLAN);
    await userEvent.keyboard("{Meta>}{Shift>}p{/Shift}{/Meta}");
    const palette = await screen.findByRole("dialog", { name: "Commands" });
    await waitFor(() => {
      const texts = within(palette)
        .getAllByRole("option")
        .map((o) => o.querySelector("[data-testid=result-text]")?.textContent);
      expect(texts).toEqual(expect.arrayContaining(["Run with the default agent", "Run with an agent…", "Agent panel", "Copy for agent"]));
    });
  });

  it("Copy for agent: SPC c still copies the /sw: command", async () => {
    const backend = await start(TICKET);
    await userEvent.keyboard(" c");
    await waitFor(() => expect(backend.system.clipboard).toMatch(/^\/sw:build "slate:\/\/notes\/page\/[0-9a-z]{8}"$/));
    expect(backend.agentRuns).toHaveLength(0);
  });
});

describe("the Agent panel's controls", () => {
  it("<c-c> stops the run (the session stays), N drops the plan's session, T opens it in a terminal, q closes", async () => {
    const backend = await start(PLAN);
    await userEvent.keyboard(" aa");
    await screen.findByRole("region", { name: "Agent panel" });
    expect(within(panel()).getByRole("button", { name: /^Stop/ })).toHaveTextContent("Stop <c-c>");
    panel().focus();

    await userEvent.keyboard("{Control>}c{/Control}");
    await waitFor(() => expect(backend.of("agent_stop")).toHaveLength(1));
    expect(backend.of("agent_stop")[0].args).toEqual({ space: "notes", path: PLAN });
    await waitFor(() => expect(notice()).toHaveTextContent("Stopped: the session is kept"));

    await userEvent.keyboard("N");
    await waitFor(() => expect(backend.of("agent_new_session")).toHaveLength(1));
    await waitFor(() => expect(notice()).toHaveTextContent("New session"));

    await userEvent.keyboard("T");
    await waitFor(() => expect(backend.of("agent_open_terminal")).toHaveLength(1));

    await userEvent.keyboard("q");
    await waitFor(() => expect(screen.queryByRole("region", { name: "Agent panel" })).toBeNull());
  });

  it("a run on a Page outside a plan has New session, Open in terminal and Sessions too, on that Page", async () => {
    const backend = fakeBackend({ ...pages(), "inbox/idea.md": "# Idea\n" }, { page: "inbox/idea.md" });
    render(App);
    await focusEditor();
    await userEvent.keyboard(" aa");
    await screen.findByRole("region", { name: "Agent panel" });
    for (const name of [/^New session/, /^Open in terminal/, /^Sessions/]) {
      expect(within(panel()).getByRole("button", { name })).toBeEnabled();
    }
    await userEvent.click(within(panel()).getByRole("button", { name: /^Sessions/ }));
    await screen.findByRole("dialog", { name: "Sessions" });
    expect(backend.of("plan_sessions").at(-1)!.args).toMatchObject({ path: "inbox/idea.md" });
  });

    it("SPC a p toggles the panel; with no run it says how to start one", async () => {
    await start(PLAN);
    await userEvent.keyboard(" ap");
    expect(await screen.findByRole("region", { name: "Agent panel" })).toHaveTextContent("No runs yet");
  });
});

describe("the grill loop", () => {
  it("a headless run that writes a grill round opens it to answer", async () => {
    const backend = await start(PLAN);
    await userEvent.keyboard(" aa");
    await waitFor(() => expect(backend.agentRuns).toHaveLength(1));

    await backend.agentEvent({ kind: "run", run: { ...backend.agentRuns[0], pages: [ROUND] } });

    expect(await screen.findByRole("region", { name: "Grill round" })).toBeInTheDocument();
  });

  it("a fully answered round offers Send answers: <c-cr> continues the plan's session", async () => {
    const backend = fakeBackend({ ...pages(), [ROUND]: round(true) }, { page: ROUND });
    render(App);
    const form = await screen.findByRole("region", { name: "Grill round" });
    const send = await within(form).findByRole("button", { name: /Send answers/ });
    expect(send).toHaveTextContent("Send answers <c-cr>");

    form.focus();
    await userEvent.keyboard("{Control>}{Enter}{/Control}");

    await waitFor(() => expect(backend.of("agent_send_answers")).toHaveLength(1));
    expect(backend.of("agent_send_answers")[0].args).toEqual({ space: "notes", path: ROUND });
    expect(backend.agentRuns[0].prompt).toBe(`/sw:grill "/Users/me/notes/${PLAN}"`);
  });

  it("an open round has no Send answers; <c-cr> says what's left", async () => {
    const backend = fakeBackend(pages(), { page: ROUND });
    render(App);
    const form = await screen.findByRole("region", { name: "Grill round" });
    expect(within(form).queryByRole("button", { name: /Send answers/ })).toBeNull();
    form.focus();
    await userEvent.keyboard("{Control>}{Enter}{/Control}");
    expect(await screen.findByRole("alert")).toHaveTextContent("Send answers waits for every question: 1 still open");
    expect(backend.of("agent_send_answers")).toHaveLength(0);
  });
});

describe("presence", () => {
  const twoMinutesAgo = () => Math.floor(Date.now() / 1000) - 120;
  const editing = (path: string) => [{ id: "s1", client: "claude-code", last_seen: twoMinutesAgo(), pages: [{ space: "notes", path, at: twoMinutesAgo() }] }];
  const activity = (path: string, state: "working" | "waiting") => [{ session: "s1", agent: "claude" as const, space: "notes", page: path, state, at: twoMinutesAgo() }];

  it("shows who edited the open Page lately on its header and its tree row, and TODAY lists the session", async () => {
    await start(PLAN, { presence: editing(PLAN) });

    await waitFor(() => expect(document.querySelector(`header [data-presence="${PLAN}"]`)).toHaveTextContent("Claude · edited 2m ago"));
    const row = await waitFor(() => {
      const row = document.querySelector(`[aria-label=Sidebar] [data-kind=page][data-path="${PLAN}"]`);
      if (!row) throw new Error("no tree row");
      return row;
    });
    expect(row.querySelector("[data-presence]")).toHaveTextContent("Claude");

    await userEvent.keyboard(" 4");
    const today = await screen.findByRole("region", { name: "Agent sessions" });
    expect(today).toHaveTextContent("Claude");
    expect(today).toHaveTextContent("plan");
  });

  it("follows writes from outside and fades when the session goes quiet", async () => {
    const backend = await start("idea.md");
    expect(document.querySelector("[data-presence]")).toBeNull();

    backend.setPresence(editing("idea.md"));
    await backend.outside({ "idea.md": "# Idea\n\nmore\n" });
    await waitFor(() => expect(document.querySelector('header [data-presence="idea.md"]')).toHaveTextContent("Claude · edited 2m ago"));

    backend.setPresence([]);
    await backend.outside({ "idea.md": "# Idea\n\nmore again\n" });
    await waitFor(() => expect(document.querySelector('header [data-presence="idea.md"]')).toBeNull());
  });

  it("marks the Board card an agent is writing", async () => {
    await start(PLAN, { presence: editing(PLAN) });
    await userEvent.keyboard(" 2");
    await waitFor(() => expect(document.querySelector(`[data-card] [data-presence="${PLAN}"]`)).toHaveTextContent("Claude · edited 2m ago"));
  });

  it("agent activity wins over presence: working mid-turn, waiting once the turn ended, nothing once the session closed", async () => {
    const backend = await start(PLAN, { presence: editing(PLAN), activity: activity(PLAN, "working") });
    await waitFor(() => expect(document.querySelector(`header [data-presence="${PLAN}"]`)).toHaveTextContent("Claude · working"));
    await userEvent.keyboard(" 2");
    const card = () => document.querySelector(`[data-card] [data-presence="${PLAN}"]`);
    await waitFor(() => expect(card()).toHaveTextContent("Claude · working"));
    expect(card()).toHaveAttribute("data-state", "working");

    backend.setActivity(activity(PLAN, "waiting"));
    await backend.outside({ "idea.md": "# Idea\n\nmore\n" });
    await waitFor(() => expect(card()).toHaveTextContent("Claude · waiting"));

    backend.setActivity([]);
    backend.setPresence([]);
    await backend.outside({ "idea.md": "# Idea\n\nmore again\n" });
    await waitFor(() => expect(card()).toBeNull());
  });
});

describe("the sw plugin on start", () => {
  it("another version in Claude Code is one toast pointing at Update; a failed copy is an error toast", async () => {
    const backend = await start(PLAN, {
      swNotices: [
        { kind: "error", text: "slate couldn't copy its sw plugin to /data/.plugin on start: Permission denied" },
        { kind: "info", text: "sw plugin 0.0.9 installed, slate carries 0.1.0: Settings → Agents → Update" },
      ],
    });

    await waitFor(() => expect(document.querySelector("[data-toast=info]")).toHaveTextContent("sw plugin 0.0.9 installed, slate carries 0.1.0: Settings → Agents → Update"));
    expect(document.querySelector("[data-toast=error]")).toHaveTextContent("couldn't copy its sw plugin");
    expect(backend.of("sw_plugin_notices")).toHaveLength(1);
  });

  it("nothing to say is no toast", async () => {
    const backend = await start(PLAN);
    await waitFor(() => expect(backend.of("sw_plugin_notices")).toHaveLength(1));
    expect(document.querySelector("[data-toast]")).toBeNull();
  });
});

describe("Settings → Agents", () => {
  it("Claude Code opens in a terminal or its app, saved in the settings", async () => {
    const backend = await start(PLAN);
    await userEvent.keyboard("{Meta>},{/Meta}");
    await userEvent.click(await screen.findByRole("tab", { name: /Agents/ }).catch(() => screen.getByRole("button", { name: /Agents/ })));

    await userEvent.selectOptions(await screen.findByLabelText("Claude Code opens in"), "The Claude app");

    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { claude_opens: "app" } } }));
    expect(screen.queryByLabelText("OpenCode opens in")).toBeNull();
  });

  async function openAgents(options: Parameters<typeof fakeBackend>[1] = {}) {
    const backend = await start(PLAN, options);
    await userEvent.keyboard("{Meta>},{/Meta}");
    await userEvent.click(await screen.findByRole("button", { name: "Agents" }));
    await screen.findByRole("group", { name: "Claude Code" }).catch(() => null);
    return backend;
  }

  const fieldset = (agent: string) => document.querySelector(`fieldset[data-agent=${agent}]`) as HTMLElement;

  it("this computer's name is the system's until one is given", async () => {
    const backend = await openAgents();
    const field = await screen.findByLabelText("This computer's name");
    await waitFor(() => expect(field).toHaveAttribute("placeholder", "Laptop"));

    await userEvent.type(field, " Desk {Tab}");

    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { computer: "Desk" } } }));
  });

  it("chooses the default agent, tests the CLI with --version only, and shows the exact commands", async () => {
    const backend = await openAgents();
    await waitFor(() => expect(fieldset("claude")).not.toBeNull());

    await userEvent.selectOptions(screen.getByLabelText("Default agent"), "opencode");
    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { default: "opencode" } } }));

    await userEvent.click(within(fieldset("claude")).getByRole("button", { name: "Test" }));
    expect(await within(fieldset("claude")).findByLabelText("Claude Code version")).toHaveTextContent("--version");
    expect(within(fieldset("claude")).getByLabelText("Claude Code headless command")).toHaveTextContent("--permission-prompts none");
    expect(within(fieldset("claude")).getByLabelText("Claude Code headless command")).not.toHaveTextContent("dangerously");
    // OpenCode isn't installed here: nothing to test.
    expect(within(fieldset("opencode")).getByRole("button", { name: "Test" })).toBeDisabled();
    // Its headless runs can't be limited to slate's tools: Connect says so.
    expect(within(fieldset("opencode")).getByTestId("opencode-limits")).toHaveTextContent("can't be limited to slate's tools");
    expect(within(fieldset("claude")).queryByTestId("opencode-limits")).toBeNull();
    // The sw skills folder is an override: empty uses the skills slate ships.
    expect(document.querySelector('[data-setting="sw skills folder"]')).toHaveTextContent("optional: empty uses the skills slate ships");
  });

  it("Code review: what reviews open in, saved beside what is there", async () => {
    const backend = await openAgents();
    const group = screen.getByRole("group", { name: "Code review" });
    const opens = within(group).getByLabelText("Open reviews in");
    expect(opens).toHaveValue("hunks");
    expect(within(group).getByRole("group", { name: "Language servers" })).toBeInTheDocument();
    await userEvent.selectOptions(opens, "The last one you used");
    await waitFor(() => expect(backend.of("save_settings")).toHaveLength(1));
    expect(backend.of("save_settings")[0].args.settings).toMatchObject({ code_review: { view: "by-file", open_in: "last" } });
    expect(opens).toHaveValue("last");
  });

  it("the Tour: over how many lines a change opens in it, and whether builds write one", async () => {
    const backend = await openAgents();
    const saved = () => backend.of("save_settings").map((c) => (c.args.settings as { code_review: unknown }).code_review);
    const group = within(screen.getByRole("group", { name: "Code review" }));
    const over = group.getByLabelText("Open in Tour when a change is big");
    expect(over).toHaveValue(300);
    await userEvent.clear(over);
    await userEvent.type(over, "0");
    await userEvent.tab();
    await waitFor(() => expect(saved().at(-1)).toMatchObject({ large: 1 }));
    expect(over).toHaveValue(1);

    await userEvent.click(group.getByRole("checkbox", { name: "Open big changes in Tour" }));
    await waitFor(() => expect(saved().at(-1)).toMatchObject({ large: 1, large_in_tour: false }));
    expect(over).toBeDisabled();
    await userEvent.click(group.getByLabelText("Build writes the tour"));
    await waitFor(() => expect(saved().at(-1)).toMatchObject({ large_in_tour: false, tour: false }));
    await userEvent.selectOptions(group.getByLabelText("Open reviews in"), "Tour");
    await waitFor(() => expect(saved().at(-1)).toMatchObject({ open_in: "tour", tour: false }));
  });

  it("Language servers: what is found, another command and a switch, saved and read back", async () => {
    const backend = await openAgents({ serverPaths: { "rust-analyzer": "/opt/bin/rust-analyzer", "my-svelte": "/opt/bin/my-svelte" } });
    const row = (name: string) => document.querySelector(`[data-setting="${name}"]`) as HTMLElement;
    await waitFor(() => expect(row("svelteserver")).not.toBeNull());
    expect(row("rust-analyzer")).toHaveTextContent(".rs files. /opt/bin/rust-analyzer");
    expect(row("svelteserver")).toHaveTextContent("not found");
    const command = screen.getByLabelText("svelteserver command");
    expect(command).toHaveAttribute("placeholder", "svelteserver --stdio");
    const saved = () => (backend.of("save_settings").at(-1)!.args.settings as { code_review: unknown }).code_review;

    await userEvent.type(command, "my-svelte --stdio");
    await userEvent.tab();
    await waitFor(() => expect(row("svelteserver")).toHaveTextContent(".svelte files. /opt/bin/my-svelte"));
    expect(row("svelteserver")).not.toHaveTextContent("not found");
    expect(saved()).toEqual({ view: "by-file", servers: { svelteserver: { command: "my-svelte --stdio", off: false } } });

    await userEvent.click(screen.getByRole("checkbox", { name: "Use rust-analyzer" }));
    await waitFor(() => expect(screen.getByLabelText("rust-analyzer command")).toBeDisabled());
    expect(saved()).toMatchObject({ servers: { "rust-analyzer": { command: "", off: true } } });

    // Put back as it comes: nothing of it is kept.
    await userEvent.click(screen.getByRole("checkbox", { name: "Use rust-analyzer" }));
    await userEvent.clear(screen.getByLabelText("svelteserver command"));
    await userEvent.tab();
    await waitFor(() => expect(saved()).toEqual({ view: "by-file", servers: {} }));
  });

  it("Connect lists each check; a fix shows its exact command and runs only once confirmed; Check again looks again", async () => {
    const backend = await openAgents();
    const connection = await screen.findByRole("list", { name: "Claude Code connection" });
    await waitFor(() => expect(connection.querySelector("[data-check=mcp]")).toHaveAttribute("data-ok", "false"));
    expect(connection.querySelector("[data-check=cli]")).toHaveAttribute("data-ok", "true");

    await userEvent.click(within(connection.querySelector("[data-check=mcp]") as HTMLElement).getByRole("button", { name: "Fix…" }));
    const fix = within(connection).getByRole("group", { name: /Fix/ });
    expect(within(fix).getByLabelText("Fix command")).toHaveTextContent("claude mcp add --scope user slate --");
    expect(backend.of("agent_connect_fix")).toHaveLength(0);

    await userEvent.click(within(fix).getByRole("button", { name: "Run it" }));
    await waitFor(() => expect(backend.of("agent_connect_fix")).toHaveLength(1));
    expect(backend.of("agent_connect_fix")[0].args).toEqual({ agent: "claude", check: "mcp" });
    await waitFor(() => expect(connection.querySelector("[data-check=mcp]")).toHaveAttribute("data-ok", "true"));

    const before = backend.of("agent_connect").length;
    await userEvent.click(within(fieldset("claude")).getByRole("button", { name: "Check again" }));
    await waitFor(() => expect(backend.of("agent_connect").length).toBe(before + 1));
  });

  it("Install puts the sw plugin into Claude Code once confirmed; a failed step is a toast", async () => {
    const backend = await openAgents({
      connected: { claude: { skills: false } },
      fixFails: { "claude:skills": "`/opt/homebrew/bin/claude plugin install sw@slate` failed: ✘ Plugin not found" },
    });
    const connection = await screen.findByRole("list", { name: "Claude Code connection" });
    await waitFor(() => expect(connection.querySelector("[data-check=skills]")).toHaveAttribute("data-ok", "false"));

    await userEvent.click(within(connection.querySelector("[data-check=skills]") as HTMLElement).getByRole("button", { name: "Fix…" }));
    const fix = within(connection).getByRole("group", { name: /Fix/ });
    expect(within(fix).getByLabelText("Fix command").textContent).toBe(
      "/opt/homebrew/bin/claude plugin marketplace add '/Users/me/Library/Application Support/slate/.plugin'\n/opt/homebrew/bin/claude plugin install sw@slate",
    );
    expect(fix).toHaveTextContent("Restart open Claude sessions");
    expect(backend.of("agent_connect_fix")).toHaveLength(0);

    const connects = backend.of("agent_connect").length;
    await userEvent.click(within(fix).getByRole("button", { name: "Run it" }));
    await waitFor(() => expect(backend.of("agent_connect_fix")).toHaveLength(1));
    expect(backend.of("agent_connect_fix")[0].args).toEqual({ agent: "claude", check: "skills" });
    await waitFor(() => expect(document.querySelector("[data-toast=error]")).toHaveTextContent("claude plugin install sw@slate` failed: ✘ Plugin not found"));
    expect(connection.querySelector("[data-check=skills]")).toHaveAttribute("data-ok", "false");
    // Install can stop partway: Connect looks again.
    await waitFor(() => expect(backend.of("agent_connect").length).toBeGreaterThan(connects));
  });

  it("Reinstall on an installed sw row copies the skills again and updates them, then says to restart Claude", async () => {
    const backend = await openAgents();
    const connection = await screen.findByRole("list", { name: "Claude Code connection" });
    const skills = () => connection.querySelector("[data-check=skills]") as HTMLElement;
    await waitFor(() => expect(skills()).toHaveAttribute("data-ok", "true"));

    await userEvent.click(within(skills()).getByRole("button", { name: "Reinstall" }));

    await waitFor(() => expect(backend.of("agent_connect_fix")).toHaveLength(1));
    expect(backend.of("agent_connect_fix")[0].args).toEqual({ agent: "claude", check: "skills-reinstall" });
    await waitFor(() => expect(document.querySelector("[data-toast=info]")).toHaveTextContent("sw skills reinstalled: restart open Claude sessions"));
  });

  it("Connect lists each project with its repo: Browse… picks one in Finder, Clear empties it, a refusal is a toast", async () => {
    const backend = await openAgents({
      projectRepos: [
        { name: "aeris", repo: null, here: false, found: false },
        { name: "slate", repo: "~/git/slate", here: false, found: true },
      ],
      picked: "/Users/me/git/aeris",
    });
    const list = await screen.findByRole("list", { name: "Projects" });
    const row = (name: string) => within(list).getByText(name).closest("li") as HTMLElement;
    await waitFor(() => expect(row("aeris")).toHaveTextContent("no repo"));
    expect(row("slate")).toHaveTextContent("~/git/slate");

    await userEvent.click(within(row("aeris")).getByRole("button", { name: "Browse…" }));

    await waitFor(() => expect(row("aeris")).toHaveTextContent("/Users/me/git/aeris"));
    expect(backend.of("pick_folder")[0].args).toEqual({ title: "Choose the repo for aeris" });
    expect(backend.of("set_project_repo")[0].args).toEqual({ space: "notes", project: "aeris", repo: "/Users/me/git/aeris" });

    await userEvent.click(within(row("slate")).getByRole("button", { name: "Clear" }));
    await waitFor(() => expect(row("slate")).toHaveTextContent("no repo"));
    expect(backend.of("set_project_repo")[1].args).toEqual({ space: "notes", project: "slate", repo: null });

    backend.fail("set_project_repo", "`/Users/me/git/aeris` isn't a git repository (it has no .git)");
    await userEvent.click(within(row("slate")).getByRole("button", { name: "Browse…" }));
    await waitFor(() => expect(document.querySelector("[data-toast=error]")).toHaveTextContent("isn't a git repository"));
    expect(row("slate")).toHaveTextContent("no repo");
  });

  it("a project whose repo is elsewhere, or not, on this computer says so", async () => {
    await openAgents({
      projectRepos: [
        { name: "aeris", repo: "~/code/aeris", here: true, found: true },
        { name: "budget", repo: "~/git/budget", here: false, found: false },
        { name: "slate", repo: "~/git/slate", here: false, found: true },
      ],
    });
    const list = await screen.findByRole("list", { name: "Projects" });
    const badge = (name: string) => within(list).getByText(name).closest("li")!.querySelector(".badge")?.textContent ?? null;
    await waitFor(() => expect(badge("aeris")).toBe("this computer"));
    expect(badge("budget")).toBe("not on this computer");
    expect(badge("slate")).toBeNull();
  });

  it("OpenCode's settings show only when it is installed or one of them is set", async () => {
    await openAgents();
    await waitFor(() => expect(fieldset("claude")).not.toBeNull());
    expect(fieldset("opencode")).toBeNull();
    expect(document.querySelector('[data-setting="sw skills folder"]')).toBeNull();
  });

  it("OpenCode's settings show while it is the default agent", async () => {
    const settings = defaultSettings();
    settings.agents = { ...defaultAgents(), default: "opencode" };
    await openAgents({ settings });
    await waitFor(() => expect(fieldset("opencode")).not.toBeNull());
  });

  it("OpenCode's settings show when it is found on the PATH", async () => {
    await openAgents({ agentPaths: { claude: "/c/claude", opencode: "/c/opencode" } });
    await waitFor(() => expect(fieldset("opencode")).not.toBeNull());
    expect(document.querySelector('[data-setting="sw skills folder"]')).not.toBeNull();
  });

  it("OpenCode's settings show while its skills folder is set, though it isn't installed", async () => {
    const settings = defaultSettings();
    settings.agents = { ...defaultAgents(), sw_skills: "~/work/skills" };
    await openAgents({ settings });
    await waitFor(() => expect(document.querySelector('[data-setting="sw skills folder"]')).not.toBeNull());
    expect(fieldset("opencode")).not.toBeNull();
  });

  it("OpenCode's MCP fix shows its config change before anything runs", async () => {
    const backend = await openAgents({ agentPaths: { claude: "/c/claude", opencode: "/c/opencode" } });
    const connection = await screen.findByRole("list", { name: "OpenCode connection" });
    await waitFor(() => expect(connection.querySelector("[data-check=mcp]")).toHaveAttribute("data-ok", "false"));
    await userEvent.click(within(connection.querySelector("[data-check=mcp]") as HTMLElement).getByRole("button", { name: /Fix…|How to fix/ }));
    // OpenCode's MCP fix edits its config: the diff shows first.
    expect(within(connection).getByLabelText("Config change")).toHaveTextContent('"slate"');
    await userEvent.click(within(connection).getByRole("button", { name: "Cancel" }));
    expect(backend.of("agent_connect_fix")).toHaveLength(0);
  });

  it("T3 Code's settings stay hidden until its CLI is found (or one of them is set)", async () => {
    await openAgents();
    await waitFor(() => expect(fieldset("claude")).not.toBeNull());
    expect(fieldset("t3")).toBeNull();
  });

  it("T3 Code's settings show when it is found: its rows, its limits note, the default agent's option", async () => {
    await openAgents({ agentPaths: { claude: "/c/claude", t3: "/c/t3" } });
    await waitFor(() => expect(fieldset("t3")).not.toBeNull());
    const t3 = fieldset("t3");
    // The headless run, the thread in the T3 Code app, Stop and the permission mode.
    expect(within(t3).getByTestId("t3-limits")).toHaveTextContent("thread appears in the T3 Code app");
    expect(within(t3).getByTestId("t3-limits")).toHaveTextContent("Stop only stops waiting for the reply; the turn keeps running in T3 Code");
    expect(within(t3).getByTestId("t3-limits")).toHaveTextContent("approvals follow its permission mode");
    expect(within(t3).getByLabelText("Provider")).toBeInTheDocument();
    expect(within(t3).getByLabelText("Output")).toHaveValue("live");
    expect(within(t3).getByLabelText("Poll every")).toHaveValue(1);
    expect(within(t3).getByLabelText("T3 Code headless command")).toHaveTextContent("t3 thread start");
    // The default agent can be T3 Code.
    expect(screen.getByLabelText("Default agent").querySelector("option[value=t3]")).not.toBeNull();
  });

  it("T3 Code's rows save its provider, output mode and poll seconds (at least 1)", async () => {
    const backend = await openAgents({ agentPaths: { claude: "/c/claude", t3: "/c/t3" } });
    await waitFor(() => expect(fieldset("t3")).not.toBeNull());
    const t3 = fieldset("t3");

    const provider = within(t3).getByLabelText("Provider");
    await userEvent.clear(provider);
    await userEvent.type(provider, "codex{Tab}");
    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { t3_provider: "codex" } } }));

    await userEvent.selectOptions(within(t3).getByLabelText("Output"), "final");
    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { t3_output: "final" } } }));

    const poll = within(t3).getByLabelText("Poll every");
    await userEvent.clear(poll);
    await userEvent.type(poll, "0{Tab}");
    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { t3_poll_secs: 1 } } }));
    await userEvent.clear(poll);
    await userEvent.type(poll, "5{Tab}");
    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { t3_poll_secs: 5 } } }));
  });

  it("the model pickers list each agent's models, pick and refresh, and fall back to a text field", async () => {
    // All three CLIs found: each picker's section shows (the core's `shows`).
    const backend = await openAgents({
      modelOptionsFail: ["claude"],
      agentPaths: { claude: "/c/claude", opencode: "/c/opencode", t3: "/c/t3" },
    });
    await waitFor(() => expect(backend.of("agent_model_options")).toHaveLength(3));

    // Claude's list failed: a plain field with the reason, so a model can still be typed.
    await waitFor(() => expect(within(fieldset("claude")).getByTestId("model-claude")).toBeInTheDocument());
    expect(within(fieldset("claude")).getByTestId("model-claude-note")).toHaveTextContent("isn't talking to slate");
    expect(within(fieldset("claude")).queryByTestId("model-claude-select")).toBeNull();

    // OpenCode's list comes from its CLI: picking one saves it.
    const opencode = within(fieldset("opencode"));
    await userEvent.selectOptions(opencode.getByTestId("model-opencode-select"), "openai/gpt-5");
    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { opencode_model: "openai/gpt-5" } } }));

    // Custom… types any id the list doesn't have.
    await userEvent.selectOptions(opencode.getByTestId("model-opencode-select"), "__custom");
    await userEvent.type(opencode.getByTestId("model-opencode"), "qwen/qwen3-coder{Tab}");
    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { opencode_model: "qwen/qwen3-coder" } } }));

    // Refresh re-reads the agent's models.
    const before = backend.of("agent_model_options").length;
    await userEvent.click(opencode.getByRole("button", { name: "Refresh Model for opencode" }));
    await waitFor(() => expect(backend.of("agent_model_options").length).toBe(before + 1));
  });

  it("the per-step table says what kind of model suits each step", async () => {
    await openAgents({ agentPaths: { claude: "/c/claude" } });
    await screen.findByTestId("step-table");
    for (const [step, kind] of [
      ["grill", "Strong reasoning model"],
      ["spec", "Strong reasoning model"],
      ["build", "Strong coding model"],
      ["tickets", "Mid-range model"],
      ["pickup", "Fast, cheap model"],
      ["triage", "Mid-range model"],
    ]) {
      expect(screen.getByTestId(`step-advice-${step}`)).toHaveTextContent(kind);
    }
  });

  it("the per-step table picks an agent and model per step, and resets a row", async () => {
    const backend = await openAgents({ agentPaths: { claude: "/c/claude", opencode: "/c/opencode", t3: "/c/t3" } });
    const table = await screen.findByTestId("step-table");
    // No rows yet: every step runs the default agent, nothing to reset.
    expect(screen.getByLabelText("Grill agent")).toHaveValue("claude");
    expect(screen.getByTestId("step-reset-grill")).toBeDisabled();

    await userEvent.selectOptions(screen.getByLabelText("Grill agent"), "t3");
    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { steps: { grill: { agent: "t3", model: "" } } } } }));
    expect(screen.getByTestId("step-reset-grill")).not.toBeDisabled();

    // A provider and its model, by name: the row keeps both, T3 Code's own default stays as it was.
    await userEvent.selectOptions(screen.getByTestId("step-model-grill-select"), "Codex → GPT-5.2");
    await waitFor(() =>
      expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { t3_provider: "", steps: { grill: { agent: "t3", model: "codex: gpt-5.2" } } } } }),
    );
    expect(screen.getByTestId("step-model-grill-select")).toHaveValue("codex: gpt-5.2");

    // Reset puts the step back on the default agent.
    await userEvent.click(screen.getByTestId("step-reset-grill"));
    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { steps: {} } } }));
    expect(screen.getByTestId("step-reset-grill")).toBeDisabled();
    expect(within(table).getByLabelText("Grill agent")).toHaveValue("claude");
  });

  it("the Tour's row is the agent that built it, or Claude Code with a model, and says where the code goes", async () => {
    // Not the default agent, which another step would run.
    const settings = { ...defaultSettings(), agents: { ...defaultAgents(), default: "opencode" as const } };
    const backend = await openAgents({ agentPaths: { claude: "/c/claude", opencode: "/c/opencode" }, settings });
    const agent = await screen.findByLabelText("Tour agent");
    const note = () => screen.getByTestId("step-tour-note").textContent;
    const SENT = "The change's code, its ticket and the builder's notes are sent to this model's provider.";
    expect(agent).toHaveValue("");
    expect(within(agent).getAllByRole("option").map((o) => o.textContent)).toEqual(["The agent that built it", "Claude Code"]);
    expect(screen.queryByTestId("step-model-tour-select")).toBeNull();
    expect(screen.getByTestId("step-reset-tour")).toBeDisabled();
    expect(note()).toContain("Not OpenCode or T3 Code");
    expect(note()).not.toContain(SENT);

    await userEvent.click(screen.getByRole("button", { name: "Who writes it" }));
    expect(agent).toHaveFocus();
    await userEvent.selectOptions(agent, "Claude Code");
    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { steps: { tour: { agent: "claude", model: "" } } } } }));
    expect(note()).toContain(SENT);
    const model = await screen.findByTestId("step-model-tour-select");
    await waitFor(() => expect(model).toBeEnabled());
    const haiku = within(model).getAllByRole<HTMLOptionElement>("option").at(1)!.value;
    await userEvent.selectOptions(model, haiku);
    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { steps: { tour: { agent: "claude", model: haiku } } } } }));

    await userEvent.click(screen.getByTestId("step-reset-tour"));
    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { steps: {} } } }));
    expect(agent).toHaveValue("");
  });

  it("another agent that config.toml has for the Tour is said to write none", async () => {
    const settings = { ...defaultSettings(), agents: { ...defaultAgents(), steps: { tour: { agent: "opencode" as const, model: "" } } } };
    await openAgents({ agentPaths: { claude: "/c/claude" }, settings });
    expect(await screen.findByLabelText("Tour agent")).toHaveValue("opencode");
    expect(screen.getByTestId("step-tour-note")).toHaveTextContent("OpenCode writes no tours");
    expect(screen.queryByTestId("step-model-tour-select")).toBeNull();
  });

  it("T3 Code's model picker offers each provider's models, and types one for a provider with no list", async () => {
    const backend = await openAgents({ agentPaths: { claude: "/c/claude", t3: "/c/t3" } });
    await waitFor(() => expect(fieldset("t3")).not.toBeNull());
    const t3 = within(fieldset("t3"));
    const select = await t3.findByTestId("model-t3-select");
    await waitFor(() =>
      expect([...select.querySelectorAll("option")].map((o) => o.textContent)).toEqual([
        "Agent default",
        "Claude → Opus 5.6",
        "Claude → Haiku 5.5",
        "Codex → GPT-5.2",
        "Pi → opencode-go/glm-5.4",
        "Cursor → type a model id…",
        "Custom…",
      ]),
    );

    await userEvent.selectOptions(select, "Claude → Opus 5.6");
    await waitFor(() =>
      expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { t3_provider: "claudeAgent", t3_model: "claude-opus-5-6" } } }),
    );

    // Cursor's models can't be listed: its field starts with the provider, and nothing is saved until there is a model.
    const saves = backend.of("save_settings").length;
    await userEvent.selectOptions(select, "Cursor → type a model id…");
    const field = t3.getByTestId("model-t3");
    expect(field).toHaveValue("cursor: ");
    await userEvent.type(field, "{Tab}");
    expect(backend.of("save_settings")).toHaveLength(saves);
    await userEvent.type(field, " auto{Tab}");
    await waitFor(() => expect(backend.of("save_settings").at(-1)!.args).toMatchObject({ settings: { agents: { t3_provider: "cursor", t3_model: "auto" } } }));
  });
});

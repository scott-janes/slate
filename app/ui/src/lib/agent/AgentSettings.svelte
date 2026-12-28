<script lang="ts">
  // Settings → Agents: which agent SPC a a runs, where terminal runs open,
  // how long an idle session lives, OpenCode's sw skills folder; per agent
  // its CLI (Test runs `--version`, nothing else), the exact commands slate
  // runs (shown before the first run), and Connect: is the CLI found, is
  // slate's MCP server connected, are the sw skills there. A check that
  // fails has a fix: its exact command (or a config file's diff) shown
  // first, run only once you confirm (the sw skills' Install among them);
  // a fix slate can't run is shown to copy. A failed fix is a toast, then
  // Connect looks again. Detection only reads. Projects: each project of
  // the window's Space with its repo (`_config.md`), Browse… (Finder) and
  // Clear. OpenCode's settings show only when it is found or one is set.
  import { onMount } from "svelte";
  import { type AgentKind, type AgentTerminal, type AgentsSettings, type AgentsView, type ConnectStatus, type ProjectRepo, type Settings, api } from "../api";
  import { message } from "../pageSession.svelte";
  import SettingRow from "../SettingRow.svelte";

  interface Props {
    settings: Settings;
    defaults: AgentsSettings;
    onsave: (settings: Settings) => void;
    /** Shows an error as a toast (a fix that failed). */
    report: (error: string) => void;
    /** Shows a notice as a toast (Reinstall done). */
    notice?: (text: string) => void;
    /** The window's Space, whose projects Connect lists. */
    space?: string | null;
  }

  let { settings, defaults, onsave, report, notice = () => {}, space = null }: Props = $props();

  /** Connect's Projects: the Space's projects, each with its repo. */
  let projects = $state<ProjectRepo[]>([]);
  async function loadProjects() {
    if (!space) return;
    try {
      projects = await api.projectRepos(space);
    } catch (e) {
      report(message(e));
    }
  }

  /** Writes a project's repo (null: none), then lists the projects again. */
  async function setRepo(project: string, repo: string | null) {
    if (!space) return;
    try {
      await api.setProjectRepo(space, project, repo);
      await loadProjects();
    } catch (e) {
      report(message(e));
    }
  }

  /** Browse…: the repo picked in Finder. */
  async function browseRepo(project: string) {
    try {
      const repo = await api.pickRepo(project);
      if (repo) await setRepo(project, repo);
    } catch (e) {
      report(message(e));
    }
  }

  /** Clear: the project keeps its row, with no repo. */
  const clearRepo = (project: string) => setRepo(project, null);

  const agentsSettings = $derived(settings.agents ?? defaults);
  let view = $state<AgentsView | null>(null);
  let status = $state<Partial<Record<AgentKind, ConnectStatus>>>({});
  let checking = $state<Partial<Record<AgentKind, boolean>>>({});
  let tested = $state<Partial<Record<AgentKind, string>>>({});
  /** The fix waiting for confirmation: agent and check id. */
  let confirming = $state<{ agent: AgentKind; check: string } | null>(null);

  /** OpenCode's settings show once it is found or one of them is set (the core's `AgentsSettings::shows`). */
  const opencodeShown = $derived(view?.agents.find((a) => a.name === "opencode")?.shown ?? false);

  async function load() {
    try {
      view = await api.agents();
    } catch (e) {
      report(message(e));
    }
  }

  async function check(agent: AgentKind) {
    checking[agent] = true;
    try {
      status[agent] = await api.agentConnect(agent);
    } catch (e) {
      report(message(e));
    } finally {
      checking[agent] = false;
    }
  }

  async function test(agent: AgentKind) {
    try {
      tested[agent] = await api.agentVersion(agent);
    } catch (e) {
      tested[agent] = message(e);
    }
  }

  async function fix(agent: AgentKind, id: string) {
    confirming = null;
    checking[agent] = true;
    try {
      status[agent] = await api.agentConnectFix(agent, id);
    } catch (e) {
      report(message(e));
      // A fix can stop partway: show what is set up now.
      checking[agent] = false;
      await check(agent);
    } finally {
      checking[agent] = false;
    }
  }

  /** The sw row's Reinstall: slate copies its sw plugin again whatever the version, then updates it in Claude Code. */
  async function reinstall(agent: AgentKind) {
    checking[agent] = true;
    try {
      status[agent] = await api.agentConnectFix(agent, "skills-reinstall");
      notice("sw skills reinstalled: restart open Claude sessions to load them");
    } catch (e) {
      report(message(e));
      checking[agent] = false;
      await check(agent);
    } finally {
      checking[agent] = false;
    }
  }

  function save(change: (next: AgentsSettings) => void) {
    const next = $state.snapshot(settings) as Settings;
    next.agents = structuredClone($state.snapshot(agentsSettings)) as AgentsSettings;
    change(next.agents);
    onsave(next);
    void load();
  }

  onMount(() => {
    void loadProjects();
    void load().then(() => {
      for (const a of view?.agents ?? []) void check(a.name);
    });
  });

  const select = "field min-w-48";
</script>

<p class="text-xs text-chrome-muted">
  slate can run Claude Code or OpenCode for you, one session per plan. Copy for Claude (<kbd>SPC c</kbd>) and the copy actions still
  work as before: use whichever suits.
</p>

<fieldset>
  <legend class="mb-2 text-[13px] font-semibold">Running agents</legend>
  <div class="panel">
    <SettingRow label="Default agent" help="What SPC a a and ⌘↵ run. SPC a s asks each time." for="setting-agent">
      <select
        id="setting-agent"
        class={select}
        value={agentsSettings.default}
        onchange={(e) => save((a) => (a.default = e.currentTarget.value as AgentKind))}
      >
        <option value="claude">Claude Code</option>
        <option value="opencode">OpenCode</option>
      </select>
    </SettingRow>
    <SettingRow
      label="Terminal"
      help="Where terminal runs (build, Open in terminal) open. WezTerm opens a new tab in the running WezTerm (wezterm cli spawn), or starts it (wezterm start)."
      for="setting-terminal"
    >
      <select
        id="setting-terminal"
        class={select}
        value={agentsSettings.terminal ?? ""}
        onchange={(e) => save((a) => (a.terminal = (e.currentTarget.value || null) as AgentTerminal | null))}
      >
        <option value="">Automatic (WezTerm when installed, else Terminal)</option>
        <option value="wezterm">WezTerm</option>
        <option value="terminal">Terminal</option>
        <option value="ghostty">Ghostty</option>
        <option value="iterm">iTerm</option>
      </select>
    </SettingRow>
    <SettingRow label="End idle sessions after" help="A plan's live session ends when idle this long (or when slate quits); the next run resumes it." for="setting-idle">
      <input
        id="setting-idle"
        class="field w-20"
        type="number"
        min="1"
        max="1440"
        value={agentsSettings.idle_minutes}
        onchange={(e) => save((a) => (a.idle_minutes = Math.max(1, Math.round(e.currentTarget.valueAsNumber || 30))))}
      />
      <span class="text-xs text-chrome-muted">minutes</span>
    </SettingRow>
    <SettingRow label="Run mode" help="What a plan's Run does: Auto builds two or more ready tickets in parallel, each in its own worktree; One ticket builds the next ticket, as before." for="setting-run-mode">
      <select
        id="setting-run-mode"
        class="field"
        value={agentsSettings.run_mode ?? "auto"}
        onchange={(e) => save((a) => (a.run_mode = e.currentTarget.value as AgentsSettings["run_mode"]))}
      >
        <option value="auto">Auto</option>
        <option value="one">One ticket</option>
      </select>
    </SettingRow>
    <SettingRow label="Max at once" help="A parallel run's most tickets building at the same time (that plan's)." for="setting-max-at-once">
      <input
        id="setting-max-at-once"
        class="field w-20"
        type="number"
        min="1"
        max="10"
        value={agentsSettings.max_at_once ?? 3}
        onchange={(e) => save((a) => (a.max_at_once = Math.min(10, Math.max(1, Math.round(e.currentTarget.valueAsNumber || 3)))))}
      />
      <span class="text-xs text-chrome-muted">tickets</span>
    </SettingRow>
    <SettingRow label="In-order session" help="The session an in-order run's tickets use: a new one each, or the plan's one session. A parallel run always gives each ticket its own." for="setting-in-order-session">
      <select
        id="setting-in-order-session"
        class="field"
        value={agentsSettings.in_order_session ?? "new-per-ticket"}
        onchange={(e) => save((a) => (a.in_order_session = e.currentTarget.value as AgentsSettings["in_order_session"]))}
      >
        <option value="new-per-ticket">New per ticket</option>
        <option value="plan">The plan's</option>
      </select>
    </SettingRow>
    <SettingRow label="Clean up sessions after" help="A plan Done longer than this has its Claude sessions moved to the Trash, its OpenCode sessions removed and slate's run logs deleted, once a day. Its Pages stay. 0 never cleans up." for="setting-cleanup-days">
      <input
        id="setting-cleanup-days"
        class="field w-20"
        type="number"
        min="0"
        max="365"
        value={agentsSettings.cleanup_days ?? 7}
        onchange={(e) => save((a) => (a.cleanup_days = Math.min(365, Math.max(0, Math.round(Number.isNaN(e.currentTarget.valueAsNumber) ? 7 : e.currentTarget.valueAsNumber)))))}
      />
      <span class="text-xs text-chrome-muted">days</span>
    </SettingRow>
    {#if opencodeShown}<!-- The sw skills folder is OpenCode's: it shows with OpenCode. -->
    <SettingRow label="sw skills folder" help="OpenCode can't run /sw: commands, so its prompt names a skill's SKILL.md in this skills/ folder. It's optional: empty uses the skills slate ships; set it to try a working copy." for="setting-skills">
      <input
        id="setting-skills"
        class="field w-72 font-mono"
        placeholder="the skills slate ships"
        value={agentsSettings.sw_skills}
        onchange={(e) => save((a) => (a.sw_skills = e.currentTarget.value.trim()))}
      />
    </SettingRow>
    {/if}
  </div>
</fieldset>

{#if space}
  <fieldset>
    <legend class="mb-2 text-[13px] font-semibold">Projects</legend>
    <p class="mb-2 text-xs text-chrome-muted">An agent runs in its project's repo. Each project of {space} with its repo, kept in _config.md.</p>
    <ul class="panel" aria-label="Projects">
      {#each projects as p (p.name)}
        <li class="flex items-center gap-2 px-4 py-2 text-sm">
          <span class="font-medium">{p.name}</span>
          <span class="min-w-0 flex-1 truncate font-mono text-xs text-chrome-muted" title={p.repo ?? undefined}>{p.repo ?? "no repo"}</span>
          <button class="btn btn-secondary btn-sm" onclick={() => void browseRepo(p.name)}>Browse…</button>
          <button class="btn btn-quiet btn-sm" disabled={!p.repo} onclick={() => void clearRepo(p.name)}>Clear</button>
        </li>
      {:else}
        <li class="px-4 py-2.5 text-xs text-chrome-muted">No projects yet: a folder in projects/ or a row in _config.md is one.</li>
      {/each}
    </ul>
  </fieldset>
{/if}

{#each (view?.agents ?? []).filter((a) => a.shown) as agent (agent.name)}
  <fieldset data-agent={agent.name}>
    <legend class="mb-2 flex w-full items-center gap-2 text-[13px] font-semibold">
      {agent.label}
      {#if agentsSettings.default === agent.name}<span class="badge">default</span>{/if}
    </legend>
    <div class="panel">
      <SettingRow label="CLI" help={agent.path ?? `No ${agent.name} on the PATH or in /opt/homebrew/bin, /usr/local/bin, ~/.local/bin.`}>
        <button class="btn btn-secondary btn-sm" disabled={!agent.path} onclick={() => void test(agent.name)}>Test</button>
      </SettingRow>
      {#if tested[agent.name]}
        <p class="px-4 pb-2 font-mono text-[11px] text-chrome-muted" aria-label="{agent.label} version">{tested[agent.name]}</p>
      {/if}
    </div>

    <div class="mt-3 mb-2 flex items-center gap-2">
      <h4 class="text-[13px] font-semibold">Connect</h4>
      <button class="btn btn-quiet btn-sm ml-auto" disabled={checking[agent.name]} onclick={() => void check(agent.name)}>
        {checking[agent.name] ? "Checking…" : "Check again"}
      </button>
    </div>
    <ul class="panel" aria-label="{agent.label} connection">
      {#each status[agent.name]?.checks ?? [] as c (c.id)}
        <li class="px-4 py-2.5" data-check={c.id} data-ok={c.ok}>
          <div class="flex items-center gap-2 text-sm">
            <span class="dot" style:--dot={c.ok ? "var(--chips-done, var(--chrome-accent))" : "var(--chrome-danger)"} aria-hidden="true"></span>
            <span class="font-medium">{c.label}</span>
            <span class="min-w-0 truncate text-xs text-chrome-muted" title={c.detail}>{c.detail}</span>
            {#if c.id === "skills" && c.ok && agent.name === "claude"}
              <button
                class="btn btn-secondary btn-sm ml-auto"
                disabled={checking[agent.name]}
                title="Copy slate's sw skills again (even at the same version) and update them in Claude Code"
                onclick={() => void reinstall(agent.name)}>Reinstall</button
              >
            {/if}
            {#if c.fix && !(confirming?.agent === agent.name && confirming.check === c.id)}
              <button class="btn btn-secondary btn-sm ml-auto" onclick={() => (confirming = { agent: agent.name, check: c.id })}>
                {c.fix.runnable ? "Fix…" : "How to fix"}
              </button>
            {/if}
          </div>
          {#if c.fix && confirming?.agent === agent.name && confirming.check === c.id}
            <div class="mt-2 space-y-2" role="group" aria-label="Fix {c.label}">
              <pre class="agent-output overflow-x-auto rounded-md bg-surface-2 p-2 whitespace-pre-wrap" aria-label="Fix command">{c.fix.command}</pre>
              {#if c.fix.diff}
                <pre class="agent-output overflow-x-auto rounded-md bg-surface-2 p-2" aria-label="Config change">{c.fix.diff}</pre>
              {/if}
              {#if c.fix.note}<p class="text-xs text-chrome-muted">{c.fix.note}</p>{/if}
              <div class="flex gap-2">
                {#if c.fix.runnable}
                  <button class="btn btn-primary btn-sm" onclick={() => void fix(agent.name, c.id)}>Run it</button>
                {:else}
                  <button class="btn btn-secondary btn-sm" onclick={() => void api.setClipboardText(c.fix?.command ?? "")}>Copy</button>
                {/if}
                <button class="btn btn-quiet btn-sm" onclick={() => (confirming = null)}>Cancel</button>
              </div>
            </div>
          {/if}
        </li>
      {:else}
        <li class="px-4 py-2.5 text-xs text-chrome-muted">{checking[agent.name] ? "Checking…" : "Not checked yet"}</li>
      {/each}
    </ul>
    <div class="panel mt-3">
      <div class="space-y-2 px-4 py-3">
        {#if agent.name === "opencode"}
          <p class="text-xs text-chrome-muted" data-testid="opencode-limits">OpenCode's headless runs can't be limited to slate's tools (<code>opencode run</code> has no permission flags), so slate opens its runs in a terminal, where it asks you. A headless run would use OpenCode's own permissions:</p>
        {:else}
          <p class="text-xs text-chrome-muted">What slate runs (headless: the prompt goes to stdin; only slate's MCP tools and reading are allowed, never skipping permissions):</p>
        {/if}
        <pre class="agent-output overflow-x-auto rounded-md bg-surface-2 p-2 whitespace-pre-wrap" aria-label="{agent.label} headless command">{agent.headless}</pre>
        <p class="text-xs text-chrome-muted">In a terminal:</p>
        <pre class="agent-output overflow-x-auto rounded-md bg-surface-2 p-2 whitespace-pre-wrap" aria-label="{agent.label} terminal command">{agent.interactive}</pre>
      </div>
    </div>
  </fieldset>
{/each}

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
  // the window's Space with its repo (`_config.md`), Browse… and
  // Clear. What code reviews go by is `CodeReviewSettings.svelte`.
  // OpenCode's settings show only when it is found or one is set.
  import { onMount } from "svelte";
  import { type AgentKind, type AgentTerminal, type AgentsSettings, type AgentsView, type ConnectStatus, type ModelOptions, type OpensIn, type ProjectRepo, type Settings, api } from "../api";
  import { message } from "../pageSession.svelte";
  import SettingRow from "../SettingRow.svelte";
  import CodeReviewSettings from "./CodeReviewSettings.svelte";
  import ModelPicker from "./ModelPicker.svelte";
  import StepSettings from "./StepSettings.svelte";
  import { agentLong, placeOf } from "./names";
  import { modelValue, splitModel } from "./modelFields";
  import { type Os, keysHere, os, words } from "../platform";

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

  /** Browse…: the repo picked in the folder dialog. */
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
  const OPENS = [
    { agent: "claude", key: "claude_opens" },
    { agent: "opencode", key: "opencode_opens" },
  ] as const;
  /** The terminals each system has (slate-core's `Terminal::on`). */
  const TERMINALS: Record<Os, [AgentTerminal, string][]> = {
    mac: [["wezterm", "WezTerm"], ["terminal", "Terminal"], ["ghostty", "Ghostty"], ["iterm", "iTerm"]],
    linux: [["wezterm", "WezTerm"], ["terminal", "Your desktop's terminal"], ["ghostty", "Ghostty"]],
    windows: [["wezterm", "WezTerm"], ["terminal", "Windows Terminal, else PowerShell"]],
  };
  let status = $state<Partial<Record<AgentKind, ConnectStatus>>>({});
  let checking = $state<Partial<Record<AgentKind, boolean>>>({});
  let tested = $state<Partial<Record<AgentKind, string>>>({});
  /** The fix waiting for confirmation: agent and check id. */
  let confirming = $state<{ agent: AgentKind; check: string } | null>(null);

  /** OpenCode's settings show once it is found or one of them is set (the core's `AgentsSettings::shows`). */
  const opencodeShown = $derived(view?.agents.find((a) => a.name === "opencode")?.shown ?? false);

  /** The models each agent's pickers offer (null: loading). */
  let modelOptions = $state<Partial<Record<AgentKind, ModelOptions | null>>>({});
  async function refreshModels(agent: AgentKind) {
    try {
      modelOptions[agent] = await api.agentModelOptions(agent);
    } catch (e) {
      // The command may not exist (an older build): the picker falls back to a text field.
      modelOptions[agent] = { agent, options: [], source: "unavailable", note: message(e) };
    }
  }

  /** The model picker's change, saved (T3's splits `provider: model` back apart). */
  function setModel(next: AgentsSettings, agent: AgentKind, value: string) {
    if (agent === "t3") {
      const { provider, model } = splitModel(value);
      if (!value) {
        next.t3_provider = "";
        next.t3_model = "";
      } else {
        if (provider) next.t3_provider = provider;
        next.t3_model = model;
      }
    } else if (agent === "claude") next.claude_model = value;
    else next.opencode_model = value;
  }

  const modelHelp = (agent: AgentKind) =>
    agent === "claude"
      ? "The model slate's headless runs pass to Claude Code (--model); empty: Claude Code's own default. The list is slate's aliases; Custom… types any id."
      : agent === "opencode"
        ? "The model opencode run --model uses; empty: OpenCode's default. The list comes from `opencode models`."
        : "T3 Code's provider and model for slate's runs; empty: the project's default model in T3 Code. The list is the providers set up in T3 Code and their models.";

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
      for (const a of ["claude", "opencode", "t3"] as AgentKind[]) void refreshModels(a);
    });
  });

  const select = "field min-w-48";
</script>

<p class="text-xs text-chrome-muted">
  slate can run Claude Code, OpenCode or T3 Code for you, one session per plan, with a different agent and model per step of the flow. Copy for
  Claude (<kbd>SPC c</kbd>) and the copy actions still work as before: use whichever suits.
</p>

<fieldset>
  <legend class="mb-2 text-[13px] font-semibold">Running agents</legend>
  <div class="panel">
    <SettingRow label="Default agent" help={keysHere("What SPC a a and ⌘↵ run. SPC a s asks each time.")} for="setting-agent">
      <select
        id="setting-agent"
        class={select}
        value={agentsSettings.default}
        onchange={(e) => save((a) => (a.default = e.currentTarget.value as AgentKind))}
      >
        <option value="claude">Claude Code</option>
        <option value="opencode">OpenCode</option>
        <option value="t3">T3 Code</option>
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
        <option value="">Automatic (WezTerm when installed, else {words().terminal})</option>
        {#each TERMINALS[os()] as [name, label] (name)}<option value={name}>{label}</option>{/each}
      </select>
    </SettingRow>
    {#each OPENS as { agent, key } (agent)}
      {#if view?.agents.find((a) => a.name === agent)?.shown}
        <SettingRow
          label="{agentLong(agent)} opens in"
          help="Builds and Open in terminal. In its app a run is a new session with the prompt typed in: you press Enter there, choose the model there, and slate can't resume it or show whether it is working."
          for="setting-opens-{agent}"
        >
          <select id="setting-opens-{agent}" class={select} value={agentsSettings[key]} onchange={(e) => save((a) => (a[key] = e.currentTarget.value as OpensIn))}>
            <option value="terminal">A terminal</option>
            <option value="app">{placeOf(agent, "app").replace(/^t/, "T")}</option>
          </select>
        </SettingRow>
      {/if}
    {/each}
    <SettingRow label="End idle sessions after" help="A plan's live session ends when idle this long (or when slate quits); the next run resumes it. A code review's language server that nobody asks anything for as long stops too, until you next hover." for="setting-idle">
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
    <SettingRow label="This computer's name" help="Written on a ticket while it is built here, in a Space that syncs, so your other computers say where. Give each computer its own. Kept on this computer." for="setting-computer">
      <input
        id="setting-computer"
        class="field w-48"
        maxlength="40"
        placeholder={view?.computer}
        value={agentsSettings.computer ?? ""}
        onchange={(e) => save((a) => (a.computer = e.currentTarget.value.trim()))}
      />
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

<StepSettings settings={agentsSettings} modelOptions={modelOptions} {save} refresh={refreshModels} />

<CodeReviewSettings {settings} {onsave} {report} />

{#if space}
  <fieldset>
    <legend class="mb-2 text-[13px] font-semibold">Projects</legend>
    <p class="mb-2 text-xs text-chrome-muted">An agent runs in its project's repo. Each project of {space} with its repo, kept in _config.md. In a synced Space, one that is elsewhere on this computer is remembered here only.</p>
    <ul class="panel" aria-label="Projects">
      {#each projects as p (p.name)}
        <li class="setting-row">
          <div class="setting-text">
            <span class="block text-[13px] font-medium">{p.name}</span>
            <span class="block truncate font-mono text-xs text-chrome-muted" title={p.repo ?? undefined}>{p.repo ?? "no repo"}</span>
          </div>
          <div class="setting-control">
          {#if p.here}
            <span class="badge" title="Only this computer has it here: _config.md, which syncs, says somewhere else">this computer</span>
          {:else if p.repo && !p.found}
            <span class="badge" title="That folder isn't here: Browse… to say where it is on this computer">not on this computer</span>
          {/if}
          <button class="btn btn-secondary btn-sm" onclick={() => void browseRepo(p.name)}>Browse…</button>
          <button class="btn btn-quiet btn-sm" disabled={!p.repo} onclick={() => void clearRepo(p.name)}>Clear</button>
          </div>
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
      <SettingRow label="CLI" help={agent.path ?? `No ${agent.name} on the PATH or in ${words().bins}.`}>
        <button class="btn btn-secondary btn-sm" disabled={!agent.path} onclick={() => void test(agent.name)}>Test</button>
      </SettingRow>
      {#if tested[agent.name]}
        <p class="px-4 pb-2 font-mono text-[11px] text-chrome-muted" aria-label="{agent.label} version">{tested[agent.name]}</p>
      {/if}
      <SettingRow label="Model" help={modelHelp(agent.name)} note={modelOptions[agent.name]?.note} noteid={`model-${agent.name}-note`}>
        <ModelPicker
          agent={agent.name}
          value={modelValue(agentsSettings, agent.name)}
          options={modelOptions[agent.name] ?? null}
          onchange={(v) => save((a) => setModel(a, agent.name, v))}
          onrefresh={() => refreshModels(agent.name)}
          testid={`model-${agent.name}`}
        />
      </SettingRow>
      {#if agent.name === "t3"}<!-- T3 Code's provider, and how its output reaches the panel. -->
        <SettingRow label="Provider" help="T3 Code's provider instance slate's runs use (empty: the project's default). The model picker fills it in." for="setting-t3-provider">
          <input
            id="setting-t3-provider"
            class="field w-44 font-mono"
            placeholder="claudeAgent"
            value={agentsSettings.t3_provider}
            onchange={(e) => save((a) => (a.t3_provider = e.currentTarget.value.trim()))}
          />
        </SettingRow>
        <SettingRow
          label="Output"
          help="How a run's output reaches the Agent panel: Live polls the thread while it runs; Final shows the reply when it ends."
          for="setting-t3-output"
        >
          <select
            id="setting-t3-output"
            class={select}
            value={agentsSettings.t3_output ?? "live"}
            onchange={(e) => save((a) => (a.t3_output = e.currentTarget.value as "live" | "final"))}
          >
            <option value="live">Live polling</option>
            <option value="final">Final reply only</option>
          </select>
        </SettingRow>
        <SettingRow label="Poll every" help="Seconds between polls in Live mode (at least 1)." for="setting-t3-poll">
          <input
            id="setting-t3-poll"
            class="field w-20"
            type="number"
            min="1"
            max="60"
            value={agentsSettings.t3_poll_secs ?? 1}
            onchange={(e) => save((a) => (a.t3_poll_secs = Math.min(60, Math.max(1, Math.round(e.currentTarget.valueAsNumber || 1)))))}
          />
          <span class="text-xs text-chrome-muted">seconds</span>
        </SettingRow>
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
        {:else if agent.name === "t3"}
          <p class="text-xs text-chrome-muted" data-testid="t3-limits">
            T3 Code runs are headless: the thread appears in the T3 Code app (desktop, web or phone), where approvals follow its permission
            mode — slate can't limit T3 Code's tools the way it limits Claude's. Stop only stops waiting for the reply; the turn keeps running
            in T3 Code.
          </p>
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

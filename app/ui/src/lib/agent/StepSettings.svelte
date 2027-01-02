<script lang="ts">
  // Settings → Agents' per-step table: which agent (and model) runs each step
  // of the sw flow — Grill, Write spec, Build, Tickets, Pickup, Triage. A row
  // with none runs the default agent (and its default model); Reset clears a
  // row back to that. The model column is the agent's picker (ModelPicker).
  // Last is who writes the tour of a code review (`tour`, no step of the flow):
  // with no row the agent that built the change, never the default agent. Only
  // Claude Code can be picked: slate runs it with no tools.
  import type { AgentsSettings, AgentKind, ModelOptions, StepChoice } from "../types/agents";
  import { splitModel } from "./modelFields";
  import ModelPicker from "./ModelPicker.svelte";

  interface Props {
    settings: AgentsSettings;
    /** The models found per agent (null: loading). */
    modelOptions: Partial<Record<AgentKind, ModelOptions | null>>;
    /** Saves a change to the agents settings (Settings' save). */
    save: (change: (next: AgentsSettings) => void) => void;
    /** Re-reads one agent's models. */
    refresh: (agent: AgentKind) => void;
  }

  let { settings, modelOptions, save, refresh }: Props = $props();

  /** `advice`: the kind of model that suits the step. Kinds, not names: models change, and each agent has its own. */
  const STEPS: { key: string; label: string; advice: string }[] = [
    { key: "grill", label: "Grill", advice: "Strong reasoning model: it finds the gaps in a plan, and everything after builds on its decisions." },
    { key: "spec", label: "Write spec", advice: "Strong reasoning model: a mistake here is built into every ticket." },
    { key: "build", label: "Build", advice: "Strong coding model: it writes the code and the tests, and its review runs on this model too." },
    { key: "tickets", label: "Tickets", advice: "Mid-range model: it splits up a spec that is already decided. Go stronger for a large or tangled one." },
    { key: "pickup", label: "Pickup", advice: "Fast, cheap model: it mostly reads and sums up. Go stronger if you carry on building in the same session." },
    { key: "triage", label: "Triage", advice: "Mid-range model: it sorts the Inbox and checks each claim against the code." },
  ];

  const TOUR = "tour";
  const tour = $derived(settings.steps?.[TOUR]);
  const NAMES: Record<AgentKind, string> = { claude: "Claude Code", opencode: "OpenCode", t3: "T3 Code" };

  const row = (key: string): StepChoice | undefined => settings.steps?.[key];
  /** The row's agent: its own, else the default agent. */
  const rowAgent = (key: string): AgentKind => row(key)?.agent ?? settings.default;
  /** The row's model: its own, else the agent's default model (T3's shows `provider: model`). */
  const rowModel = (key: string): string => {
    const model = row(key)?.model ?? "";
    if (!model) return "";
    // A model saved without its provider runs on T3 Code's own (`t3_provider`).
    return rowAgent(key) === "t3" && settings.t3_provider && !splitModel(model).provider ? `${settings.t3_provider}: ${model}` : model;
  };

  function setAgent(key: string, agent: AgentKind) {
    save((a) => {
      a.steps = { ...(a.steps ?? {}) };
      // The model belongs to the old agent's id space: it goes with it.
      a.steps[key] = { agent, model: "" };
    });
  }

  function setModel(key: string, value: string) {
    save((a) => {
      a.steps = { ...(a.steps ?? {}) };
      // T3's are `provider: model`, kept whole: a step's provider is its own.
      a.steps[key] = { agent: rowAgent(key), model: value };
    });
  }

  function reset(key: string) {
    save((a) => {
      a.steps = { ...(a.steps ?? {}) };
      delete a.steps[key];
    });
  }
</script>

<fieldset>
  <legend class="mb-2 text-[13px] font-semibold">Steps</legend>
  <p class="mb-2 text-xs text-chrome-muted">
    Which agent (and model) runs each step of the flow. A row with none runs the default agent. The model column offers what slate found for
    that agent; Custom… types any id. The note under each step says what kind of model suits it: a stronger one costs more.
  </p>
  <div class="panel" data-testid="step-table">
    {#each STEPS as step (step.key)}
      <div class="setting-row" data-step={step.key}>
        <div class="setting-control">
        <span class="w-24 shrink-0 text-[13px] font-medium">{step.label}</span>
        <select
          class="field w-36"
          aria-label="{step.label} agent"
          value={rowAgent(step.key)}
          onchange={(e) => setAgent(step.key, e.currentTarget.value as AgentKind)}
        >
          <option value="claude">Claude Code</option>
          <option value="opencode">OpenCode</option>
          <option value="t3">T3 Code</option>
        </select>
        </div>
        <ModelPicker
          agent={rowAgent(step.key)}
          value={rowModel(step.key)}
          options={modelOptions[rowAgent(step.key)] ?? null}
          onchange={(v) => setModel(step.key, v)}
          onrefresh={() => refresh(rowAgent(step.key))}
          testid={`step-model-${step.key}`}
          label="{step.label} model"
        />
        <button
          class="btn btn-quiet btn-sm ml-auto"
          data-testid={`step-reset-${step.key}`}
          disabled={!row(step.key)}
          title="This step runs the default agent again"
          onclick={() => reset(step.key)}>Reset</button
        >
        <p class="setting-note" data-testid={`step-advice-${step.key}`}>{step.advice}</p>
        {#if modelOptions[rowAgent(step.key)]?.note}
          <p class="setting-note" data-testid={`step-model-${step.key}-note`}>{modelOptions[rowAgent(step.key)]?.note}</p>
        {/if}
      </div>
    {/each}
    <div class="setting-row" data-step={TOUR}>
      <div class="setting-control">
        <span class="w-24 shrink-0 text-[13px] font-medium">Tour</span>
        <select
          id="step-tour-agent"
          class="field w-44"
          aria-label="Tour agent"
          value={tour?.agent ?? ""}
          onchange={(e) => (e.currentTarget.value ? setAgent(TOUR, e.currentTarget.value as AgentKind) : reset(TOUR))}
        >
          <option value="">The agent that built it</option>
          <option value="claude">Claude Code</option>
          {#if tour && tour.agent !== "claude"}<option value={tour.agent} disabled>{NAMES[tour.agent]} (can't write it)</option>{/if}
        </select>
      </div>
      {#if tour?.agent === "claude"}
        <ModelPicker
          agent="claude"
          value={rowModel(TOUR)}
          options={modelOptions.claude ?? null}
          onchange={(v) => setModel(TOUR, v)}
          onrefresh={() => refresh("claude")}
          testid="step-model-tour"
          label="Tour model"
        />
      {/if}
      <button class="btn btn-quiet btn-sm ml-auto" data-testid="step-reset-tour" disabled={!tour} title="The agent that built the change writes its tour again" onclick={() => reset(TOUR)}>Reset</button>
      <p class="setting-note" data-testid="step-tour-note">
        {#if !tour}
          Who explains a change in its code review. Another model writes it after the build, from the builder's notes: a fast, cheap one will do. Not OpenCode or T3 Code: slate can't be sure they run without tools.
        {:else if tour.agent === "claude"}
          The change's code, its ticket and the builder's notes are sent to this model's provider. It runs without tools, and a fast, cheap model will do.
        {:else}
          {NAMES[tour.agent]} writes no tours: slate can't be sure it runs without tools. Pick another.
        {/if}
      </p>
    </div>
  </div>
</fieldset>

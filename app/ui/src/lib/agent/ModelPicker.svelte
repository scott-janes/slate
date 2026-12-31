<script lang="ts">
  // One model picker: the models `agent_model_options` found (Refresh re-reads
  // them), an "Agent default" entry for empty, and "Custom…" for any id the
  // list doesn't have. When there are none (or the command isn't there), it is
  // a plain text field, so a model can always be typed. The row it sits in
  // shows the options' note.
  import type { AgentKind, ModelOptions } from "../types/agents";

  interface Props {
    agent: AgentKind;
    /** The stored model; "" is the agent's default. */
    value: string;
    /** The options, or null while they load. */
    options: ModelOptions | null;
    onchange: (value: string) => void;
    onrefresh: () => void;
    /** The text field's test id (the select gets `-select`). */
    testid: string;
    /** Names the control for its label (aria-label). */
    label?: string;
  }

  let { agent, value, options, onchange, onrefresh, testid, label = "Model" }: Props = $props();

  /** The user chose "Custom…": the text field shows whatever they type. */
  let picked = $state(false);
  /** What was typed after "Custom…": the field starts empty for a new id. */
  let typed = $state("");

  const loading = $derived(options === null);
  const free = $derived(options !== null && (options.options.length === 0 || options.source === "unavailable"));
  /** A provider with its model still to type (`cursor: `). */
  const unfinished = (v: string) => v.trimEnd().endsWith(":");
  /** Typing a custom id: "Custom…" picked, or a value the list doesn't hold. */
  const custom = $derived(!loading && !free && (picked || (value !== "" && !options!.options.some((o) => o.value === value))));
</script>

<div class="setting-control">
  {#if loading || !free}
    <select
      class="field w-52"
      data-testid="{testid}-select"
      aria-label="{label} for {agent}"
      disabled={loading}
      value={custom ? "__custom" : value}
      onchange={(e) => {
        const v = e.currentTarget.value;
        if (v === "__custom") {
          picked = true;
          typed = "";
        } else if (unfinished(v)) {
          // A provider slate has no models for: the field starts with it.
          picked = true;
          typed = v;
        } else {
          picked = false;
          onchange(v);
        }
      }}
    >
      {#if loading}
        <option value="">Loading models…</option>
      {:else}
        <option value="">Agent default</option>
        {#each options!.options as o (o.value)}
          <option value={o.value}>{o.label}</option>
        {/each}
        <option value="__custom">Custom…</option>
      {/if}
    </select>
  {/if}
  {#if free}
    <input
      class="field w-52 font-mono"
      data-testid={testid}
      aria-label="{label} for {agent}"
      placeholder="model id"
      {value}
      onchange={(e) => onchange(e.currentTarget.value.trim())}
    />
  {:else if custom}
    <input
      class="field w-52 font-mono"
      data-testid={testid}
      aria-label="{label} for {agent}"
      placeholder="model id"
      value={picked ? typed : value}
      onchange={(e) => {
        const v = e.currentTarget.value.trim().replace(/:\s+/, ": ");
        // Without a model yet, the provider stays ready to type after.
        if (picked) typed = unfinished(v) ? `${v} ` : v;
        if (!unfinished(v)) onchange(v);
      }}
    />
  {/if}
  <button class="btn btn-quiet btn-sm" aria-label="Refresh {label} for {agent}" disabled={loading} onclick={onrefresh}>Refresh</button>
</div>

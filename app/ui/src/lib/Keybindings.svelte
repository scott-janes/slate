<script lang="ts">
  // The Keybindings screen (in Settings): the global shortcuts, the leader
  // and every leader action from `[keys]`, each with Record (press the new
  // keys) and Reset; the shortcuts slate-core reserves (slate's own, the
  // grill's and the picker's ctrl keys, the system's) are listed as fixed. Recording a
  // global shortcut takes the next key pressed with ⌘, ⌃ or ⌥; a leader
  // binding takes keys until <cr> (<bs> drops one). <esc> cancels. Every
  // change is saved through slate-core, which refuses clashes (two actions
  // on the same keys, a binding that is the start of another, a shortcut
  // slate or the system already uses) with a message shown here.
  import type { GlobalAction, LeaderAction, Settings, SettingsView } from "./api";
  import { os } from "./platform";
  import { GLOBAL_ACTIONS, shortcutOf, showShortcut } from "./shortcuts";

  type Keys = Settings["keys"];

  interface Props {
    keys: Keys;
    defaults: Keys;
    /** Every leader action (slate-core's), in order. */
    actions: SettingsView["leader_actions"];
    /** The shortcuts slate and the system keep (slate-core's), listed as fixed. */
    reserved: SettingsView["reserved_shortcuts"];
    /** Saves the keys; resolves to the core's refusal, or null once saved. */
    onsave: (keys: Keys) => Promise<string | null>;
  }

  let { keys, defaults, actions, reserved, onsave }: Props = $props();
  const labelOf = (action: LeaderAction) => actions.find((a) => a.name === action)?.label ?? action;

  type Recording =
    | { kind: "shortcut"; action: GlobalAction }
    | { kind: "binding"; action: LeaderAction; typed: string }
    | { kind: "leader" };
  let recording = $state<Recording | null>(null);
  let problem = $state<string | null>(null);
  let saved = $state<string | null>(null);

  const leaderName = $derived(keys.leader === "space" ? "SPC" : keys.leader);
  const showBinding = (k: string) => (k ? `${leaderName} ${[...k].join(" ")}` : "none");

  async function save(change: (next: Keys) => void, what: string) {
    const next = $state.snapshot(keys) as Keys;
    change(next);
    recording = null;
    const refused = await onsave(next);
    problem = refused;
    saved = refused ? null : what;
  }

  const MODIFIER_KEYS = ["Shift", "Control", "Alt", "Meta"];

  function recordKey(e: KeyboardEvent) {
    const r = recording;
    if (!r) return;
    e.preventDefault();
    e.stopPropagation();
    if (MODIFIER_KEYS.includes(e.key)) return;
    if (e.key === "Escape") {
      recording = null;
      return;
    }
    if (r.kind === "shortcut") {
      const pressed = shortcutOf(e);
      if (!pressed) {
        problem = `A shortcut needs ${os() === "mac" ? "⌘, ⌃ or ⌥" : "Ctrl or Alt"}, or it would take a key you type`;
        return;
      }
      void save((n) => (n.shortcuts[r.action] = pressed), `${GLOBAL_ACTIONS[r.action]} is ${showShortcut(pressed)}`);
    } else if (r.kind === "leader") {
      if (e.metaKey || e.ctrlKey || e.altKey || e.key.length !== 1) return;
      const leader = e.key === " " ? "space" : e.key;
      void save((n) => (n.leader = leader), `The leader is ${leader === "space" ? "Space" : leader}`);
    } else if (e.key === "Enter") {
      if (r.typed) void save((n) => (n.leader_bindings[r.action] = r.typed), `${labelOf(r.action)} is ${showBinding(r.typed)}`);
    } else if (e.key === "Backspace") {
      recording = { ...r, typed: r.typed.slice(0, -1) };
    } else if (e.key.length === 1 && e.key !== " " && !e.metaKey && !e.ctrlKey && !e.altKey) {
      recording = { ...r, typed: r.typed + e.key };
    }
  }

  function start(next: Recording) {
    problem = null;
    saved = null;
    recording = next;
  }

  const isRecording = (kind: Recording["kind"], action?: string) =>
    recording?.kind === kind && (!action || ("action" in recording && recording.action === action));

  const GLOBALS = Object.entries(GLOBAL_ACTIONS) as [GlobalAction, string][];
  const LEADERS = $derived(actions.map((a) => [a.name, a.label] as [LeaderAction, string]));

  const button = "btn btn-secondary btn-sm";
  const row = "flex flex-wrap items-center gap-3 border-b border-chrome-border px-4 py-2 last:border-b-0";
</script>

<fieldset class="space-y-6" aria-labelledby="keybindings-title">
  <legend id="keybindings-title" class="sr-only">Keybindings</legend>

  {#if problem}
    <p role="alert" aria-label="Keybindings problem" class="text-sm text-chrome-danger">{problem}</p>
  {:else if saved}
    <p role="status" class="text-sm text-chrome-muted">Saved: {saved}</p>
  {/if}

  {#snippet recorder(label: string, kind: Recording["kind"], begin: () => void, action?: string, typed?: string)}
    {#if isRecording(kind, action)}
      <button class="{button} border-chrome-accent text-chrome-accent" aria-label="Recording: {label}" onkeydown={recordKey} {@attach (n) => n.focus()}>
        {#if kind === "binding"}{leaderName} {[...(typed ?? "")].join(" ")}… <span class="text-chrome-muted">&lt;cr&gt; done · &lt;esc&gt; cancel</span>
        {:else}Press the keys… <span class="text-chrome-muted">&lt;esc&gt; cancel</span>{/if}
      </button>
    {:else}
      <button class={button} aria-label="Record: {label}" onclick={begin}>Record</button>
    {/if}
  {/snippet}

  <div>
  <h3 class="mb-1 text-sm font-semibold">Shortcuts</h3>
  <p class="mb-2 text-xs text-chrome-muted">Work anywhere in the window, over the editor and the picker.</p>
  <table class="panel w-full overflow-hidden text-sm" aria-label="Shortcuts">
    <tbody>
      {#each GLOBALS as [action, label] (action)}
        <tr class={row}>
          <th scope="row" class="min-w-20 flex-1 text-left font-normal">{label}</th>
          <td><kbd aria-label="Shortcut: {label}">{showShortcut(keys.shortcuts[action] ?? "")}</kbd></td>
          <td class="ml-auto flex gap-1">
            {@render recorder(`shortcut ${label}`, "shortcut", () => start({ kind: "shortcut", action }), action)}
            <button
              class={button}
              aria-label="Reset: shortcut {label}"
              disabled={keys.shortcuts[action] === defaults.shortcuts[action]}
              onclick={() => void save((n) => (n.shortcuts[action] = defaults.shortcuts[action]), `${label} is ${showShortcut(defaults.shortcuts[action])}`)}
              >Reset</button
            >
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
  </div>

  <div>
  <h3 class="mb-1 text-sm font-semibold">Reserved</h3>
  <p class="mb-2 text-xs text-chrome-muted">slate's own keys and the system's: no shortcut may take them.</p>
  <table class="panel w-full overflow-hidden text-sm" aria-label="Reserved shortcuts">
    <tbody>
      {#each reserved as { shortcut, what } (shortcut)}
        <tr class="{row} text-chrome-muted">
          <th scope="row" class="min-w-20 flex-1 text-left font-normal">{what}</th>
          <td><kbd>{showShortcut(shortcut)}</kbd></td>
          <td class="text-xs">fixed</td>
        </tr>
      {/each}
    </tbody>
  </table>
  </div>

  <div>
  <h3 class="mb-1 text-sm font-semibold">Leader keys</h3>
  <p class="mb-2 text-xs text-chrome-muted">The keys after the leader, in Vim normal mode. Record, then type the keys and &lt;cr&gt;.</p>
  <table class="panel w-full overflow-hidden text-sm" aria-label="Leader keys">
    <tbody>
      <tr class={row}>
        <th scope="row" class="min-w-20 flex-1 text-left font-normal">Leader (in Vim normal mode)</th>
        <td><kbd aria-label="Leader keys">{keys.leader === "space" ? "Space" : keys.leader}</kbd></td>
        <td class="ml-auto flex gap-1">
          {@render recorder("Leader", "leader", () => start({ kind: "leader" }))}
          <button
            class={button}
            aria-label="Reset: Leader"
            disabled={keys.leader === defaults.leader}
            onclick={() => void save((n) => (n.leader = defaults.leader), "The leader is Space")}>Reset</button
          >
        </td>
      </tr>
      {#each LEADERS as [action, label] (action)}
        <tr class={row}>
          <th scope="row" class="min-w-20 flex-1 text-left font-normal">{label}</th>
          <td><kbd aria-label="Keys: {label}">{showBinding(keys.leader_bindings[action] ?? "")}</kbd></td>
          <td class="ml-auto flex gap-1">
            {@render recorder(
              label,
              "binding",
              () => start({ kind: "binding", action, typed: "" }),
              action,
              recording?.kind === "binding" && recording.action === action ? recording.typed : "",
            )}
            <button
              class={button}
              aria-label="Reset: {label}"
              disabled={keys.leader_bindings[action] === defaults.leader_bindings[action]}
              onclick={() =>
                void save(
                  (n) => (n.leader_bindings[action] = defaults.leader_bindings[action]),
                  `${label} is ${showBinding(defaults.leader_bindings[action])}`,
                )}>Reset</button
            >
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
  </div>

</fieldset>

<script lang="ts">
  // Settings → Agents → Code review's Language servers: each server slate knows, the files
  // it is for and whether it is on this computer, its command (empty: the
  // built-in one) and a switch. slate starts them for code reviews and
  // installs none.
  import { type LanguageServer, type ServerSettings, type Settings, api } from "../api";
  import { message } from "../pageSession.svelte";
  import SettingRow from "../SettingRow.svelte";

  interface Props {
    settings: Settings;
    onsave: (settings: Settings) => void;
    /** Shows an error as a toast. */
    report: (error: string) => void;
  }
  let { settings, onsave, report }: Props = $props();

  let servers = $state.raw<LanguageServer[]>([]);
  const set = (name: string): ServerSettings => ({ command: "", off: false, ...settings.code_review?.servers?.[name] });

  // Also once a change is saved: another command may be there, or not.
  $effect(() => {
    void settings.code_review;
    api.languageServers().then(
      (found) => (servers = found),
      (e) => report(message(e)),
    );
  });

  function change(name: string, to: Partial<ServerSettings>) {
    const next = $state.snapshot(settings) as Settings;
    const servers = { ...next.code_review?.servers, [name]: { ...set(name), ...to } };
    // As it comes: nothing to keep.
    if (!servers[name].command && !servers[name].off) delete servers[name];
    next.code_review = { view: "by-file", ...next.code_review, servers };
    onsave(next);
  }

  const help = (s: LanguageServer) => `${s.extensions.map((e) => `.${e}`).join(" ")} files. ${s.found ?? `No ${set(s.name).command || s.name} on the PATH.`}`;
</script>

<div role="group" aria-labelledby="language-servers">
  <h4 class="mt-4 mb-2 text-[13px] font-medium" id="language-servers">Language servers</h4>
  <p class="mb-2 text-xs text-chrome-muted">
    Hover in a code review asks these. slate starts the ones a change needs when its code review opens, and never installs one: Help's Code
    reviews says how to get each.
  </p>
  <div class="panel">
    {#each servers as s (s.name)}
      {const { command, off } = $derived(set(s.name))}
      <SettingRow label={s.name} help={help(s)} for="setting-server-{s.name}">
        {#if !s.found}<span class="badge" title="There is no hover in these files until it is installed">not found</span>{/if}
        <input
          id="setting-server-{s.name}"
          class="field w-56 font-mono"
          aria-label="{s.name} command"
          title={'The program and its arguments; "double quotes" keep one with spaces together. Empty: the one shown'}
          placeholder={s.command}
          value={command}
          disabled={off}
          onchange={(e) => change(s.name, { command: e.currentTarget.value.trim() })}
        />
        <input type="checkbox" class="toggle" aria-label="Use {s.name}" checked={!off} onchange={(e) => change(s.name, { off: !e.currentTarget.checked })} />
      </SettingRow>
    {/each}
  </div>
</div>

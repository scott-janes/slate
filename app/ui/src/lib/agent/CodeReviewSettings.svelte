<script lang="ts">
  // Settings → Agents' Code review: the style one opens in, the tours builds
  // write, and the language servers asked about the code (`LanguageServers.svelte`).
  import type { Settings } from "../api";
  import SettingRow from "../SettingRow.svelte";
  import LanguageServers from "./LanguageServers.svelte";

  interface Props {
    settings: Settings;
    onsave: (settings: Settings) => void;
    /** Shows an error as a toast. */
    report: (error: string) => void;
  }
  let { settings, onsave, report }: Props = $props();

  type CodeReview = NonNullable<Settings["code_review"]>;
  const now = $derived(settings.code_review);

  function change(what: Partial<CodeReview>) {
    const next = $state.snapshot(settings) as Settings;
    next.code_review = { view: "by-file", ...next.code_review, ...what };
    onsave(next);
  }

  function over(lines: number) {
    change({ large: Number.isNaN(lines) ? 300 : Math.min(100000, Math.max(1, Math.round(lines))) });
  }
</script>

<fieldset>
  <legend class="mb-2 text-[13px] font-semibold">Code review</legend>
  <div class="panel">
    <SettingRow label="Open reviews in" help="Hunks shows one change at a time, Diff the files with all that changed in each, Tour the steps the agent that built it wrote. You can go from one to the other in the review." for="setting-open-reviews-in">
      <select
        id="setting-open-reviews-in"
        class="field min-w-48"
        value={now?.open_in ?? "hunks"}
        onchange={(e) => change({ open_in: e.currentTarget.value as CodeReview["open_in"] })}
      >
        <option value="hunks">Hunks</option>
        <option value="diff">Diff</option>
        <option value="tour">Tour</option>
        <option value="last">The last one you used</option>
      </select>
    </SettingRow>
    <SettingRow label="Open in Tour when a change is big" help="Over this many lines, added and removed together, whatever reviews open in. One with no tour opens in Hunks." for="setting-large-review">
      <input
        id="setting-large-review"
        class="field w-20"
        type="number"
        min="1"
        max="100000"
        value={now?.large ?? 300}
        disabled={now?.large_in_tour === false}
        onchange={(e) => over(e.currentTarget.valueAsNumber)}
      />
      <span class="text-xs text-chrome-muted">lines</span>
      <input type="checkbox" class="toggle" aria-label="Open big changes in Tour" checked={now?.large_in_tour ?? true} onchange={(e) => change({ large_in_tour: e.currentTarget.checked })} />
    </SettingRow>
    <SettingRow label="Build writes the tour" help="In projects with Code review on, a build ends by explaining its change step by step, for the Tour. It takes the agent a little longer. With another model set to write it, the build only leaves notes for that." for="setting-build-tour">
      <button class="btn btn-quiet btn-sm" title="Steps → Tour: the agent that built it, or another model" onclick={() => document.getElementById("step-tour-agent")?.focus()}>Who writes it</button>
      <input id="setting-build-tour" type="checkbox" class="toggle" checked={now?.tour ?? true} onchange={(e) => change({ tour: e.currentTarget.checked })} />
    </SettingRow>
  </div>
  <LanguageServers {settings} {onsave} {report} />
</fieldset>

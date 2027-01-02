<script lang="ts">
  // Settings → Agents' Code review: the style one opens in, and the language
  // servers asked about the code (`LanguageServers.svelte`).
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

  type OpenIn = NonNullable<NonNullable<Settings["code_review"]>["open_in"]>;

  function openIn(style: OpenIn) {
    const next = $state.snapshot(settings) as Settings;
    next.code_review = { view: "by-file", ...next.code_review, open_in: style };
    onsave(next);
  }
</script>

<fieldset>
  <legend class="mb-2 text-[13px] font-semibold">Code review</legend>
  <div class="panel">
    <SettingRow label="Open reviews in" help="Hunks shows one change at a time, Diff the files with all that changed in each. You can go from one to the other in the review." for="setting-open-reviews-in">
      <select
        id="setting-open-reviews-in"
        class="field min-w-48"
        value={settings.code_review?.open_in ?? "hunks"}
        onchange={(e) => openIn(e.currentTarget.value as OpenIn)}
      >
        <option value="hunks">Hunks</option>
        <option value="diff">Diff</option>
        <option value="last">The last one you used</option>
      </select>
    </SettingRow>
  </div>
  <LanguageServers {settings} {onsave} {report} />
</fieldset>

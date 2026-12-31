<script lang="ts">
  // "Set up my server": the address and login of the user's own server, then
  // its fingerprint to confirm (unless it is the one trusted before), then
  // the steps as slate works through them. Either sends a Space there
  // (Settings) or gets one from there (a window whose Space is missing).
  import { onMount } from "svelte";
  import { api, type ServerKey, type ServerLogin } from "./api";
  import { message } from "./pageSession.svelte";

  interface Props {
    /** The Space here; to `get` one, its name there. */
    space: string;
    /** The address of the server, when its link was tried and got nowhere. */
    found?: string;
    /** `upload` it to the server, or `get` one from there. */
    does: "upload" | "get";
    /** Does it, once the server is confirmed; throws why not. */
    run: (login: ServerLogin, options: { openWeb: boolean; from: string }) => Promise<void>;
    report: (error: string) => void;
    oncancel: () => void;
  }

  let { space, found = "", does, run, report, oncancel }: Props = $props();

  // svelte-ignore state_referenced_locally
  let address = $state(found);
  let user = $state("");
  let password = $state("");
  let openWeb = $state(false);
  // svelte-ignore state_referenced_locally
  let from = $state(space);
  /** The server's fingerprint, while it waits to be confirmed. */
  let key = $state<ServerKey | null>(null);
  let working = $state(false);
  let step = $state("");

  const ready = $derived(!!address.trim() && !!user.trim() && !!from.trim());

  onMount(() => {
    const listening = api.onServerStep((text) => (step = text));
    return () => void listening.then((stop) => stop()).catch(() => {});
  });

  /** Asks the server for its fingerprint; one trusted before goes straight on. */
  async function connect(event: SubmitEvent) {
    event.preventDefault();
    if (working || !ready) return;
    working = true;
    step = "Connecting";
    try {
      const found = await api.serverKey(address.trim());
      if (found.trusted === found.fingerprint) await go(found.fingerprint);
      else key = found;
    } catch (e) {
      report(message(e));
    }
    working = false;
  }

  async function confirm() {
    if (working || !key) return;
    const { fingerprint } = key;
    working = true;
    key = null;
    try {
      await go(fingerprint);
    } catch (e) {
      report(message(e));
    }
    working = false;
  }

  async function go(fingerprint: string) {
    step = "Logging in";
    await run({ address: address.trim(), user: user.trim(), password, fingerprint }, { openWeb, from: from.trim() });
    // Used once: a failure leaves it to try again with, this is success.
    password = "";
  }
</script>

<div role="group" aria-label={does === "upload" ? `Set up my server for ${space}` : "Get it from my server"} class="space-y-3 text-left text-[13px]">
  {#if key}
    {#if key.trusted}
      <p class="font-medium">This server's fingerprint has changed.</p>
      <p>
        That happens if it was reinstalled. If it wasn't, something else may be answering in its place: don't continue. It was
        <code class="break-all">{key.trusted}</code>
      </p>
    {:else}
      <p>First time meeting {address.trim()}. If you want to be sure it's yours, compare this with the fingerprint shown on the server.</p>
    {/if}
    <p><code class="break-all" aria-label="Fingerprint">{key.fingerprint}</code></p>
    <div class="flex gap-2">
      <button class="btn btn-primary" type="button" onclick={() => void confirm()}>It's my server, continue</button>
      <button class="btn btn-quiet" type="button" onclick={() => (key = null)}>Back</button>
    </div>
  {:else}
    {#if found}
      <p>{found} looks like a server slate set up. It doesn't know this computer yet: log in once, and slate gives it a key.</p>
    {/if}
    <p class="text-xs text-chrome-muted">
      {#if does === "upload"}
        slate logs in over SSH, starts a private git server (Forgejo) in Docker there, uploads everything in this Space and keeps it in sync. An
        empty Space gets the notes the server has by its name. The server needs Docker, and port 2222 reachable from your computers.
      {:else}
        The server you set up from your other computer. slate gives this computer its own key there and fetches the notes.
      {/if}
      Your password is used once and never saved.
    </p>
    <form class="space-y-3" onsubmit={connect}>
      <div class="flex flex-wrap gap-2">
        <!-- svelte-ignore a11y_autofocus -->
        <input class="field w-52" type="text" spellcheck="false" autofocus placeholder="address, e.g. 192.168.1.20" aria-label="Server address" disabled={working} bind:value={address} />
        <input class="field w-32" type="text" spellcheck="false" autocapitalize="off" placeholder="username" aria-label="Server username" disabled={working} bind:value={user} />
        <input class="field w-40" type="password" autocomplete="off" placeholder="password" aria-label="Server password" title="Leave empty to use your SSH key" disabled={working} bind:value={password} />
        {#if does === "get"}
          <input class="field w-32" type="text" spellcheck="false" placeholder="Space" aria-label="Space on the server" title="What the Space is called on the server" disabled={working} bind:value={from} />
        {/if}
      </div>
      {#if does === "upload"}
        <label class="flex items-center gap-2 text-xs">
          <input type="checkbox" disabled={working} bind:checked={openWeb} />
          Let my network open the server's web page (otherwise only the server itself can)
        </label>
      {/if}
      <div class="flex items-center gap-2">
        <button class="btn btn-primary" type="submit" disabled={working || !ready}>{does === "upload" ? "Set up" : "Get it"}</button>
        <button class="btn btn-quiet" type="button" disabled={working} onclick={oncancel}>Cancel</button>
        {#if working}<span role="status" class="text-xs text-chrome-muted">{step}…</span>{/if}
      </div>
    </form>
  {/if}
</div>

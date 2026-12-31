<script lang="ts">
  // The GitHub area, read only: the account gh signed in with, and the tracker the app works on, owner/repo with the
  // Project's page. Each case of the account has its own sentence, written for someone who does not know gh: signed
  // in, not signed in, refused by GitHub, gh missing, gh not confirmed, gh late. Never a token or its kind: the core
  // sends a login and names, and the webview sends nothing.
  import { onMount, tick } from "svelte";

  import type { GithubView } from "../../lib/bindings";
  import ExternalLink from "../../lib/content/ExternalLink.svelte";
  import type { Catalog } from "../../lib/i18n";
  import type { LeversSource } from "../../lib/levers";
  import { setupHref } from "../../lib/route";

  interface Props {
    strings: Catalog;
    source: LeversSource;
    /** The read is in, and drawn. */
    ondrawn?: (() => void) | undefined;
  }

  let { strings, source, ondrawn }: Props = $props();

  let view = $state<GithubView | null>(null);
  let failed = $state<string | null>(null);
  let busy = $state(false);

  async function read(): Promise<void> {
    busy = true;
    try {
      view = await source.github();
      failed = null;
    } catch (error) {
      failed = String(error);
    } finally {
      busy = false;
    }
  }

  onMount(() => {
    void read().then(() => tick()).then(() => ondrawn?.());
  });

  function accountLine(current: GithubView): string {
    switch (current.account) {
      case "signed_in":
        return strings.message("settings-github-signed-in", { login: current.login ?? "" });
      case "late":
        return strings.message("settings-github-late", { seconds: current.wait_s });
      default:
        return strings.message(`settings-github-${current.account.replace("_", "-")}`);
    }
  }
</script>

<section class="setting setting-wide" aria-labelledby="setting-github">
  <div class="setting-label">
    <h2 id="setting-github">{strings.message("settings-area-github")}</h2>
    <p class="note">{strings.message("settings-github-lead")}</p>
  </div>
  <div class="lever-body" data-github={view ? view.account : failed ? "error" : "loading"}>
    {#if failed !== null}
      <p class="warning" role="alert">{strings.message("settings-github-error", { reason: failed })}</p>
    {:else if view === null}
      <p class="note" role="status">{strings.message("settings-github-reading")}</p>
    {:else}
      <h3>{strings.message("settings-github-account")}</h3>
      <p class:warning={view.account !== "signed_in"} data-account={view.account}>{accountLine(view)}</p>
      {#if view.account === "unconfirmed" || view.account === "missing"}
        <p><a href="#/settings/programs">{strings.message("settings-github-programs")}</a></p>
      {/if}
      {#if view.account !== "signed_in"}
        <button type="button" class="btn" disabled={busy} onclick={() => void read()}>{strings.message("settings-github-retry")}</button>
      {/if}
      <h3>{strings.message("settings-github-tracker")}</h3>
      <div data-tracker={view.tracker}>
        {#if view.tracker === "configured" && view.repo}
          <p>{strings.message("settings-github-repo", { repo: view.repo })}</p>
          {#if view.project_url}
            <p class="note">{strings.message("settings-github-project")} <ExternalLink {strings} url={view.project_url} /></p>
          {/if}
        {:else if view.tracker === "unreadable"}
          <p class="warning">{strings.message("settings-github-unreadable", { reason: view.reason ?? "" })}</p>
        {:else}
          <p class="note">{strings.message("settings-github-not-configured")}</p>
          <p><a href={setupHref("finish")}>{strings.message("settings-setup-open")}</a></p>
        {/if}
      </div>
    {/if}
  </div>
</section>

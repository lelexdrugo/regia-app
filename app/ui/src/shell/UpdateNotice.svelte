<script lang="ts">
  // The notice of an update, in the window's bottom-right corner (docs/design/patterns.md, «Notices»): a
  // floating panel that takes no focus and blocks nothing. It stays until the person acts: «Restart to update»
  // installs the release the core downloaded, «Later» dismisses it for this session, and Settings › Updates
  // keeps offering it. The live region is always there, so the notice is announced when it appears.
  import type { Catalog } from "../lib/i18n";
  import type { Updates } from "../lib/updates.svelte";

  interface Props {
    strings: Catalog;
    updates: Updates;
  }

  let { strings, updates }: Props = $props();
</script>

<div class="corner" aria-live="polite">
  {#if updates.noticed}
    <section class="notice-float" aria-labelledby="update-notice-title">
      {#if updates.installFailed}
        <h2 id="update-notice-title" class="notice-title">{strings.message("update-install-failed")}</h2>
        <div class="notice-actions">
          <button type="button" class="btn" onclick={() => updates.dismiss()}>{strings.message("update-close")}</button>
        </div>
      {:else if updates.ready}
        <h2 id="update-notice-title" class="notice-title">{strings.message("update-ready", { version: updates.ready })}</h2>
        <div class="notice-actions">
          <button type="button" class="btn" disabled={updates.installing} onclick={() => updates.install()}>
            {strings.message(updates.installing ? "update-installing" : "update-restart")}
          </button>
          {#if !updates.installing}
            <button type="button" class="btn quiet" onclick={() => updates.dismiss()}>{strings.message("update-later")}</button>
          {/if}
        </div>
      {/if}
    </section>
  {/if}
</div>

<script lang="ts">
  // What the page says of a link that did not open (#820): the address to copy, and why. Nothing while there is nothing to
  // say; `url` is the link's address now, so what was said of another one goes with it.
  import type { Catalog } from "../i18n";
  import type { Press } from "../links.svelte";

  interface Props {
    strings: Catalog;
    press: Press;
    url: string;
  }

  let { strings, press, url }: Props = $props();
  const unopened = $derived(press.unopened?.url === url ? press.unopened : null);
</script>

{#if unopened}
  <span class="link-note" role="alert">
    {#if unopened.kind === "demo"}
      <span>{strings.message("demo-unavailable")}</span>
    {:else}
      <span>{strings.message("content-link-failed", { why: unopened.kind })}</span>
      <span class="mono link-address" data-raw>{unopened.url}</span>
      {#if unopened.kind === "refused"}
        <span class="note">{strings.message("content-link-refused", { reason: unopened.reason })}</span>
      {:else}
        <span class="note" data-raw>{unopened.reason}</span>
      {/if}
    {/if}
  </span>
{/if}

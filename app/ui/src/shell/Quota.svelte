<script module lang="ts">
  export interface Quota {
    service: string;
    /** Percent of the window used, 0 to 100. */
    used: number;
    /** The policy's threshold of automatic work (#482), read on Claude's window: none when another service is the
     * principal, and then the meter does not turn. */
    threshold: number | null;
  }
</script>

<script lang="ts">
  // The principal service's quota in the 5-hour window, at the foot of the sidebar: what is used and what is left,
  // both in words (#439/D29 found "claude 6 %" ambiguous, and what is left had to be worked out by hand), and a
  // meter that turns at the policy's threshold, where nothing starts automatically any more.
  import type { Catalog } from "../lib/i18n";

  interface Props {
    strings: Catalog;
    quota: Quota;
  }

  let { strings, quota }: Props = $props();

  let used = $derived(Math.min(100, Math.max(0, Math.round(quota.used))));
  let mark = $derived(quota.threshold ?? 100);
</script>

<div class="quota">
  <meter
    min="0"
    max="100"
    low={mark}
    high={mark}
    optimum="0"
    value={used}
    aria-label={strings.message("nav-quota-title")}
  ></meter>
  <p class="quota-text">
    <span data-raw>{quota.service}</span>
    {strings.message("nav-quota-used-left", { used, left: 100 - used })}
  </p>
</div>

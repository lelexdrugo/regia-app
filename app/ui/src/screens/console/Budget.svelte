<script lang="ts">
  // The quota (N11): each service's windows as what is left and when it resets. A service whose probes the owner
  // refused says «not measured», and why, never a missing number; one the probe could not read says so, with the
  // probe's reason as text of its own.
  import type { BudgetView, WindowView } from "../../lib/bindings";
  import { moment } from "../../lib/brief";
  import { duration, left, windowName } from "../../lib/console";
  import type { Catalog } from "../../lib/i18n";

  interface Props {
    strings: Catalog;
    budget: BudgetView;
  }

  let { strings, budget }: Props = $props();

  /** Above this much of the 5-hour window used, nothing starts by itself (the budget's policy). */
  const THRESHOLD = 75;

  function reset(window: WindowView): string {
    const when = window.reset ? (moment(window.reset, strings) ?? window.reset) : "";
    return strings.message("console-budget-reset-in", { when, in: duration(window.reset_in_s ?? 0, strings) });
  }
</script>

{#if budget.error}
  <p class="note warning">{strings.message("console-budget-error")} <span data-raw>{budget.error}</span></p>
{:else if !budget.read}
  <p class="note">{strings.message("console-budget-reading")}</p>
{:else}
  <ul class="mini console-budget">
    {#each budget.providers as provider, p (provider.provider)}
      <li data-provider={provider.provider} data-usage={provider.status}>
        <span class="mini-head">
          <span class="project" id="console-provider-{p}" data-raw>{provider.provider}</span>
          {#if provider.plan}<span class="faint">{strings.message("console-budget-plan", { plan: provider.plan })}</span>{/if}
          {#if provider.status === "probe_off"}
            <span class="pill neutral">{strings.message("console-budget-not-measured")}</span>
          {/if}
        </span>
        {#if provider.status === "probe_off"}
          <span class="mini-detail">{strings.message("console-budget-probe-off")}</span>
        {:else if provider.windows.length === 0}
          <span class="mini-detail">
            {strings.message("console-budget-unknown")}
            {#if provider.reason}<span data-raw>{provider.reason}</span>{/if}
          </span>
        {/if}
        {#each provider.windows as window, w (window.name)}
          {@const name = windowName(window, strings)}
          {@const rest = left(window)}
          <span class="console-window" data-window={window.name} data-state={window.state}>
            <span class="console-window-name" id="console-window-{p}-{w}">
              {#if name.raw}<span class="mono" data-raw>{name.raw}</span>{:else}{name.text}{/if}
            </span>
            {#if rest !== null && window.state !== "unknown"}
              <meter min="0" max="100" low={100 - THRESHOLD} high={100 - THRESHOLD} optimum="100" value={rest} aria-labelledby="console-provider-{p} console-window-{p}-{w}"></meter>
              <span>
                {strings.message("console-budget-left", { left: rest })} ·
                {window.state === "open" ? reset(window) : strings.message("console-budget-not-open")}
              </span>
            {:else}
              <span>
                {strings.message("console-budget-unknown")}
                {#if window.reason}<span data-raw>{window.reason}</span>{/if}
              </span>
            {/if}
          </span>
        {/each}
      </li>
    {/each}
  </ul>
  <p class="note">{strings.message("console-policy", { pct: THRESHOLD })}</p>
{/if}

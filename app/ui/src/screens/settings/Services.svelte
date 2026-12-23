<script lang="ts">
  // The agents' services: the principal, chosen among the enabled services, a group of radio buttons;
  // beside it what changes before it changes: who does what now and with the service chosen, the review's
  // fallback, its quota and the threshold of automatic work. The change itself asks the system's confirmation, with
  // the core's own summary: this screen only proposes it.
  import { onMount, tick } from "svelte";

  import type { JobsView, LeversView, Service, Settings, SettingsChange } from "../../lib/bindings";
  import type { Catalog } from "../../lib/i18n";
  import { type LeversSource, usedOf } from "../../lib/levers";

  interface Props {
    strings: Catalog;
    source: LeversSource;
    save: (change: SettingsChange) => Promise<Settings>;
    /** The principal changed: the sidebar's quota reads again. */
    onchanged?: (() => void) | undefined;
    /** The read is in, and drawn. */
    ondrawn?: (() => void) | undefined;
  }

  let { strings, source, save, onchanged, ondrawn }: Props = $props();

  let view = $state<LeversView | null>(null);
  let failed = $state<string | null>(null);
  let pending = $state<Service | null>(null);
  let status: { kind: "idle" | "saving" | "saved" | "failed"; text: string } = $state({ kind: "idle", text: "" });

  async function read(): Promise<void> {
    try {
      view = await source.read();
      failed = null;
    } catch (error) {
      failed = String(error);
    }
  }

  onMount(() => {
    void read().then(() => tick()).then(() => ondrawn?.());
  });

  let principal = $derived(view?.services.principal ?? null);
  let after = $derived(view && pending ? (view.services.candidates.find((c) => c.service === pending)?.jobs ?? null) : null);

  function usage(service: Service): string {
    if (!view) return "";
    if (!view.consent) return strings.message("settings-services-usage-off");
    const used = usedOf(view, service);
    return used === null ? strings.message("settings-services-usage-unknown") : strings.message("settings-services-usage", { used: Math.round(used) });
  }

  function fallback(jobs: JobsView): { service: string; text: string } {
    if (jobs.review_fallback === null) return { service: "", text: "" };
    return {
      service: jobs.review_fallback,
      text: strings.message("settings-jobs-fallback-after", { service: jobs.review_fallback, minutes: jobs.review_deadline_minutes ?? 0 }),
    };
  }

  const ROWS: { key: string; pick: (jobs: JobsView) => string }[] = [
    { key: "settings-jobs-orchestrator", pick: (jobs) => jobs.orchestrator },
    { key: "settings-jobs-writing", pick: (jobs) => jobs.writing },
    { key: "settings-jobs-code", pick: (jobs) => jobs.code },
    { key: "settings-jobs-review", pick: (jobs) => jobs.review },
  ];

  async function apply(): Promise<void> {
    if (!pending) return;
    const chosen = pending;
    status = { kind: "saving", text: "" };
    try {
      await save({ principal: chosen });
      status = { kind: "saved", text: strings.message("settings-services-changed", { service: chosen }) };
      pending = null;
      await read();
      onchanged?.();
    } catch (error) {
      status = { kind: "failed", text: strings.message("settings-save-failed", { reason: String(error) }) };
    }
  }
</script>

<section class="setting" aria-labelledby="setting-principal">
  <div class="setting-label">
    <h2 id="setting-principal">{strings.message("settings-services-legend")}</h2>
    <p class="note">{strings.message("settings-services-lead")}</p>
  </div>
  <div class="lever-body" data-levers={view ? "read" : failed ? "error" : "loading"}>
    {#if failed !== null}
      <p class="warning" role="alert">{strings.message("settings-budget-error", { reason: failed })}</p>
    {:else if view === null}
      <p class="note">{strings.message("settings-loading")}</p>
    {:else}
      {#if view.services.error}
        <p class="warning" role="alert">{strings.message("settings-services-error", { reason: view.services.error })}</p>
      {/if}
      <div class="choices services" role="radiogroup" aria-labelledby="setting-principal">
        {#each view.services.services as row (row.service)}
          <div class="service-row">
            <label class="choice">
              <input
                type="radio"
                name="principal"
                value={row.service}
                checked={(pending ?? principal) === row.service}
                disabled={!row.enabled || view.services.error !== null || status.kind === "saving"}
                aria-describedby="service-{row.service}-facts"
                onchange={() => (pending = row.service === principal ? null : row.service)}
              />
              <span data-raw>{row.service}</span>
            </label>
            <span class="service-facts" id="service-{row.service}-facts">
              {#if row.service === principal && view.services.error === null}
                <span class="pill accent">{strings.message("settings-services-principal")}</span>
              {/if}
              {#if !row.enabled && view.services.error === null}
                <span class="pill neutral">{strings.message("settings-services-disabled")}</span>
              {/if}
              <span class="note">{usage(row.service)}</span>
            </span>
          </div>
        {/each}
      </div>
      {#if view.services.error === null}
        <p class="note">{strings.message("settings-services-enabled-help")}</p>
      {/if}
      {#if !view.consent}
        <p class="note">{strings.message("settings-services-probes-off")}</p>
      {/if}
    {/if}
  </div>
</section>
{#if view?.services.jobs}
  {@const now = view.services.jobs}
  <section class="setting" aria-labelledby="setting-produces">
    <div class="setting-label">
      <h2 id="setting-produces">{strings.message("settings-services-produces")}</h2>
      <p class="note">{strings.message("settings-services-running")}</p>
    </div>
    <div class="lever-body">
      <table class="jobs">
        <thead>
          <tr>
            <th scope="col">{strings.message("settings-jobs")}</th>
            <th scope="col">{strings.message("settings-jobs-now")}</th>
            {#if after && pending}
              <th scope="col">{strings.message("settings-jobs-after", { service: pending })}</th>
            {/if}
          </tr>
        </thead>
        <tbody>
          {#each ROWS as row (row.key)}
            <tr>
              <th scope="row">{strings.message(row.key)}</th>
              <td data-raw>{row.pick(now)}</td>
              {#if after}
                <td data-raw class:changed={row.pick(after) !== row.pick(now)}>{row.pick(after)}</td>
              {/if}
            </tr>
          {/each}
          <tr>
            <th scope="row">{strings.message("settings-jobs-fallback")}</th>
            <td>{now.review_degraded ? strings.message("settings-jobs-degraded", { service: now.review }) : fallback(now).text}</td>
            {#if after}
              <td class:changed={after.review_fallback !== now.review_fallback}>
                {after.review_degraded ? strings.message("settings-jobs-degraded", { service: after.review }) : fallback(after).text}
              </td>
            {/if}
          </tr>
        </tbody>
      </table>
      {#if pending && view}
        {@const used = view.consent ? usedOf(view, pending) : null}
        {#if used !== null}
          <p>{strings.message("settings-services-quota-line", { service: pending, pct: Math.round(used) })}</p>
        {/if}
      {/if}
      {#if view.policy}
        <p>{strings.message("settings-services-threshold", { pct: view.policy.automatic_max_pct })}</p>
      {/if}
      {#if pending}
        <p class="note">{strings.message("settings-services-confirm-note")}</p>
        <div class="choices">
          <button type="button" class="btn" disabled={status.kind === "saving"} onclick={apply}>
            {strings.message("settings-services-apply", { service: pending })}
          </button>
        </div>
      {/if}
      <p class="note" role="status">
        {#if status.kind === "saved"}
          {status.text}
        {:else if status.kind === "failed"}
          <span class="warning">{status.text}</span>
        {/if}
      </p>
    </div>
  </section>
{/if}

<script lang="ts">
  // The budget's levers (R01): the thresholds and the switches of the budget policy on this machine, saved only
  // when asked, for a while or with no expiry, into the local override that the CLI's `policy set` writes; and back to
  // the base values with one button. Above, what is in use now, where it comes from, and the quota it is read on.
  import { onMount, tick } from "svelte";

  import type { BudgetChange, LeversView, PolicyView } from "../../lib/bindings";
  import { moment } from "../../lib/brief";
  import type { Catalog } from "../../lib/i18n";
  import { type LeversSource, usedOf } from "../../lib/levers";

  interface Props {
    strings: Catalog;
    source: LeversSource;
    /** The policy changed: the sidebar's quota reads again, for its threshold. */
    onchanged?: (() => void) | undefined;
    /** The read is in, and drawn. */
    ondrawn?: (() => void) | undefined;
  }

  let { strings, source, onchanged, ondrawn }: Props = $props();

  type Choice = "keep" | "never" | "12h" | "1d" | "3d" | "7d";
  const CHOICES: Choice[] = ["keep", "never", "12h", "1d", "3d", "7d"];
  /** The choices that set a new end, from now. */
  const DURATIONS: Choice[] = ["12h", "1d", "3d", "7d"];

  let view = $state<LeversView | null>(null);
  let failed = $state<string | null>(null);
  let busy = $state(false);
  let status: { kind: "idle" | "saved" | "failed"; text: string } = $state({ kind: "idle", text: "" });
  let form = $state({
    automatic: 0,
    backfillOn: false,
    backfill: 0,
    caps: false,
    open: 0,
    week: 0,
    expiry: "never" as Choice,
    note: "",
  });

  let policy = $derived(view?.policy ?? null);
  let timed = $derived(policy?.local?.state === "active" && policy.local.until !== null);
  /** An override that holds now, with values: a new end alone keeps them, and its note. */
  let inUse = $derived(policy?.local?.state === "active" && policy.local.levers.length > 0);

  function fill(next: PolicyView): void {
    form = {
      automatic: next.automatic_max_pct,
      backfillOn: next.backfill,
      backfill: next.backfill_max_pct,
      caps: next.proposal_caps,
      open: next.open_per_project,
      week: next.new_per_week,
      expiry: next.local?.state === "active" && next.local.until !== null ? "keep" : "never",
      note: next.local?.state === "active" ? (next.local.note ?? "") : "",
    };
  }

  async function read(): Promise<void> {
    try {
      view = await source.read();
      failed = null;
      if (view.policy) fill(view.policy);
    } catch (error) {
      failed = String(error);
    }
  }

  onMount(() => {
    void read().then(() => tick()).then(() => ondrawn?.());
  });

  const pct = (value: number) => Number.isFinite(value) && value > 0 && value <= 100;
  const count = (value: number) => Number.isInteger(value) && value >= 1;

  /** Only what differs from the policy in use. */
  function change(current: PolicyView): BudgetChange {
    const out: BudgetChange = {};
    if (form.automatic !== current.automatic_max_pct) out.automatic_max_pct = form.automatic;
    if (form.backfillOn !== current.backfill) out.backfill = form.backfillOn;
    if (form.backfillOn && (form.backfill !== current.backfill_max_pct || !current.backfill)) out.backfill_max_pct = form.backfill;
    if (form.caps !== current.proposal_caps) out.proposal_caps = form.caps;
    if (form.caps && form.open !== current.open_per_project) out.open_per_project = form.open;
    if (form.caps && form.week !== current.new_per_week) out.new_per_week = form.week;
    return out;
  }

  let pending = $derived(policy ? change(policy) : {});
  let valid = $derived(pct(form.automatic) && (!form.backfillOn || pct(form.backfill)) && (!form.caps || (count(form.open) && count(form.week))));
  let savable = $derived(
    policy !== null && valid && (Object.keys(pending).length > 0 || (form.expiry === "never" && timed) || (inUse && DURATIONS.includes(form.expiry))),
  );

  async function save(): Promise<void> {
    if (!policy) return;
    const request: BudgetChange = { ...pending };
    if (form.expiry === "never") {
      request.expiry = "never";
    } else if (form.expiry !== "keep") {
      request.expiry = "until";
      request.until = form.expiry;
    }
    if (form.note.trim() !== "") request.note = form.note.trim();
    await run(request);
  }

  async function run(request: BudgetChange): Promise<void> {
    busy = true;
    try {
      const next = await source.setBudget(request);
      if (view) view = { ...view, policy: next };
      fill(next);
      status = { kind: "saved", text: strings.message("settings-saved") };
      onchanged?.();
    } catch (error) {
      status = { kind: "failed", text: strings.message("settings-budget-failed", { reason: String(error) }) };
    } finally {
      busy = false;
    }
  }

  function overrideLine(current: PolicyView): string {
    const local = current.local;
    if (!local) return strings.message("settings-budget-override-none");
    switch (local.state) {
      case "active":
        return local.until
          ? strings.message("settings-budget-override-until", { until: moment(local.until, strings) ?? local.until })
          : strings.message("settings-budget-override-unbounded");
      case "expired":
        return strings.message("settings-budget-override-expired");
      case "ignored":
        return strings.message("settings-budget-override-ignored", { reason: local.reason ?? "" });
      case "unreadable":
        return strings.message("settings-budget-override-unreadable", { reason: local.reason ?? "" });
    }
  }
</script>

<section class="setting" aria-labelledby="setting-budget-now">
  <div class="setting-label">
    <h2 id="setting-budget-now">{strings.message("settings-area-budget")}</h2>
    <p class="note">{strings.message("settings-budget-lead")}</p>
  </div>
  <div class="lever-body" data-levers={view ? "read" : failed ? "error" : "loading"}>
    {#if failed !== null}
      <p class="warning" role="alert">{strings.message("settings-budget-error", { reason: failed })}</p>
    {:else if view === null}
      <p class="note">{strings.message("settings-loading")}</p>
    {:else if policy === null}
      <p class="warning" role="alert">{strings.message("settings-budget-error", { reason: view.policy_error ?? "" })}</p>
    {:else}
      <p>
        {#if policy.reason}
          {strings.message("settings-budget-file-unreadable", { reason: policy.reason })}
        {:else}
          {strings.message(policy.source === "file" || policy.source === "file_local" ? "settings-budget-source-file" : "settings-budget-source-default")}
        {/if}
      </p>
      <p>{overrideLine(policy)}</p>
      {#if policy.local?.state === "active" && policy.local.note}
        <p class="note">{strings.message("settings-budget-override-note", { note: policy.local.note })}</p>
      {/if}
      {#if policy.drain}
        <p class="note">{strings.message("settings-budget-drain")}</p>
      {/if}
      {#if !view.consent}
        <p class="note">{strings.message("settings-services-probes-off")}</p>
      {:else if usedOf(view, "claude") === null}
        <p class="note">{strings.message("settings-budget-quota-unread")}</p>
      {:else}
        {@const used = Math.round(usedOf(view, "claude") ?? 0)}
        <p>{strings.message("settings-budget-quota", { service: "claude", used, left: 100 - used })}</p>
      {/if}
    {/if}
  </div>
</section>
{#if policy}
  <section class="setting" aria-labelledby="setting-budget-automatic">
    <div class="setting-label">
      <h2 id="setting-budget-automatic">{strings.message("settings-budget-automatic")}</h2>
      <p class="note" id="budget-automatic-help">{strings.message("settings-budget-automatic-help")}</p>
    </div>
    <div class="choices">
      <label class="choice">
        <input class="lever-number" type="number" min="1" max="100" step="any" bind:value={form.automatic} aria-labelledby="setting-budget-automatic" aria-describedby="budget-automatic-help" aria-invalid={!pct(form.automatic)} />
        <span aria-hidden="true">%</span>
      </label>
    </div>
  </section>
  <section class="setting" aria-labelledby="setting-budget-backfill">
    <div class="setting-label">
      <h2 id="setting-budget-backfill">{strings.message("settings-budget-backfill")}</h2>
      <p class="note" id="budget-backfill-help">{strings.message("settings-budget-backfill-help")}</p>
    </div>
    <div class="choices">
      <label class="choice">
        <input type="checkbox" name="backfill" bind:checked={form.backfillOn} />
        <span>{strings.message("settings-budget-backfill-on")}</span>
      </label>
      <label class="choice">
        <input class="lever-number" type="number" min="1" max="100" step="any" bind:value={form.backfill} disabled={!form.backfillOn} aria-labelledby="setting-budget-backfill" aria-describedby="budget-backfill-help" aria-invalid={form.backfillOn && !pct(form.backfill)} />
        <span aria-hidden="true">%</span>
      </label>
    </div>
  </section>
  <section class="setting" aria-labelledby="setting-budget-caps">
    <div class="setting-label">
      <h2 id="setting-budget-caps">{strings.message("settings-budget-caps-on")}</h2>
    </div>
    <div class="choices">
      <label class="choice">
        <input type="checkbox" name="caps" bind:checked={form.caps} aria-labelledby="setting-budget-caps" />
      </label>
      <label class="choice">
        <span>{strings.message("settings-budget-open")}</span>
        <input class="lever-number" type="number" min="1" step="1" bind:value={form.open} disabled={!form.caps} aria-invalid={form.caps && !count(form.open)} />
      </label>
      <label class="choice">
        <span>{strings.message("settings-budget-new")}</span>
        <input class="lever-number" type="number" min="1" step="1" bind:value={form.week} disabled={!form.caps} aria-invalid={form.caps && !count(form.week)} />
      </label>
    </div>
  </section>
  <section class="setting" aria-labelledby="setting-budget-expiry">
    <div class="setting-label">
      <h2 id="setting-budget-expiry">{strings.message("settings-budget-expiry")}</h2>
    </div>
    <div class="choices" role="radiogroup" aria-labelledby="setting-budget-expiry">
      {#each CHOICES as choice (choice)}
        {#if choice !== "keep" || timed}
          <label class="choice">
            <input type="radio" name="budget-expiry" value={choice} bind:group={form.expiry} />
            <span>{strings.message(`settings-budget-expiry-${choice}`)}</span>
          </label>
        {/if}
      {/each}
    </div>
  </section>
  <section class="setting" aria-labelledby="setting-budget-note">
    <div class="setting-label">
      <h2 id="setting-budget-note">{strings.message("settings-budget-note")}</h2>
      <p class="note" id="budget-note-help">{strings.message("settings-budget-note-help")}</p>
    </div>
    <div class="choices">
      <input class="lever-text" type="text" maxlength="1024" bind:value={form.note} aria-labelledby="setting-budget-note" aria-describedby="budget-note-help" />
    </div>
  </section>
  <div class="choices lever-actions">
    <button type="button" class="btn" disabled={!savable || busy} onclick={save}>{strings.message("settings-budget-save")}</button>
    {#if policy.local}
      <button type="button" class="btn quiet" disabled={busy} onclick={() => run({ reset: true })}>{strings.message("settings-budget-reset")}</button>
    {/if}
  </div>
  <p class="note" role="status">
    {#if status.kind === "saved"}
      {status.text}
    {:else if status.kind === "failed"}
      <span class="warning">{status.text}</span>
    {/if}
  </p>
{/if}

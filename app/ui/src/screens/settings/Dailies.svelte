<script lang="ts">
  // The dailies' chat: when the controller opens it by itself (the hour, the days, the switch of its configuration),
  // saved only with its button, and the button that opens it now. The button says beforehand what it would do: it
  // opens nothing over a chat still open, and nothing without the host on this machine.
  import { onMount, tick } from "svelte";

  import type { DailiesFileView, DailiesStart, DailiesView } from "../../lib/bindings";
  import { moment } from "../../lib/brief";
  import type { Catalog } from "../../lib/i18n";
  import type { LeversSource } from "../../lib/levers";

  interface Props {
    strings: Catalog;
    source: LeversSource;
    /** The read is in, and drawn. */
    ondrawn?: (() => void) | undefined;
  }

  let { strings, source, ondrawn }: Props = $props();

  const DAYS = [0, 1, 2, 3, 4, 5, 6];
  let view = $state<DailiesView | null>(null);
  /** Whether the configuration's file is committed: its own read, after the form's. */
  let file = $state<DailiesFileView | null>(null);
  let failed = $state<string | null>(null);
  let time = $state("09:00");
  let days = $state<number[]>([]);
  let active = $state(true);
  let busy = $state(false);
  let saved: { kind: "idle" | "saved" | "failed"; text: string } = $state({ kind: "idle", text: "" });
  let started: { kind: "idle" | "done" | "failed"; text: string } = $state({ kind: "idle", text: "" });

  const pad = (value: number) => String(value).padStart(2, "0");
  /** An instant of the core, in UTC, as this computer's time in the app's language; as written if it is not one. */
  const local = (instant: string) => moment(instant, strings) ?? instant;

  function take(read: DailiesView): void {
    view = read;
    time = `${pad(read.hour ?? 9)}:${pad(read.minute ?? 0)}`;
    days = [...read.days];
    active = read.active ?? true;
  }

  /** The file's state, read again; a read that fails says nothing of the file. */
  async function readFile(): Promise<void> {
    file = await source.dailiesFile().catch(() => null);
  }

  onMount(() => {
    // The form first, then git: the form never waits on it. Drawn once both are in.
    source
      .dailies()
      .then(take)
      .catch((error: unknown) => (failed = String(error)))
      .then(() => tick())
      .then(() => readFile())
      .finally(() => void tick().then(() => ondrawn?.()));
  });

  function asked(): { hour: number; minute: number } | null {
    const match = /^(\d{2}):(\d{2})$/.exec(time);
    if (!match) return null;
    const hour = Number(match[1]);
    const minute = Number(match[2]);
    return hour <= 23 && minute <= 59 ? { hour, minute } : null;
  }

  function changed(read: DailiesView): boolean {
    const at = asked();
    const same = (a: number[], b: number[]) => a.length === b.length && a.every((day) => b.includes(day));
    return !at || at.hour !== read.hour || at.minute !== read.minute || active !== read.active || !same(days, read.days);
  }

  function toggle(day: number, on: boolean): void {
    days = on ? [...days.filter((each) => each !== day), day].sort() : days.filter((each) => each !== day);
  }

  async function save(): Promise<void> {
    const at = asked();
    if (!at) return;
    busy = true;
    try {
      take(await source.setDailies({ hour: at.hour, minute: at.minute, days: [...days].sort(), active }));
      saved = { kind: "saved", text: strings.message("settings-dailies-saved") };
      await readFile();
    } catch (error) {
      saved = { kind: "failed", text: strings.message("settings-dailies-save-failed", { reason: String(error) }) };
    } finally {
      busy = false;
    }
  }

  function said(outcome: DailiesStart): { kind: "done" | "failed"; text: string } {
    switch (outcome.outcome) {
      case "launched":
        return { kind: "done", text: strings.message("settings-dailies-launched") };
      case "held_by_previous":
        return { kind: "failed", text: strings.message("settings-dailies-held", { launched: local(outcome.launched_at), file: outcome.closing_file }) };
      case "unavailable":
        return { kind: "failed", text: strings.message("settings-dailies-unavailable", { reason: outcome.reason }) };
      case "launch_failed":
        return { kind: "failed", text: strings.message("settings-dailies-launch-failed", { reason: outcome.reason }) };
    }
  }

  async function start(): Promise<void> {
    busy = true;
    try {
      started = said(await source.startDailies());
      take(await source.dailies());
    } catch (error) {
      started = { kind: "failed", text: strings.message("settings-dailies-start-failed", { reason: String(error) }) };
    } finally {
      busy = false;
    }
  }
</script>

<section class="setting setting-wide" aria-labelledby="setting-dailies">
  <div class="setting-label">
    <h2 id="setting-dailies">{strings.message("settings-area-dailies")}</h2>
    <p class="note">{strings.message("settings-dailies-lead")}</p>
  </div>
  <div class="lever-body" data-dailies={view ? view.configured : failed ? "error" : "loading"}>
    {#if failed !== null}
      <p class="warning" role="alert">{strings.message("settings-dailies-error", { reason: failed })}</p>
    {:else if view === null}
      <p class="note">{strings.message("settings-loading")}</p>
    {:else}
      {#if view.configured === "schedule"}
        <div class="choices">
          <label class="choice">
            <input type="checkbox" name="dailies-active" bind:checked={active} />
            <span>{strings.message("settings-dailies-active")}</span>
          </label>
        </div>
        <label class="choice">
          <span>{strings.message("settings-dailies-hour")}</span>
          <input class="lever-number" type="time" name="dailies-hour" step="60" bind:value={time} aria-invalid={asked() === null} />
        </label>
        <fieldset class="choices">
          <legend>{strings.message("settings-dailies-days")}</legend>
          {#each DAYS as day (day)}
            <label class="choice">
              <input
                type="checkbox"
                name="dailies-day"
                value={day}
                checked={days.includes(day)}
                onchange={(event) => toggle(day, event.currentTarget.checked)}
              />
              <span>{strings.message(`settings-dailies-day-${day}`)}</span>
            </label>
          {/each}
        </fieldset>
        <p class="note">{strings.message("settings-dailies-next-round")}</p>
        <button type="button" class="btn" disabled={busy || days.length === 0 || asked() === null || !changed(view)} onclick={save}>
          {strings.message("settings-dailies-save")}
        </button>
        <p class="note" role="status">
          {#if saved.kind === "saved"}
            {saved.text}
          {:else if saved.kind === "failed"}
            <span class="warning">{saved.text}</span>
          {/if}
        </p>
        {#if file?.state === "uncommitted" && file.file}
          <p class="warning" data-file="uncommitted">{strings.message("settings-dailies-uncommitted", { file: file.file })}</p>
        {/if}
      {:else}
        <p class="note">
          {strings.message(`settings-dailies-${view.configured.replace("_", "-")}`, { reason: view.reason ?? "" })}
        </p>
      {/if}
      <h3>{strings.message("settings-dailies-now")}</h3>
      {#if !view.host}
        <p class="note">{strings.message("settings-dailies-no-host")}</p>
      {:else if view.open}
        <p class="warning">{strings.message("settings-dailies-open", { launched: local(view.last_launched ?? ""), file: view.closing_file ?? "" })}</p>
      {/if}
      <button type="button" class="btn" disabled={busy || !view.host || view.open} onclick={start}>
        {strings.message("settings-dailies-start")}
      </button>
      <p class="note" role="status">
        {#if started.kind === "done"}
          {started.text}
        {:else if started.kind === "failed"}
          <span class="warning">{started.text}</span>
        {/if}
      </p>
    {/if}
  </div>
</section>

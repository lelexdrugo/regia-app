<script lang="ts">
  // The programs the app starts: each one with the path the core resolved, its state and its last refused start. The
  // button asks the system's question again for every program to confirm; the webview sends the click and nothing
  // else, never a path or a program.
  import { onMount, tick } from "svelte";

  import type { ProgramView, ProgramsView } from "../../lib/bindings";
  import { moment } from "../../lib/brief";
  import type { Catalog } from "../../lib/i18n";
  import type { LeversSource } from "../../lib/levers";

  interface Props {
    strings: Catalog;
    source: LeversSource;
    /** The read is in, and drawn. */
    ondrawn?: (() => void) | undefined;
    /** Each read of the programs, for a screen that depends on them (the setup's tools, #483). */
    onview?: ((view: ProgramsView) => void) | undefined;
  }

  let { strings, source, ondrawn, onview }: Props = $props();

  let view = $state<ProgramsView | null>(null);
  let failed = $state<string | null>(null);
  let busy = $state(false);
  let answered: { kind: "idle" | "done" | "failed"; text: string } = $state({ kind: "idle", text: "" });

  const pending = $derived(view?.programs.some((row) => row.state === "to_confirm") ?? false);

  onMount(() => {
    source
      .programs()
      .then((read) => {
        view = read;
        onview?.(read);
      })
      .catch((error: unknown) => (failed = String(error)))
      .finally(() => void tick().then(() => ondrawn?.()));
  });

  function stateOf(row: ProgramView): string {
    return strings.message(`settings-programs-${row.state.replace("_", "-")}`);
  }

  function changeOf(row: ProgramView): string {
    switch (row.change) {
      case "new":
        return strings.message("settings-programs-change-new");
      case "moved":
        return strings.message("settings-programs-change-moved", { from: row.from ?? "" });
      case "replaced":
        return strings.message("settings-programs-change-replaced");
      default:
        return "";
    }
  }

  /** When a start was refused, in this computer's time and the app's language: the core gives it in UTC. */
  function hourOf(instant: string): string {
    return moment(instant, strings) ?? instant;
  }

  async function confirm(): Promise<void> {
    busy = true;
    try {
      const answer = await source.confirmPrograms();
      view = answer.programs;
      onview?.(answer.programs);
      answered =
        answer.outcome === "declined"
          ? { kind: "failed", text: strings.message("settings-programs-declined") }
          : { kind: "done", text: strings.message("settings-programs-nothing") };
    } catch (error) {
      answered = { kind: "failed", text: strings.message("settings-programs-error", { reason: String(error) }) };
    } finally {
      busy = false;
    }
  }
</script>

<section class="setting setting-wide" aria-labelledby="setting-programs">
  <div class="setting-label">
    <h2 id="setting-programs">{strings.message("settings-area-programs")}</h2>
    <p class="note">{strings.message("settings-programs-lead")}</p>
  </div>
  <div class="lever-body" data-programs={view ? (pending ? "to-confirm" : "confirmed") : failed ? "error" : "loading"}>
    {#if failed !== null}
      <p class="warning" role="alert">{strings.message("settings-programs-error", { reason: failed })}</p>
    {:else if view === null}
      <p class="note">{strings.message("settings-loading")}</p>
    {:else}
      {#if view.unreadable}
        <p class="warning">{strings.message("settings-programs-unreadable")}</p>
      {/if}
      <table class="levers">
        <thead>
          <tr>
            <th scope="col">{strings.message("settings-programs-name")}</th>
            <th scope="col">{strings.message("settings-programs-path")}</th>
            <th scope="col">{strings.message("settings-programs-state")}</th>
          </tr>
        </thead>
        <tbody>
          {#each view.programs as row (row.name)}
            <tr data-program={row.state}>
              <th scope="row" data-raw>{row.name}</th>
              <td data-raw>{row.path ?? row.missing ?? ""}</td>
              <td>
                {stateOf(row)}
                {#if row.change}
                  <span class="note" data-raw={row.change === "moved" ? "" : undefined}>{changeOf(row)}</span>
                {/if}
                {#if row.refused_at}
                  <span class="warning">{strings.message("settings-programs-refused", { time: hourOf(row.refused_at) })}</span>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
      <p class="note">{strings.message(pending ? "settings-programs-confirm-help" : "settings-programs-nothing")}</p>
      <button type="button" class="btn" disabled={busy || !pending} onclick={confirm}>
        {strings.message("settings-programs-confirm")}
      </button>
      <p class="note" role="status">
        {#if answered.kind === "done"}
          {answered.text}
        {:else if answered.kind === "failed"}
          <span class="warning">{answered.text}</span>
        {/if}
      </p>
    {/if}
  </div>
</section>

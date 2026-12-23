<script lang="ts">
  // Each project's levers (#482, R01): wip and priority, from the registry of its Objective, in a table. A row saves
  // only when asked, with its own button: each save rewrites the registry and comments on the Objective, as
  // `project set` does, so a number field never saves by itself.
  import { onMount, tick } from "svelte";

  import type { ProjectLeversView } from "../../lib/bindings";
  import type { Catalog } from "../../lib/i18n";
  import type { LeversSource } from "../../lib/levers";

  interface Props {
    strings: Catalog;
    source: LeversSource;
    /** The read is in, and drawn. */
    ondrawn?: (() => void) | undefined;
  }

  let { strings, source, ondrawn }: Props = $props();

  interface Row {
    read: ProjectLeversView;
    wip: number | null;
    priority: number | null;
  }

  let rows = $state<Row[] | null>(null);
  let failed = $state<string | null>(null);
  let busy = $state<string | null>(null);
  let status: { kind: "idle" | "saved" | "failed"; text: string } = $state({ kind: "idle", text: "" });

  onMount(() => {
    source
      .projects()
      .then((read) => (rows = read.map((levers) => ({ read: levers, wip: levers.wip, priority: levers.priority }))))
      .catch((error: unknown) => (failed = String(error)))
      .finally(() => void tick().then(() => ondrawn?.()));
  });

  const whole = (value: number | null): value is number => value !== null && Number.isInteger(value);
  const wipFits = (value: number | null) => whole(value) && value >= 1 && value <= 10;
  const priorityFits = (value: number | null) => whole(value) && value >= 1;

  function changed(row: Row): boolean {
    return row.wip !== row.read.wip || row.priority !== row.read.priority;
  }

  function fits(row: Row): boolean {
    return (row.wip === row.read.wip || wipFits(row.wip)) && (row.priority === row.read.priority || priorityFits(row.priority));
  }

  async function saveRow(row: Row): Promise<void> {
    busy = row.read.project;
    try {
      const set = await source.setProject(
        row.read.project,
        row.wip !== row.read.wip ? row.wip : null,
        row.priority !== row.read.priority ? row.priority : null,
      );
      row.read = set.levers;
      row.wip = set.levers.wip;
      row.priority = set.levers.priority;
      status = set.warning
        ? { kind: "failed", text: strings.message("settings-projects-warning", { reason: set.warning }) }
        : set.written
          ? { kind: "saved", text: strings.message("settings-projects-saved", { changes: set.changed.join(", ") }) }
          : { kind: "saved", text: strings.message("settings-projects-unchanged") };
    } catch (error) {
      status = { kind: "failed", text: strings.message("settings-projects-failed", { reason: String(error) }) };
    } finally {
      busy = null;
    }
  }
</script>

<section class="setting setting-wide" aria-labelledby="setting-project-levers">
  <div class="setting-label">
    <h2 id="setting-project-levers">{strings.message("settings-area-projects")}</h2>
    <p class="note">{strings.message("settings-projects-lead")}</p>
  </div>
  <div class="lever-body" data-levers={rows ? "read" : failed ? "error" : "loading"}>
    {#if failed !== null}
      <p class="warning" role="alert">{strings.message("settings-projects-error", { reason: failed })}</p>
    {:else if rows === null}
      <p class="note">{strings.message("settings-loading")}</p>
    {:else if rows.length === 0}
      <p class="note">{strings.message("settings-projects-empty")}</p>
    {:else}
      <table class="levers">
        <thead>
          <tr>
            <th scope="col" id="levers-col-name">{strings.message("settings-projects-name")}</th>
            <th scope="col" id="levers-col-wip">{strings.message("settings-projects-wip")}</th>
            <th scope="col" id="levers-col-priority">{strings.message("settings-projects-priority")}</th>
            <th scope="col"><span class="visually-hidden">{strings.message("settings-projects-save")}</span></th>
          </tr>
        </thead>
        <tbody>
          {#each rows as row, index (row.read.project)}
            <tr>
              <th scope="row" id="levers-row-{index}" data-raw>{row.read.project}</th>
              <td>
                <input
                  class="lever-number"
                  type="number"
                  min="1"
                  max="10"
                  step="1"
                  bind:value={row.wip}
                  aria-invalid={row.wip !== row.read.wip && !wipFits(row.wip)}
                  aria-labelledby="levers-row-{index} levers-col-wip"
                  aria-describedby="levers-wip-help"
                />
              </td>
              <td>
                <input
                  class="lever-number"
                  type="number"
                  min="1"
                  step="1"
                  bind:value={row.priority}
                  aria-invalid={row.priority !== row.read.priority && !priorityFits(row.priority)}
                  aria-labelledby="levers-row-{index} levers-col-priority"
                  aria-describedby="levers-priority-help"
                />
              </td>
              <td>
                <button
                  type="button"
                  class="btn"
                  disabled={!changed(row) || !fits(row) || busy !== null}
                  aria-label={strings.message("settings-projects-save-project", { project: row.read.project })}
                  onclick={() => saveRow(row)}
                >
                  {strings.message("settings-projects-save")}
                </button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
      <p class="note" id="levers-wip-help">{strings.message("settings-projects-wip")}: {strings.message("settings-projects-wip-help")}</p>
      <p class="note" id="levers-priority-help">{strings.message("settings-projects-priority")}: {strings.message("settings-projects-priority-help")}</p>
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

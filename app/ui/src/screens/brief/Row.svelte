<script lang="ts">
  // A task of the queue: its number, its status where a group mixes them, its due mark, its title, its project, the
  // strip of its chain, whose first frame is the task itself (#932), and what it unblocks, in plain words (#949). That measure is a button: the rest
  // of the core's measures is on hover, in the button's description for a screen reader, and under the row at a press.
  // The title and the project are written by others: they are text, in elements marked data-raw (app/ui/README.md). The
  // row says where it is in the core's list, for app-smoke (lib/smoke.ts).
  import { due, frames, measure, type Ranked } from "../../lib/brief";
  import type { Catalog } from "../../lib/i18n";
  import { taskHref } from "../../lib/route";

  interface Props {
    strings: Catalog;
    row: Ranked;
    /** Show the status, and open the memo from the title: the waiting groups mix proposals and decisions. */
    status?: boolean;
  }

  let { strings, row, status = false }: Props = $props();

  let task = $derived(row.task);
  let mark = $derived(due(task, strings));
  let strip = $derived(frames(task));
  let measured = $derived(measure(task, strings));
  let explained = $state(false);
</script>

<li class="qrow" data-section={row.section} data-number={task.number} data-rank={row.rank}>
  <span class="qrow-top">
    <span class="issue">#{task.number}</span>
    {#if status && task.status}
      <span class="pill {task.status === 'decision' ? 'accent' : 'neutral'}">{strings.message(`state-${task.status}`)}</span>
    {/if}
    {#if mark}
      <span class="pill {mark.overdue ? 'negative' : 'accent'}">{mark.text}</span>
    {/if}
  </span>
  {#if status}
    <a class="qrow-title" href={taskHref(task.number)} data-raw title={task.title}>{task.title}</a>
  {:else}
    <span class="qrow-title" data-raw title={task.title}>{task.title}</span>
  {/if}
  {#if task.project || measured}
    <span class="qrow-foot">
      {#if task.project}
        <span class="project" data-raw title={task.project}>{task.project}</span>
      {/if}
      {#if measured}
        <button type="button" class="qrow-measure" aria-expanded={explained} title={measured.why} onclick={() => (explained = !explained)}>
          {#if strip}
            <span class="frames" aria-hidden="true">
              {#each { length: strip.shown } as _, index (index)}<i class:self={index === 0}></i>{/each}
              {#if strip.more > 0}<span class="more">+{strip.more}</span>{/if}
            </span>
          {/if}
          <span class="faint">{measured.text}</span>
        </button>
      {/if}
    </span>
  {/if}
  {#if measured && explained}
    <p class="qrow-why">{measured.why}</p>
  {/if}
</li>

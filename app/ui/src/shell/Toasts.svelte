<script lang="ts">
  // The decisions' notices, in the window's top-right corner, out of the screen's flow (#477): each decision in its
  // eight seconds, with the time left and its own «Undo», and the short notices, which go away by themselves and
  // change no decision's seconds (#439/D8). The seconds are hidden from screen readers: the live region says each
  // notice once, not every second.
  import type { Decisions, Done } from "../lib/decisions.svelte";
  import type { Catalog } from "../lib/i18n";

  interface Props {
    strings: Catalog;
    decisions: Decisions;
  }

  let { strings, decisions }: Props = $props();

  let waiting = $derived(decisions.rows.filter((row) => row.deadline !== null && decisions.left(row) !== null));

  function said(row: Done): string {
    if (row.decision === "defer") {
      return strings.message("toast-deferred", { n: row.number });
    }
    const outcome = row.decision === "answer" ? (row.option ? "option" : "words") : row.decision;
    return strings.message("toast-decided", { n: row.number, outcome, choice: row.option ?? "" });
  }
</script>

<div class="corner corner-top" aria-live="polite">
  {#each waiting as row (row.key)}
    <section class="notice-float toast" data-toast={row.key} data-number={row.number}>
      <p class="notice-title">{said(row)}</p>
      <div class="notice-actions">
        {#if row.decision !== "defer"}
          <span class="toast-seconds" aria-hidden="true">{strings.message("toast-seconds", { s: decisions.left(row) ?? 0 })}</span>
        {/if}
        <button type="button" class="btn" onclick={() => decisions.undoKey(row.key)}>{strings.message("toast-undo")}</button>
      </div>
    </section>
  {/each}
  {#each decisions.notices as notice (notice.id)}
    <section class="notice-float toast quiet" data-notice={notice.id}>
      <p class="notice-title">{notice.text}</p>
    </section>
  {/each}
</div>

<script lang="ts">
  // The log (#439/D14, D25, D26; N19, N20, N21): the controller's rounds and the owner's actions in the order they
  // happened, newest first, each saying who did it; a filter keeps one or the other, and the count of failures shows
  // only them, at one click. Each round says what it did and why in the catalog's words, and keeps the technical
  // details for who asks; a word the catalog does not know is shown as the controller wrote it.
  import type { ConsoleFeedView, RoundView } from "../../lib/bindings";
  import { moment } from "../../lib/brief";
  import { type Entry, failed, type Filter, roundSaid, roundWhy, said, shown, timeline } from "../../lib/console";
  import type { Catalog } from "../../lib/i18n";

  interface Props {
    strings: Catalog;
    feed: ConsoleFeedView;
    /** Asks for older rounds. */
    onmore: () => void;
  }

  let { strings, feed, onmore }: Props = $props();

  let filter: Filter = $state("all");
  let onlyFailures = $state(false);
  /** A button of the log stays once it was pressed, even with nothing more to do: gone, it would take the focus with it
   * (#961). */
  let counted = $state(false);
  let asked = $state(false);

  function older(): void {
    if (feed.more) {
      asked = true;
      onmore();
    }
  }

  function toggle(): void {
    counted = true;
    onlyFailures = !onlyFailures;
  }

  let entries: Entry[] = $derived(timeline(feed));
  let failures = $derived(entries.filter(failed).length);
  let list = $derived(shown(entries, filter, onlyFailures));

  const FILTERS: [Filter, string][] = [
    ["all", "console-log-all"],
    ["controller", "console-log-controller"],
    ["you", "console-log-you"],
  ];

  function when(value: string | null): string | null {
    return value ? (moment(value, strings) ?? value) : null;
  }

  /** The round as the controller wrote it, for who asks: the precheck's exit, its words and the launches. */
  function technical(round: RoundView): { exit: number | null; words: string; error: string | null; launches: string[] } | null {
    const precheck = round.precheck;
    const words = [precheck?.outcome?.word, precheck?.reason?.word, round.decision?.word].filter(Boolean).join(" · ");
    const launches = round.launched.map((launch) => [launch.project, launch.service, launch.model, launch.effort, launch.surface].filter(Boolean).join(" · "));
    const exit = precheck?.exit ?? null;
    const error = precheck?.error ?? null;
    return exit === null && words === "" && error === null && launches.length === 0 ? null : { exit, words, error, launches };
  }
</script>

<div class="console-log-tools">
  <div class="choices" role="radiogroup" aria-label={strings.message("console-log-filter")}>
    {#each FILTERS as [value, label] (value)}
      <label class="choice">
        <input type="radio" name="console-log-filter" {value} checked={filter === value} onchange={() => (filter = value)} />
        <span>{strings.message(label)}</span>
      </label>
    {/each}
  </div>
  {#if failures > 0 || counted}
    <button type="button" class="btn" aria-pressed={onlyFailures} data-failures={failures} onclick={toggle}>
      <span class="pill negative">{strings.message("console-log-failures", { n: failures })}</span>
      {strings.message(onlyFailures ? "console-log-everything" : "console-log-failures-only")}
    </button>
  {/if}
</div>

{#if entries.length === 0}
  <p class="empty">{strings.message("console-log-empty")}</p>
{:else if list.length === 0}
  <p class="empty">{strings.message("console-log-none")}</p>
{:else}
  <ul class="mini console-log">
    {#each list as entry (`${entry.by}-${entry.index}`)}
      {#if entry.by === "controller"}
        {@const round = entry.round}
        {@const what = roundSaid(round, strings)}
        {@const why = roundWhy(round, strings)}
        {@const details = technical(round)}
        <li data-by="controller" data-key="controller-{entry.index}" data-failure={round.failure} data-round={round.round}>
          <span class="mini-head">
            <span class="pill {round.failure ? 'negative' : 'neutral'}">{strings.message("console-log-by-controller")}</span>
            {#if round.round !== null}<span class="faint">{strings.message("console-log-round", { round: round.round })}</span>{/if}
            {#if when(round.t)}<time class="faint" data-raw datetime={round.t}>{when(round.t)}</time>{/if}
          </span>
          <span class="mini-what">
            {what.text}
            {#if what.raw}<span class="mono" data-raw>{what.raw}</span>{/if}
            {#if round.error}<span data-raw>{round.error}</span>{/if}
          </span>
          {#if why}
            <span class="mini-detail">
              {strings.message("console-why")}
              {why.text}
              {#if why.raw}<span class="mono" data-raw>{why.raw}</span>{/if}
            </span>
          {/if}
          {#if round.budget_alarm}<span class="mini-detail warning">{strings.message("console-round-budget")}</span>{/if}
          {#each round.projects as row, index (index)}
            {@const action = said("console-row-action", row.action, strings)}
            {@const reason = row.reason ? said("console-reason", row.reason, strings) : null}
            <span class="mini-detail">
              <span class="project" data-raw>{row.project}</span>
              {#if row.action}{action.text}{/if}
              {#if action.raw}<span class="mono" data-raw>{action.raw}</span>{/if}
              {#if reason}· {reason.text}{#if reason.raw}<span class="mono" data-raw>{reason.raw}</span>{/if}{/if}
              {#if row.error}<span data-raw>{row.error}</span>{/if}
            </span>
          {/each}
          {#if details}
            <details class="console-details">
              <summary>{strings.message("console-log-details")}</summary>
              {#if details.exit !== null}<p class="mono">{strings.message("controller-precheck", { exit: details.exit })}</p>{/if}
              {#if details.words}<p class="mono" data-raw>{details.words}</p>{/if}
              {#if details.error}<p class="mono" data-raw>{details.error}</p>{/if}
              {#each details.launches as launch, index (index)}<p class="mono" data-raw>{launch}</p>{/each}
            </details>
          {/if}
        </li>
      {:else}
        {@const action = entry.action}
        <li data-by="you" data-key="you-{entry.index}" data-failure={action.outcome === "failed"} data-outcome={action.outcome}>
          <span class="mini-head">
            <span class="pill accent">{strings.message("console-log-by-you")}</span>
            <time class="faint" data-raw datetime={action.t}>{when(action.t)}</time>
          </span>
          <span class="mini-what">
            {strings.message("console-journal", { action: action.action })}
            {#if action.action_word}<span class="mono" data-raw>{action.action_word}</span>.{/if}
            {strings.message("console-journal-outcome", { outcome: action.outcome })}
            {#if action.outcome_word}<span class="mono" data-raw>{action.outcome_word}</span>{/if}
            {#if action.detail}<span class="mono" data-raw>{action.detail}</span>{/if}
          </span>
          {#if action.consent}<span class="mini-detail">{strings.message("console-journal-consent")}</span>{/if}
        </li>
      {/if}
    {/each}
  </ul>
{/if}
{#if feed.more || asked}
  <p class="more-line"><button type="button" class="btn" data-older aria-disabled={feed.more ? undefined : "true"} onclick={older}>{strings.message("console-log-more")}</button></p>
{/if}

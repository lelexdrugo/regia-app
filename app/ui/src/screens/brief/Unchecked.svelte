<script lang="ts">
  // What the checks behind «Off the tracker» could not look at (#932), one line a cause: what was not checked and what
  // may be missing, in the catalog's words, then where it was met and what the source said, as text of others. The cause
  // is the core's, by its type. It is no alarm: nothing is wrong with the projects, only with what is known of them.
  import type { Unchecked, UncheckedCause } from "../../lib/bindings";
  import type { Catalog } from "../../lib/i18n";

  interface Props {
    strings: Catalog;
    unchecked: Unchecked[];
  }

  let { strings, unchecked }: Props = $props();

  const SAID: Record<UncheckedCause, string> = {
    thresholds: "brief-unchecked-thresholds",
    checks: "brief-unchecked-checks",
    host: "brief-unchecked-host",
    git: "brief-unchecked-git",
    closed_tasks: "brief-unchecked-closed-tasks",
    reservations: "brief-unchecked-reservations",
  };
</script>

<ul class="unchecked">
  {#each unchecked as entry (entry.cause)}
    <li data-unchecked={entry.cause}>
      <p>{strings.message(SAID[entry.cause])}</p>
      {#each entry.places as place, index (index)}
        <p class="mini-detail">
          {#if place.project}
            {strings.message("brief-unchecked-project")} <span class="project" data-raw title={place.project}>{place.project}</span>
          {/if}
          {#if place.reason}{strings.message("brief-unchecked-reason")} <span data-raw>{place.reason}</span>{/if}
        </p>
      {/each}
    </li>
  {/each}
</ul>

<script lang="ts">
  // What the checks behind «Off the tracker» could not look at (#932), one line a cause: what was not checked and what
  // may be missing, in the catalog's words, then where it was met. The cause is the core's, by its type. It is no alarm:
  // nothing is wrong with the projects, only with what is known of them.
  //
  // Where the core knows why git did not read (#954) a sentence says what to do, once for all the projects it holds for;
  // any other reason has none, as the core guesses nothing. What the source said is a text of others, often in English and
  // in a program's words: it stays in a closed detail, but for the limits, whose sentence sends the reader to it.
  import type { Unchecked, UncheckedCause, UncheckedPlace, UncheckedWhy } from "../../lib/bindings";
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
  const TO_DO: Record<UncheckedWhy, string> = {
    program_missing: "brief-unchecked-git-program-missing",
    program_unconfirmed: "brief-unchecked-git-program-unconfirmed",
    not_a_repo: "brief-unchecked-git-not-a-repo",
    remote_silent: "brief-unchecked-git-remote-silent",
  };

  /** The projects of each reason, in the core's order, each project once: a cause met everywhere names none. */
  function grouped(places: UncheckedPlace[]): { why: UncheckedWhy | null; projects: string[] }[] {
    const groups = new Map<UncheckedWhy | null, Set<string>>();
    for (const { why, project } of places) {
      const projects = groups.get(why) ?? new Set();
      groups.set(why, project === null ? projects : projects.add(project));
    }
    return [...groups].map(([why, projects]) => ({ why, projects: [...projects] }));
  }
</script>

<ul class="unchecked">
  {#each unchecked as entry (entry.cause)}
    {@const told = entry.places.filter((place) => place.reason !== null)}
    <li data-unchecked={entry.cause}>
      <p>{strings.message(SAID[entry.cause])}</p>
      {#each grouped(entry.places) as { why, projects } (why)}
        {#if projects.length > 0}
          <p class="mini-detail" data-where={why ?? ""}>
            {#each projects as project (project)}
              {strings.message("brief-unchecked-project")} <span class="project" data-raw title={project}>{project}</span>
            {/each}
          </p>
        {/if}
        {#if why}
          <p data-why={why}>{strings.message(TO_DO[why], { n: projects.length })}</p>
          {#if why === "program_unconfirmed"}
            <p><a href="#/settings/programs">{strings.message("brief-unchecked-git-programs")}</a></p>
          {/if}
        {/if}
      {/each}
      {#if entry.cause === "thresholds"}
        {#each told as place, index (index)}
          <p class="mini-detail">{strings.message("brief-unchecked-reason")} <span data-raw>{place.reason}</span></p>
        {/each}
      {:else if told.length > 0}
        <details class="unchecked-details">
          <summary>{strings.message("brief-unchecked-details")}</summary>
          {#each told as place, index (index)}
            <p class="mini-detail">
              {#if place.project}<span class="project" data-raw title={place.project}>{place.project}</span>{/if}
              <span data-raw>{place.reason}</span>
            </p>
          {/each}
        </details>
      {/if}
    </li>
  {/each}
</ul>

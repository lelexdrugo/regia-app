<script lang="ts">
  // What the controller left for the owner (the prototype's avvisi_controller): an unknown budget, an operation of
  // today it could not open, today's dailies held by the ones before (#932), a stopped session it will not resume. The cause is each warning's own, as the
  // controller wrote it (#439/D16): never a sentence of the catalog. The values are the controller's, and none of
  // them is interpreted here.
  //
  // While a stopped session is there the controller starts nothing, so the way out is beside it (#992): the owner says
  // that they won't resume it, reads what happens and confirms. It stays in the list until the controller's next round,
  // without the button, and the core says so from its own files: after a restart of the app too.
  import { tick } from "svelte";

  import type { ControllerStatusView, ControllerView } from "../../lib/bindings";
  import { moment } from "../../lib/brief";
  import type { ConsoleSource } from "../../lib/console";
  import type { Catalog } from "../../lib/i18n";
  import { href } from "../../lib/route";

  interface Props {
    strings: Catalog;
    controller: ControllerView;
    /** The link to the console under the warnings: the console itself shows them without it. */
    link?: boolean;
    /** The controller's state, and what lets go of a stopped session (#992). */
    source: Pick<ConsoleSource, "status" | "release">;
    /** The state, where the screen reads it already, as the console; without it, it is read here. */
    status?: ControllerStatusView | null;
    /** Called with the state the core answered once a session was let go. */
    onrelease?: (status: ControllerStatusView) => void;
  }

  let { strings, controller, link = true, source, status = null, onrelease }: Props = $props();

  let own: ControllerStatusView | null = $state.raw(null);
  let now = $derived(status ?? own);
  /** When what was let go takes effect: at the next round, or once the controller runs again. */
  let resting = $derived(now?.state === "paused" ? "paused" : now?.state === "off" || now?.state === "failed" ? "off" : "on");
  /** The session whose confirmation is open. */
  let asking: string | null = $state(null);
  let releasing = $state(false);
  let refused: string | null = $state(null);
  let list: HTMLElement | null = $state(null);

  $effect(() => {
    // With each read of the warnings: a session let go is one until the next round only.
    if (status === null && controller.to_resume.length > 0) {
      source.status().then(
        (read) => (own = read),
        () => (own = null),
      );
    }
  });

  function gone(session: string | null): boolean {
    return session !== null && (now?.released?.includes(session) ?? false);
  }

  /** Opens the confirmation of `session`, or closes it; the focus is back on its button. Not while one is being let go:
   * its answer is about that one. */
  async function ask(session: string, open: boolean): Promise<void> {
    if (releasing) {
      return;
    }
    asking = open ? session : null;
    refused = null;
    await focus(session, "button");
  }

  async function focus(session: string, where: string): Promise<void> {
    await tick();
    list?.querySelector<HTMLElement>(`[data-stopped="${CSS.escape(session)}"] ${where}`)?.focus();
  }

  async function letGo(session: string): Promise<void> {
    if (releasing) {
      return;
    }
    releasing = true;
    refused = null;
    try {
      own = await source.release(session);
      asking = null;
      onrelease?.(own);
      await focus(session, "[data-gone]");
    } catch (error) {
      refused = String(error);
    }
    releasing = false;
  }

  interface Field {
    label: string;
    value: string;
    code?: boolean;
  }

  function fields(...list: [string, string | null, boolean?][]): Field[] {
    return list.flatMap(([label, value, code]) => (value ? [{ label: strings.message(label), value, code: code ?? false }] : []));
  }

  // A moment goes into a sentence only once it is read as one: what the controller wrote otherwise stays out of the
  // catalog's words, as text of its own.
  let round = $derived(controller.last_round ? moment(controller.last_round, strings) : null);
  let since = $derived(controller.budget?.since ? moment(controller.budget.since, strings) : null);
</script>

{#snippet details(list: Field[])}
  {#if list.length > 0}
    <dl class="alert-fields">
      {#each list as field (field.label)}
        <dt>{field.label}</dt>
        <dd data-raw class:mono={field.code}>{field.value}</dd>
      {/each}
    </dl>
  {/if}
{/snippet}

{#if round}
  <p class="note">
    {strings.message(controller.stale ? "brief-controller-stale" : "brief-controller-round", { when: round })}
  </p>
{/if}
<ul class="alerts" bind:this={list}>
  {#if controller.budget}
    <li class="alert">
      <p class="alert-lead">
        <span class="alert-icon" aria-hidden="true"></span>
        <span>{strings.message("brief-controller-budget", { rounds: controller.budget.rounds })}</span>
      </p>
      {#if since}
        <p class="note">{strings.message("brief-controller-budget-since", { when: since })}</p>
      {/if}
      {@render details(fields(["brief-why", controller.budget.reason]))}
    </li>
  {/if}
  {#each controller.to_open as open, index (index)}
    <li class="alert">
      <p class="alert-lead">
        <span class="alert-icon" aria-hidden="true"></span>
        <span>{strings.message("brief-controller-open")}</span>
        <span class="mono" data-raw>{open.name}</span>
      </p>
      {@render details(fields(["brief-why", open.reason], ["brief-where", open.folder, true], ["brief-prompt", open.prompt, true]))}
    </li>
  {/each}
  {#each controller.held_by_previous as held, index (index)}
    {@const opened = held.open_since ? moment(held.open_since, strings) : null}
    <li class="alert" data-held={held.name}>
      <p class="alert-lead">
        <span class="alert-icon" aria-hidden="true"></span>
        <span>{strings.message("brief-controller-held")}</span>
        <span class="mono" data-raw>{held.name}</span>
      </p>
      <p class="note">
        {strings.message("brief-controller-held-next", { dated: opened ? "yes" : "no", when: opened ?? "" })}
        <a href="#/settings/dailies">{strings.message("brief-controller-held-link")}</a>
      </p>
    </li>
  {/each}
  {#each controller.to_resume as stopped, index (index)}
    {@const session = stopped.session}
    <li class="alert" data-stopped={session ?? ""} data-released={gone(session)}>
      <p class="alert-lead">
        <span class="alert-icon" aria-hidden="true"></span>
        <span>{strings.message("brief-controller-resume")}</span>
        {#if stopped.project}<span class="project" data-raw>{stopped.project}</span>{/if}
      </p>
      {@render details(
        fields(
          ["brief-why", stopped.reason],
          ["brief-how", stopped.how, true],
          ["brief-session-id", stopped.session, true],
          ["brief-resumes", stopped.resumes ? (moment(stopped.resumes, strings) ?? stopped.resumes) : null],
        ),
      )}
      {#if gone(session)}
        <p class="note" tabindex="-1" data-gone>{strings.message("brief-controller-released", { state: resting })}</p>
      {:else if session !== null && now}
        <div class="note console-actions">
          <button type="button" class="btn" aria-expanded={asking === session} onclick={() => void ask(session, asking !== session)}>
            {strings.message("brief-controller-release")}
          </button>
        </div>
        {#if asking === session}
          {@const others = controller.to_resume.some((other, at) => at !== index && !gone(other.session))}
          <p class="note" id="stopped-what-{index}">{strings.message("brief-controller-release-what", { others: others ? "yes" : "no" })}</p>
          <div class="note console-actions">
            <!-- Not disabled while it waits for the answer: a disabled button would lose the focus (#961). -->
            <button type="button" class="btn" aria-describedby="stopped-what-{index}" aria-disabled={releasing ? "true" : undefined} onclick={() => void letGo(session)}>
              {strings.message("brief-controller-release-confirm")}
            </button>
            <button type="button" class="btn quiet" onclick={() => void ask(session, false)}>{strings.message("brief-controller-release-cancel")}</button>
          </div>
          <p class="note" role="status">
            {#if refused !== null}<span class="warning">{strings.message("brief-controller-release-failed")}</span> <span data-raw>{refused}</span>{/if}
          </p>
        {/if}
      {/if}
    </li>
  {/each}
</ul>
{#if link}
  <p class="more-line"><a href={href("console")}>{strings.message("brief-stopped-link")}</a></p>
{/if}

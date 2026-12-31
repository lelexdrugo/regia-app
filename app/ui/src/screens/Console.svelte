<script lang="ts">
  // The console (#481): the controller's state and what the owner can do with it, what the controller left for the
  // owner (the brief's own warnings, with the same causes), the quota, the projects with their dossiers, the steps,
  // the locks, and the log of the controller's rounds and of the owner's actions. The state is the core's: a button
  // asks, the core decides, and the system's own window asks before anything starts (threat model §3.8). Text from
  // the machine, the tracker and the agents sits in elements marked data-raw, never as markup (§3.7).
  //
  // One read fills every block, and the console reads again every few seconds while it is shown; a read that fails
  // after one that worked keeps what was shown, and says so. `data-console` marks the first read on screen.
  import { onMount, tick } from "svelte";

  import type { AgentView, ConsoleFeedView, ControllerAction, ControllerStatusView, DossierView, SessionRecordView } from "../lib/bindings";
  import { clock, moment, problem } from "../lib/brief";
  import { type ConsoleSource, duration, ENDED_SHOWN, inUse, PAGE, REFRESH_MS, said, saidState, stepsOf } from "../lib/console";
  import type { Catalog } from "../lib/i18n";
  import { sessionHref } from "../lib/route";
  import type { RefusedView } from "../lib/bindings";
  import type { SessionSource } from "../lib/session";
  import Controller from "./brief/Controller.svelte";
  import Budget from "./console/Budget.svelte";
  import Log from "./console/Log.svelte";

  interface Props {
    strings: Catalog;
    source: ConsoleSource;
    /** The sessions the app opened (#478): «Watch» shows the one at work, and offers no second one (#439/D24). */
    sessions?: SessionSource | null;
    /** Called once the first read, or its error, is in the DOM. */
    onsettled?: () => void;
  }

  let { strings, source, sessions = null, onsettled }: Props = $props();

  let own: SessionRecordView[] = $state([]);
  /** The task a session is asked for, by its number, from the console (#478): any task, not only the ones opened. */
  let asked = $state("");

  function openTask(): void {
    const number = Number(asked.trim().replace(/^#/, ""));
    if (Number.isInteger(number) && number > 0 && number < 1_000_000_000) {
      location.hash = sessionHref(number, "console");
    }
  }

  let feed: ConsoleFeedView | null = $state.raw(null);
  let failure: string | null = $state(null);
  let read: Date | null = $state(null);
  let rounds: number | null = $state(null);
  let acting: ControllerAction | null = $state(null);
  let refused: string | null = $state(null);
  let opened: string | null = $state(null);
  let marker = $derived(feed ? "ready" : failure !== null ? "failed" : "loading");

  let screen: HTMLElement | null = $state(null);
  let timer: ReturnType<typeof setTimeout> | null = null;
  let settled = false;
  let gone = false;

  /** Draws `change` and keeps the keyboard's place (#961): when the button that has the focus goes, by a press or by a
   * later read, the first of the controller's takes it, and Tab goes on to every other, the new ones too. So when what goes is
   * the sentence of a session let go, which took its button's place (#992). */
  async function draw(change: () => void): Promise<void> {
    const held = document.activeElement;
    const ours = held instanceof HTMLElement && held.matches("button, [data-gone]") && screen?.contains(held);
    change();
    await tick();
    if (ours && !held.isConnected) {
      screen?.querySelector<HTMLButtonElement>("[data-action]")?.focus();
    }
  }

  async function refresh(): Promise<void> {
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
    try {
      const next = await source.feed(rounds);
      await draw(() => {
        feed = next;
        failure = null;
        read = new Date();
      });
    } catch (error) {
      failure = String(error);
    }
    if (sessions) {
      // A list that does not read keeps what was shown.
      own = await sessions.list().catch(() => own);
    }
    await tick();
    if (!settled) {
      settled = true;
      onsettled?.();
    }
    if (!gone) {
      timer = setTimeout(() => void refresh(), REFRESH_MS);
    }
  }

  /** The state answered at once, then the whole feed: the journal has the action now. */
  async function act(action: ControllerAction): Promise<void> {
    if (acting !== null) {
      return;
    }
    acting = action;
    refused = null;
    try {
      const status: ControllerStatusView = await source.act(action);
      await draw(() => {
        if (feed) {
          feed = { ...feed, status };
        }
      });
    } catch (error) {
      refused = String(error);
    }
    acting = null;
    await refresh();
  }

  /** A stopped session was let go (#992): the state the core answered, then the whole feed, whose journal has it now. */
  function letGo(status: ControllerStatusView): void {
    if (feed) {
      feed = { ...feed, status };
    }
    void refresh();
  }

  async function older(): Promise<void> {
    rounds = (rounds ?? PAGE) + PAGE;
    await refresh();
  }

  /** The buttons each state has: what turns on, what lessens what runs, one round when nothing runs. Beside a round that
   * waits nothing else starts (#958): the core's pause calls it off and leaves the controller as it was, and a stop does
   * more than that only to a controller that is paused (#960). */
  function actions(status: ControllerStatusView): ControllerAction[] {
    if (status.waiting === "round") {
      return status.state === "paused" ? ["pause", "stop"] : ["pause"];
    }
    const round: ControllerAction[] = status.round ? [] : ["round"];
    switch (status.state) {
      case "off":
        return status.round ? ["start"] : ["start", "round"];
      case "on":
        return ["pause", "stop"];
      case "paused":
        return ["resume", "stop", ...round];
      default:
        return ["resume", "stop"];
    }
  }

  const BUTTONS: Record<ControllerAction, string> = {
    start: "console-start",
    pause: "console-pause",
    resume: "console-resume",
    stop: "console-stop",
    round: "console-round",
  };
  /** The words of the button of `action`: with a round that waits, the pause is no pause of the controller (#960). */
  function label(action: ControllerAction, status: ControllerStatusView): string {
    return action === "pause" && status.waiting === "round" ? "console-round-cancel" : BUTTONS[action];
  }
  /** The actions the system's window asks about first. */
  const ASKED: readonly ControllerAction[] = ["start", "resume", "round"];
  const PILL: Record<ReturnType<typeof saidState>, string> = { on: "positive", waiting: "neutral", paused: "neutral", off: "neutral", blocked: "negative", failed: "negative" };

  function dossierLine(warning: DossierView): string {
    return problem(warning.problem, warning.ahead, strings);
  }

  /** An agent as the machine names it: its service, its model and its effort, the ones it has. */
  function named(agent: AgentView): string {
    return [agent.service, agent.model, agent.effort].filter(Boolean).join(" · ");
  }

  /** A refused start in a sentence: the program, when in this computer's time, and what changed. */
  function refusedLine(row: RefusedView): string {
    const why = strings.message(`settings-programs-change-${row.change}`, { from: row.from ?? "" });
    return strings.message("console-refused-row", { program: row.program, time: moment(row.at, strings) ?? row.at, why });
  }

  onMount(() => {
    void refresh();
    return () => {
      gone = true;
      if (timer !== null) {
        clearTimeout(timer);
      }
    };
  });
</script>

<div class="screen console" data-console={marker} aria-busy={marker === "loading"} bind:this={screen}>
  <header class="titlerow">
    <div class="titlerow-main">
      <h1 tabindex="-1">{strings.message("console-title")}</h1>
      {#if marker === "loading"}
        <p class="titlerow-sub" role="status">{strings.message("console-loading")}</p>
      {:else if feed}
        <p class="titlerow-sub">{strings.message("console-state", { state: saidState(feed.status), minutes: feed.status.minutes })}</p>
      {/if}
    </div>
    {#if read}
      <p class="stamp">{strings.message("console-updated", { when: clock(read, strings) })}</p>
    {/if}
  </header>

  {#if failure !== null}
    <div class="error-box" role="alert">
      <span class="alert-icon" aria-hidden="true"></span>
      <p>
        <span>{strings.message("console-error")}</span>
        <span data-raw>{failure}</span>
      </p>
      <button type="button" class="btn" onclick={() => void refresh()}>{strings.message("error-retry")}</button>
    </div>
  {/if}

  {#if feed}
    {@const status = feed.status}
    {@const shownState = saidState(status)}
    {@const steps = stepsOf(feed)}
    <div class="queue">
      <section class="qgroup" aria-labelledby="console-controller">
        <header class="qgroup-head">
          <h2 id="console-controller">{strings.message("console-state-label")}</h2>
          <span class="pill {PILL[shownState]}" data-state={shownState}>{strings.message("console-state", { state: shownState, minutes: status.minutes })}</span>
        </header>
        <div class="console-body">
          <!-- With a start that waits, «then stopping» would be false: the state above says it, or a line for one round (#958). -->
          {#if status.waiting === "round"}
            <p class="note">{strings.message("console-round-waiting")}</p>
          {:else if status.stopping && !status.waiting}
            <p class="note">{strings.message("console-stopping")}</p>
          {/if}
          {#if status.round}<p class="note">{strings.message("console-round-running")}</p>{/if}
          {#if status.blocked_by}
            <p class="note">{strings.message("console-blocked-by")} <span class="mono" data-raw>{status.blocked_by}</span></p>
          {/if}
          {#if status.error}
            <p class="note warning">{strings.message("console-error-lead")} <span data-raw>{status.error}</span></p>
          {/if}
          <div class="console-actions">
            <!-- Not disabled while one waits for its answer: a disabled button would lose the focus (#961, as #952). -->
            {#each actions(status) as action (action)}
              <button type="button" class="btn" class:primary={action === "start" || action === "resume"} aria-disabled={acting !== null ? "true" : undefined} data-action={action} onclick={() => void act(action)}>
                {strings.message(label(action, status))}
              </button>
            {/each}
          </div>
          <p class="note" role="status">
            {#if acting !== null && ASKED.includes(acting)}
              {strings.message("console-acting")}
            {:else if refused !== null}
              <span class="warning">{strings.message("console-act-failed")}</span> <span data-raw>{refused}</span>
            {/if}
          </p>
          <p class="note">
            {#if status.consent_at}
              {strings.message("console-consent-given", { when: moment(status.consent_at, strings) ?? status.consent_at })}
            {:else}
              {strings.message("console-consent-missing")}
            {/if}
          </p>
          <details class="console-mode">
            <summary>{strings.message("console-mode")}</summary>
            <p class="note">{strings.message("console-permission-mode")}</p>
            <ul class="mini">
              {#each status.permissions as permission (permission.service)}
                <li><span class="mini-head"><span class="project" data-raw>{permission.service}</span> <code class="mono" data-raw>{permission.flag}</code></span></li>
              {/each}
            </ul>
          </details>
          <!-- The agent at work is the one the controller started with (#954): the settings change only the next start's, one
               that waits included (#958). -->
          {#if status.agent}
            <p class="note" data-agent="now">{strings.message(shownState === "on" ? "console-agent" : "console-agent-round")} <span class="mono" data-raw>{named(status.agent)}</span></p>
          {/if}
          {#if status.next_agent}
            {@const changed = shownState === "on"}
            <p class="note" data-agent="next">
              {changed ? strings.message("console-agent-chosen") : strings.message("console-agent-next", { state: status.waiting === "round" ? "round" : shownState })}
              <span class="mono" data-raw>{named(status.next_agent)}</span>
            </p>
            {#if changed}<p class="note" data-agent="how">{strings.message("console-agent-apply")}</p>{/if}
          {/if}
          <p class="note">{strings.message("console-close-note")}</p>
          {#if feed.project_url}
            {@const url = feed.project_url}
            <p><button type="button" class="link" data-url={url} onclick={() => (opened = url)}>{strings.message("console-project")}</button></p>
            {#if opened}
              <p class="frame-note" role="status">
                <span>{strings.message("moviola-link-note")}</span>
                <span class="mono frame-address" data-raw>{opened}</span>
              </p>
            {/if}
          {/if}
        </div>
      </section>

      {#if feed.warnings}
        <section class="qgroup" aria-labelledby="console-warnings" data-warnings>
          <header class="qgroup-head"><h2 id="console-warnings">{strings.message("brief-controller")}</h2></header>
          <Controller {strings} controller={feed.warnings} link={false} {source} {status} onrelease={letGo} />
        </section>
      {/if}

      {#if feed.refused.length > 0}
        <section class="qgroup" aria-labelledby="console-refused" data-refused={feed.refused.length}>
          <header class="qgroup-head">
            <h2 id="console-refused">{strings.message("console-refused")}</h2>
            <span class="count">{feed.refused.length}</span>
          </header>
          <p class="note">{strings.message("console-refused-lead")}</p>
          <ul class="mini">
            {#each feed.refused as row (row.program)}
              <li data-program={row.program}>
                <span class="mini-head"><span class="warning">{refusedLine(row)}</span></span>
                <span class="mini-detail mono" data-raw>{row.path}</span>
              </li>
            {/each}
          </ul>
          <p><a href="#/settings/programs">{strings.message("console-refused-programs")}</a></p>
        </section>
      {/if}

      <section class="qgroup" aria-labelledby="console-budget">
        <header class="qgroup-head"><h2 id="console-budget">{strings.message("console-budget")}</h2></header>
        <Budget {strings} budget={feed.budget} />
      </section>

      <section class="qgroup" aria-labelledby="console-projects">
        <header class="qgroup-head">
          <h2 id="console-projects">{strings.message("console-projects")}</h2>
          {#if feed.projects.cards.length > 0}<span class="count">{feed.projects.cards.length}</span>{/if}
        </header>
        {#if feed.projects.error}
          <p class="note warning">{strings.message("console-projects-error")} <span data-raw>{feed.projects.error}</span></p>
        {:else if !feed.projects.read}
          <p class="note">{strings.message("console-projects-reading")}</p>
        {/if}
        {#if feed.projects.cards.length > 0}
          <ul class="mini console-cards">
            {#each feed.projects.cards as card (card.project)}
              <li data-project={card.project}>
                <span class="mini-head">
                  <span class="project" data-raw title={card.project}>{card.project}</span>
                  {#if card.dossier.length === 0 && card.uncommitted === 0}
                    <span class="pill positive">{strings.message("console-dossier-ok")}</span>
                  {/if}
                </span>
                {#each card.dossier as warning, index (index)}
                  <span class="mini-what" data-dossier={warning.problem}>
                    {dossierLine(warning)}
                    {#if warning.branch}
                      {strings.message("dossier-on-branch")} <span class="mono" data-raw>{warning.branch}</span>
                    {/if}
                    {#if warning.detail}<span class="mini-detail" data-raw>{warning.detail}</span>{/if}
                  </span>
                {/each}
                {#if card.uncommitted}
                  <span class="mini-what" data-uncommitted={card.uncommitted}>{strings.message("console-dossier-uncommitted", { n: card.uncommitted })}</span>
                {/if}
                {#if card.last}
                  {@const action = said("console-row-action", card.last.action, strings)}
                  <span class="mini-detail">
                    {strings.message("console-project-last", { what: action.text })}
                    {#if action.raw}<span class="mono" data-raw>{action.raw}</span>{/if}
                    {#if card.last_t}<time data-raw datetime={card.last_t}>{moment(card.last_t, strings) ?? card.last_t}</time>{/if}
                  </span>
                {/if}
              </li>
            {/each}
          </ul>
        {:else if feed.projects.read && !feed.projects.error}
          <p class="empty">{strings.message("console-projects-empty")}</p>
        {/if}
      </section>

      <section class="qgroup" aria-labelledby="console-steps" data-steps={steps.open.length}>
        <header class="qgroup-head">
          <h2 id="console-steps">{strings.message("console-workers")}</h2>
          {#if steps.open.length > 0}<span class="count">{steps.open.length}</span>{/if}
        </header>
        {#if steps.open.length > 0}
          <ul class="mini">
            {#each steps.open as step, index (index)}
              {@const state = step.state ? said("console-step-state", step.state, strings) : null}
              <li>
                <span class="mini-head">
                  <span class="project" data-raw>{step.project ?? ""}</span>
                  <span class="mono" data-raw>{[step.service, step.model, step.effort].filter(Boolean).join(" · ")}</span>
                  {#if state}
                    <span data-step-state={step.state?.name ?? ""}>
                      {state.text}
                      {#if state.raw}<span class="mono" data-raw>{state.raw}</span>{/if}
                    </span>
                  {/if}
                </span>
                {#if step.started}
                  <span class="mini-detail">
                    {strings.message("console-steps-col-started")}
                    <time data-raw datetime={step.started}>{moment(step.started, strings) ?? step.started}</time>
                  </span>
                {/if}
              </li>
            {/each}
          </ul>
        {:else}
          <p class="empty">{strings.message("console-workers-empty")}</p>
        {/if}
        {#if steps.ended.length > 0}
          <details class="console-ended" data-ended={steps.ended.length}>
            <summary>{strings.message("console-steps-ended", { n: steps.ended.length })}</summary>
            <ul class="mini">
              {#each steps.ended.slice(0, ENDED_SHOWN) as step, index (index)}
                <li>
                  <span class="mini-head">
                    <span class="project" data-raw>{step.project ?? ""}</span>
                    <span class="mono" data-raw>{[step.service, step.model, step.effort].filter(Boolean).join(" · ")}</span>
                    {#if step.updated}<time data-raw datetime={step.updated}>{moment(step.updated, strings) ?? step.updated}</time>{/if}
                  </span>
                </li>
              {/each}
              {#if steps.ended.length > ENDED_SHOWN}
                <li class="more-line">{strings.message("console-steps-ended-more", { n: steps.ended.length - ENDED_SHOWN })}</li>
              {/if}
            </ul>
          </details>
        {/if}
      </section>

      {#if sessions}
        <section class="qgroup" aria-labelledby="console-sessions">
          <header class="qgroup-head">
            <h2 id="console-sessions">{strings.message("console-sessions")}</h2>
            {#if own.length > 0}<span class="count">{own.length}</span>{/if}
          </header>
          <div class="session-ask">
            <label for="console-session-task">{strings.message("console-session-open-label")}</label>
            <input
              id="console-session-task"
              inputmode="numeric"
              autocomplete="off"
              bind:value={asked}
              onkeydown={(event) => event.key === "Enter" && openTask()}
            />
            <button class="btn" type="button" onclick={openTask}>{strings.message("console-session-open")}</button>
          </div>
          {#if own.length > 0}
            <ul class="mini">
              {#each own as session (session.reference)}
                <li>
                  <span class="mini-head">
                    <span class="mono">#{session.number}</span>
                    <span data-raw>{session.title}</span>
                    <span class="mono" data-raw>{session.service}</span>
                    <span class="mono">{strings.message(`session-state-${session.state}`)}</span>
                  </span>
                  <span class="mini-detail">
                    <time data-raw datetime={session.started}>{moment(session.started, strings) ?? session.started}</time>
                    <a href={sessionHref(session.number, "console")}>{strings.message("console-watch")}</a>
                  </span>
                </li>
              {/each}
            </ul>
          {:else}
            <p class="empty">{strings.message("console-sessions-empty")}</p>
          {/if}
        </section>
      {/if}

      <section class="qgroup" aria-labelledby="console-locks">
        <!-- A lock, in a person's words (#952): what one alone can use, who is using it and until when. -->
        <header class="qgroup-head"><h2 id="console-locks">{strings.message("console-locks")}</h2></header>
        <p class="note">{strings.message("console-locks-note")}</p>
        {#if feed.locks.some((lock) => lock.state !== "free")}
          <ul class="mini">
            {#each feed.locks.filter((lock) => lock.state !== "free") as lock (lock.project)}
              {@const use = inUse(lock, status)}
              <li data-lock={lock.state}>
                <span class="mini-head">
                  {#if lock.controller}
                    <span>{strings.message("console-lock-controller")}</span>
                  {:else}
                    <span>{strings.message("console-lock-project")}</span>
                    <span class="project" data-raw title={lock.project}>{lock.project}</span>
                  {/if}
                  <span>{strings.message("console-lock-state", { state: use.state })}</span>
                  {#if use.holder}<span class="mono" data-raw>{use.holder}</span>{/if}
                </span>
                {#if use.state === "own"}
                  <span class="mini-detail">{strings.message("console-lock-own")}</span>
                {:else if lock.expires_in_s !== null && lock.state === "held"}
                  <span class="mini-detail">{strings.message("console-lock-expires", { in: duration(lock.expires_in_s, strings) })}</span>
                {/if}
              </li>
            {/each}
          </ul>
        {:else}
          <p class="empty">{strings.message("console-locks-empty")}</p>
        {/if}
      </section>

      <section class="qgroup" aria-labelledby="console-log">
        <header class="qgroup-head"><h2 id="console-log">{strings.message("console-log")}</h2></header>
        <Log {strings} {feed} onmore={older} />
      </section>
    </div>
  {:else if marker === "loading"}
    <div class="skeleton" aria-hidden="true"><div class="bar"></div><div class="bar"></div><div class="bar"></div></div>
  {/if}
</div>

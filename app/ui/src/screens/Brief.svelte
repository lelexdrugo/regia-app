<script lang="ts">
  // The brief: what waits for the owner, in the core's order, and the rest of the queue. Text from the tracker and
  // from the machine reaches the DOM only through Svelte's text interpolation, never as markup: titles, projects and
  // reasons are written by people and by agents, and are untrusted (threat model §3.7). They sit in elements marked
  // data-raw, so the catalog proof can tell them from the catalog's strings (app/ui/prove).
  //
  // One answer of the core fills every block, and each block says its own state: waiting, not read, empty, or its
  // rows. A block this version does not read (`not_ported`) is not drawn: the app shows what it has (#824). `data-brief` on the screen is the marker of the first brief
  // on screen (lib/brief.ts).
  //
  // Two phases (#450): the queue comes first, with what the controller left; the dossiers and the commitments outside
  // the tracker come after, from a second answer, below the queue. Until it comes a line says what is being checked,
  // where those blocks will be, so neither the queue nor the focus moves; if it fails, the line says so and the queue
  // stays. `data-machine` on the screen is its marker. The block of what is off the tracker is drawn also with nothing in
  // it when a check behind it did not run, and says which (#932): no block means that every check ran and found nothing.
  // Where reading again may be enough, one Retry for the block asks that second phase alone (#952): what was drawn stays
  // until the answer, the button that asked included, so neither the queue nor the focus moves.
  import { onMount, tick, untrack } from "svelte";

  import type { BriefView, DossierView, MachineSectionsView, OutsideTrackerView } from "../lib/bindings";
  import { clock, day, finding, groups, type MachineMarker, type Marker, problem, type Ranked } from "../lib/brief";
  import { pending, queue } from "../lib/daily.svelte";
  import type { ConsoleSource } from "../lib/console";
  import type { Decisions, Done, Reading } from "../lib/decisions.svelte";
  import type { Catalog } from "../lib/i18n";
  import Controller from "./brief/Controller.svelte";
  import Memo from "./brief/Memo.svelte";
  import Row from "./brief/Row.svelte";
  import Unchecked from "./brief/Unchecked.svelte";

  interface Props {
    strings: Catalog;
    /** The first phase: the queue and what the controller left. */
    load: () => Promise<BriefView>;
    /** The second phase (#450): the sections of this machine that take long, asked once the queue is drawn. */
    loadMachine: () => Promise<MachineSectionsView>;
    /** The controller's state, and what lets go of a session to resume by hand (#992). */
    consoleSource: ConsoleSource;
    /** The decisions (#477): what they hold is out of the queue of this read (#968), and they fill «Done today». */
    decisions: Decisions;
    /** The task whose memo is open (`#/brief/<n>`), or none for the queue. */
    task?: number | null;
    /** The harness's negative control of the memo's layout (prove/limits.js). */
    fieldsFirst?: boolean;
    /** The guided demo's tour (#845): a decision lands back on the queue, where «Done today» shows it, and not on the
     * next task, which another step of the tour explains. */
    stay?: boolean;
    /** Called once the queue and the second phase's answer, or the brief's error, are in the DOM, and the memo when one
     * is open. */
    onsettled?: () => void;
  }

  let { strings, load, loadMachine, consoleSource, decisions, task = null, fieldsFirst = false, stay = false, onsettled }: Props = $props();

  type State = { kind: "loading" } | { kind: "ready"; brief: BriefView; read: Date; began: number } | { kind: "failed"; reason: string };
  let view: State = $state({ kind: "loading" });
  let marker: Marker = $derived.by(() => view.kind);
  let sorted = $derived.by(() => (view.kind === "ready" ? groups(view.brief) : null));
  let reading: Reading | null = $derived.by(() => (view.kind === "ready" ? { brief: view.brief, began: view.began } : null));

  /** The second phase: not asked yet (the queue is loading, or did not read), asked, or answered. */
  type Machine =
    | { kind: "idle" }
    | { kind: "checking" }
    | { kind: "ready"; sections: MachineSectionsView }
    | { kind: "failed"; reason: string };
  let machine: Machine = $state({ kind: "idle" });
  /** The second phase is read once more, at the owner's Retry: the blocks drawn stay until its answer (#952). */
  let again = $state(false);
  /** When a Retry last left something not looked at: with the same words on screen, it says that it was tried. */
  let tried: Date | null = $state(null);
  let machineMarker: MachineMarker = $derived.by(() => (again ? "checking" : machine.kind));
  let screen: HTMLElement | undefined = $state();
  /** Each read of the queue's number: a second phase's answer counts only for the read it follows. */
  let reads = 0;

  let memoReady = false;

  /** The brief has drawn, its second phase answered, and the memo too when one is open: what the harness and the smoke
   * wait for. */
  function settle(): void {
    const drawn = view.kind === "failed" || (view.kind === "ready" && machine.kind !== "checking");
    if (drawn && (task === null || memoReady)) {
      onsettled?.();
    }
  }

  async function read(): Promise<void> {
    const mine = ++reads;
    view = { kind: "loading" };
    machine = { kind: "idle" };
    again = false;
    tried = null;
    const began = Date.now();
    try {
      view = { kind: "ready", brief: await load(), read: new Date(), began };
      machine = { kind: "checking" };
    } catch (error) {
      view = { kind: "failed", reason: String(error) };
    }
    await tick();
    settle();
    if (view.kind === "ready") {
      void readMachine(mine);
    }
  }

  /** The second phase, for the read `mine`: its answer fills the blocks below the queue, and nothing above them. Read
   * again, it takes the place of what is drawn only once it is in. */
  async function readMachine(mine: number): Promise<void> {
    if (!again) {
      machine = { kind: "checking" };
    }
    let answer: Machine;
    try {
      answer = { kind: "ready", sections: await loadMachine() };
    } catch (error) {
      answer = { kind: "failed", reason: String(error) };
    }
    if (mine !== reads) {
      return;
    }
    const asked = again && onRetry();
    tried = again && (answer.kind === "failed" || (answer.kind === "ready" && incomplete(answer.sections))) ? new Date() : null;
    machine = answer;
    again = false;
    await tick();
    if (asked && !onRetry()) {
      refocus();
    }
    settle();
  }

  function onRetry(): boolean {
    return document.activeElement?.matches("[data-retry]") ?? false;
  }

  /** The Retry that held the focus went with what it was for: the focus goes to the one drawn now, if any, else to the
   * heading of its block, else to the screen's, and nothing scrolls. */
  function refocus(): void {
    const next = ["[data-retry]", "#brief-offtracker", "h1"].map((selector) => screen?.querySelector<HTMLElement>(selector)).find(Boolean);
    next?.focus({ preventScroll: true });
  }

  // Another memo, or back to the queue: the memo says when it has drawn; the queue is drawn already.
  $effect(() => {
    void task;
    untrack(() => {
      memoReady = false;
      if (task === null) {
        void tick().then(settle);
      }
    });
  });

  function memoDrawn(): void {
    memoReady = true;
    settle();
  }

  /** The waiting tasks still in the queue: a decision or a deferral holds a task out of it. */
  function open(rows: Ranked[] | undefined): Ranked[] | null {
    return rows ? rows.filter((row) => decisions.held(row.task.number, reading) === null) : null;
  }

  /** The brief with only what is still in the queue: the line under the title counts what the queue shows. */
  function queued(brief: BriefView): BriefView {
    return { ...brief, waiting_on_owner: pending(brief.waiting_on_owner, decisions, reading), session: pending(brief.session, decisions, reading) };
  }

  /** The queue's waiting tasks, in the order it shows them, decided ones included: what j and k walk. */
  let order = $derived.by(() => (view.kind === "ready" ? queue(view.brief) : []));

  function step(from: number, by: 1 | -1): number | null {
    const index = order.findIndex((entry) => entry.number === from);
    return index < 0 ? null : (order[index + by]?.number ?? null);
  }

  function remaining(besides: number): number | null {
    if (stay) {
      return null;
    }
    return order.find((entry) => entry.number !== besides && decisions.held(entry.number, reading) === null)?.number ?? null;
  }

  /** «Done today»: the journal's rows, then this session's newer ones, oldest first. */
  let done: Done[] = $derived(decisions.done(reading));

  function doneChoice(row: Done): string {
    const outcome = row.decision === "answer" ? (row.option ? "option" : "words") : row.decision;
    return strings.message("brief-done-choice", { outcome, choice: row.option ?? "" });
  }

  function doneState(row: Done): string {
    const left = decisions.left(row);
    if (left !== null && row.state === "waiting") {
      return strings.message("toast-seconds", { s: left });
    }
    return row.state === "deferred" ? strings.message("brief-done-deferred") : strings.message(`brief-done-${row.state}`);
  }

  function numbers(list: number[]): string {
    return list.map((number) => `#${number}`).join(", ");
  }

  function count(n: number): string {
    return new Intl.NumberFormat(strings.language).format(n);
  }

  function outside(sections: MachineSectionsView): [string, OutsideTrackerView][] {
    return Object.entries(sections.outside_tracker);
  }

  /** A check behind «Off the tracker» did not run: with only the limits unread they all did, with the standard ones. */
  function incomplete(sections: MachineSectionsView): boolean {
    return sections.unchecked.some(({ cause }) => cause !== "thresholds");
  }

  /** Retry of the second phase alone: the queue stays as it is, and the core reads the rest of the same read again. */
  function retryMachine(): void {
    if (!again) {
      again = true;
      tried = null;
      void readMachine(reads);
    }
  }

  function dossierLine(warning: DossierView): string {
    return problem(warning.problem, warning.ahead, strings);
  }

  onMount(() => {
    void read();
    return decisions.watch();
  });
</script>

{#snippet group(heading: string, rows: Ranked[] | null, empty: string, status: boolean)}
  <section class="qgroup">
    <header class="qgroup-head">
      <h2>{strings.message(heading)}</h2>
      {#if rows}<span class="count">{count(rows.length)}</span>{/if}
    </header>
    {#if view.kind === "loading"}
      <div class="skeleton" aria-hidden="true"><div class="bar"></div><div class="bar"></div><div class="bar"></div></div>
    {:else if view.kind === "failed"}
      <p class="note">{strings.message("brief-not-read")}</p>
    {:else if rows && rows.length > 0}
      <ul class="qlist">
        {#each rows as row (row.task.number)}
          <Row {strings} {row} {status} />
        {/each}
      </ul>
    {:else}
      <p class="empty">{strings.message(empty)}</p>
    {/if}
  </section>
{/snippet}

<!-- Not disabled while it waits: a disabled button would lose the focus (#952). -->
{#snippet retry()}
  <button type="button" class="btn" data-retry aria-disabled={again ? "true" : undefined} onclick={retryMachine}>
    {strings.message(again ? "brief-unchecked-again" : "error-retry")}
  </button>
{/snippet}

<div class="screen" data-brief={marker} data-machine={machineMarker} aria-busy={view.kind === "loading"} bind:this={screen}>
  {#if task !== null}
    {#key task}
      <Memo
        {strings}
        {decisions}
        number={task}
        due={order.find((entry) => entry.number === task)?.due ?? null}
        {step}
        {remaining}
        {reading}
        {fieldsFirst}
        onready={memoDrawn}
      />
    {/key}
  {:else}
  <header class="titlerow">
    <div class="titlerow-main">
      <h1 tabindex="-1">{strings.message("brief-title")}</h1>
      {#if view.kind === "loading"}
        <p class="titlerow-sub" role="status">{strings.message("brief-loading")}</p>
      {:else if view.kind === "ready"}
        <p class="titlerow-sub">{finding(queued(view.brief), strings)}</p>
      {/if}
    </div>
    {#if view.kind === "ready"}
      <p class="stamp">{strings.message("brief-updated", { when: clock(view.read, strings) })}</p>
    {/if}
  </header>

  <div class="queue">
    {#if view.kind === "failed"}
      <div class="error-box" role="alert">
        <span class="alert-icon" aria-hidden="true"></span>
        <p>
          <span>{strings.message("brief-error-lead")}</span>
          <span data-raw>{view.reason}</span>
        </p>
        <button type="button" class="btn" onclick={read}>{strings.message("error-retry")}</button>
      </div>
    {/if}

    {#if view.kind === "ready"}
      {@const brief = view.brief}
      {#if brief.controller}
        <section class="qgroup">
          <header class="qgroup-head"><h2>{strings.message("brief-controller")}</h2></header>
          <Controller {strings} controller={brief.controller} source={consoleSource} />
        </section>
      {/if}
      {#if brief.graph || brief.due_ignored.length > 0}
        <ul class="warnings">
          {#each brief.graph?.cycles ?? [] as cycle, index (index)}
            <li>{strings.message("brief-cycle", { reason: numbers(cycle) })}</li>
          {/each}
          {#if brief.graph && brief.graph.truncated.length > 0}
            <li>{strings.message("brief-truncated", { reason: numbers(brief.graph.truncated) })}</li>
          {/if}
          {#each brief.due_ignored as ignored (ignored.number)}
            <li>
              <span>{strings.message("brief-due-ignored", { n: String(ignored.number) })}</span>
              <span class="mono" data-raw>{ignored.value}</span>
            </li>
          {/each}
        </ul>
      {/if}
    {/if}

    {@render group("brief-waiting", open(sorted?.waiting), sorted && sorted.session.length > 0 ? "brief-empty-sessions" : "brief-empty", true)}
    {#if sorted && sorted.session.length > 0}
      {@render group("brief-session", open(sorted.session), "brief-empty", true)}
    {/if}

    {#if done.length > 0}
      <section class="qgroup">
        <header class="qgroup-head">
          <h2>{strings.message("brief-done")}</h2>
          <span class="count">{count(done.length)}</span>
        </header>
        <ul class="qlist">
          {#each done as decided (decided.key)}
            <li class="qrow qrow-done" data-done={decided.number} data-state={decided.state}>
              <span class="qrow-top">
                <span class="issue">#{decided.number}</span>
                <span class="pill neutral">{doneChoice(decided)}</span>
                {#if decided.due}<span class="pill accent">{day(decided.due, strings)}</span>{/if}
                <span class="qrow-when">{doneState(decided)}</span>
              </span>
              <span class="qrow-title" data-raw title={decided.title}>{decided.title}</span>
              {#if decided.reason}<span class="qrow-foot" data-raw>{decided.reason}</span>{/if}
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    {@render group("brief-ready", sorted?.ready ?? null, "brief-ready-empty", false)}
    {@render group("brief-in-progress", sorted?.inProgress ?? null, "brief-running-empty", false)}

    {#if view.kind === "ready" && machine.kind === "checking"}
      <div class="qgroup"><p class="note" role="status">{strings.message("brief-checking")}</p></div>
    {:else if view.kind === "ready" && machine.kind === "failed"}
      <div class="error-box" role="status">
        <span class="alert-icon" aria-hidden="true"></span>
        <p>
          <span>{strings.message("brief-checking-failed")}</span>
          <span data-raw>{machine.reason}</span>
          {#if tried}<span data-tried>{strings.message("brief-unchecked-still", { when: clock(tried, strings) })}</span>{/if}
        </p>
        {@render retry()}
      </div>
    {:else if view.kind === "ready" && machine.kind === "ready"}
      {@const sections = machine.sections}
      {#if sections.dossier.length > 0}
        <section class="qgroup">
          <header class="qgroup-head">
            <h2>{strings.message("brief-dossiers")}</h2>
            <span class="count">{count(sections.dossier.length)}</span>
          </header>
          <ul class="mini">
              {#each sections.dossier as warning, index (index)}
                <li>
                  <span class="mini-head">
                    <span class="project" data-raw title={warning.project}>{warning.project}</span>
                    <span class="mini-what">
                      {dossierLine(warning)}
                      {#if warning.branch}
                        {strings.message("dossier-on-branch")} <span class="mono" data-raw>{warning.branch}</span>
                      {/if}
                    </span>
                  </span>
                  <span class="mini-detail mono" data-raw>{warning.folder}</span>
                  {#if warning.detail}<span class="mini-detail" data-raw>{warning.detail}</span>{/if}
                </li>
              {/each}
          </ul>
        </section>
      {/if}
      {#if outside(sections).length > 0 || sections.unchecked.length > 0}
        {@const projects = outside(sections)}
        <section class="qgroup">
          <header class="qgroup-head">
            <h2 id="brief-offtracker" tabindex="-1">{strings.message("brief-forgotten")}</h2>
            {#if incomplete(sections)}<span class="pill neutral">{strings.message("brief-unchecked-tag")}</span>{/if}
            {#if projects.length > 0}<span class="count">{count(projects.reduce((sum, [, entry]) => sum + entry.total, 0))}</span>{/if}
          </header>
          {#if sections.unchecked.length > 0}<Unchecked {strings} unchecked={sections.unchecked} />{/if}
          {#if incomplete(sections)}
            <div class="unchecked-again">
              {@render retry()}
              <span class="faint" role="status" data-tried>{tried ? strings.message("brief-unchecked-still", { when: clock(tried, strings) }) : ""}</span>
            </div>
          {/if}
          {#if projects.length > 0}
          <ul class="mini">
              {#each projects as [project, entry] (project)}
                {#each entry.items as item, index (index)}
                  <li>
                    <span class="mini-head">
                      <span class="mini-what" data-raw>{item.text}</span>
                      <span class="project" data-raw title={item.project}>{item.project}</span>
                    </span>
                    {#if item.why}<span class="mini-detail" data-raw>{item.why}</span>{/if}
                  </li>
                {/each}
                {#if entry.more > 0}
                  <li class="more-line">
                    <span class="project" data-raw>{project}</span>
                    <span>{strings.message("brief-offtracker-more", { n: entry.more })}</span>
                  </li>
                {/if}
              {/each}
          </ul>
          <p class="more-line note">{strings.message("brief-offtracker-note")}</p>
          {/if}
        </section>
      {/if}
    {/if}
  </div>
  {/if}
</div>

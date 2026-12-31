<script lang="ts">
  // The dailies (#479, F36): the story since the last note, the queue in the brief's order with «what it is about», one
  // question at a time in the memo's pane of #477, and the closing note. The story and «what it is about» are the
  // core's, as the tracker and the reports have them: no agent writes them. The decisions are the shell's, the brief's
  // own, so a task decided there is decided here, and never twice (#397/D10). Closing is a button that says it writes
  // the note; the end says what happened, after it happened (#439/D19, D28), and the next dailies start from that note
  // (#439/D23). Text of the tracker and of the reports is text, in elements marked data-raw (threat model §3.7).
  //
  // The story has the title of every task closed, ten a project and the others at one gesture (#965). After it comes what
  // the brief warns of: the cycles and the dependencies read in part, which the read has, and how many project folders are
  // to be fixed, from the brief's second phase (#450). That one takes long and is asked once the story is drawn: its line
  // is there from the start, so the queue does not move when it answers, and says so when the check was not done.
  import { onMount, tick, untrack } from "svelte";

  import type { AboutView, ClosedView, DailyView, IssueLinkView, MachineSectionsView, ReportView, SinceView, TaskView } from "../lib/bindings";
  import { byProject, type DailySource, type Discussed, deferred, pending, queue } from "../lib/daily.svelte";
  import type { Decisions, Done, Reading } from "../lib/decisions.svelte";
  import { isUnavailable } from "../lib/demo/unavailable";
  import type { Catalog } from "../lib/i18n";
  import ExternalLink from "../lib/content/ExternalLink.svelte";
  import { dailyHref, href, setupHref } from "../lib/route";
  import Memo from "./brief/Memo.svelte";

  interface Props {
    strings: Catalog;
    source: DailySource;
    /** The brief's second phase (#450), for the project folders to fix: the brief lists them, this screen counts them. */
    loadMachine: () => Promise<MachineSectionsView>;
    /** The decisions (#477): the brief's, the same rows. */
    decisions: Decisions;
    /** The tasks taken to a chat, kept by the shell. */
    discussed: Discussed;
    /** The task whose question is open (`#/daily/<n>`), or none for the story. */
    task?: number | null;
    /** Called once the dailies and the check of the folders, or the dailies' error, are in the DOM, and the question when
     * one is open. */
    onsettled?: () => void;
  }

  let { strings, source, loadMachine, decisions, discussed, task = null, onsettled }: Props = $props();

  /** The tasks closed that a project shows at first. */
  const CLOSED_SHOWN = 10;

  type State = { kind: "loading" } | { kind: "ready"; daily: DailyView } | { kind: "failed"; reason: string };
  let view: State = $state({ kind: "loading" });
  /** The project folders to fix: `count` is of folders, one a project, where the brief lists each of their warnings (#966). */
  type Folders = { kind: "checking" } | { kind: "ready"; count: number } | { kind: "failed" };
  let folders: Folders = $state({ kind: "checking" });
  /** Each read's number: an answer on the folders counts only for the read it follows. */
  let reads = 0;
  type Closing = { kind: "open" } | { kind: "closing" } | { kind: "closed"; closed: ClosedView } | { kind: "failed"; reason: string };
  let closing: Closing = $state({ kind: "open" });
  let screen: HTMLElement | undefined = $state();

  let tasks: TaskView[] = $derived.by(() => (view.kind === "ready" ? queue(view.daily.brief) : []));
  /** The read these dailies opened with: they stay as they were then, and what is asked after is in the next (#968). */
  let reading: Reading | null = $derived.by(() => (view.kind === "ready" ? { brief: view.daily.brief, began: Date.parse(view.daily.opened), still: true } : null));
  let waiting: TaskView[] = $derived(pending(tasks, decisions, reading));
  /** Decisions still in their seconds or being written: the note waits for them, so it says what was written (D28). */
  let busy: number = $derived(decisions.rows.filter((row) => row.state === "waiting" || row.state === "writing").length);

  let memoReady = false;

  function settle(): void {
    const drawn = view.kind === "failed" || (view.kind === "ready" && folders.kind !== "checking");
    if (drawn && (task === null || memoReady)) {
      onsettled?.();
    }
  }

  async function read(): Promise<void> {
    const mine = ++reads;
    view = { kind: "loading" };
    folders = { kind: "checking" };
    try {
      view = { kind: "ready", daily: await source.read() };
    } catch (error) {
      view = { kind: "failed", reason: String(error) };
    }
    await tick();
    settle();
    if (view.kind === "ready") {
      void readFolders(mine);
    }
  }

  async function readFolders(mine: number): Promise<void> {
    let answer: Folders;
    try {
      answer = { kind: "ready", count: new Set((await loadMachine()).dossier.map((warning) => warning.project)).size };
    } catch {
      answer = { kind: "failed" };
    }
    if (mine === reads) {
      folders = answer;
      await tick();
      settle();
    }
  }

  $effect(() => {
    void task;
    untrack(() => {
      memoReady = false;
      if (task === null) {
        void tick().then(settle);
      }
    });
  });

  /** A new question opens at its top, its title focused (#439/D15). */
  function memoDrawn(): void {
    memoReady = true;
    screen?.scrollTo({ top: 0 });
    screen?.querySelector<HTMLElement>("h1")?.focus({ preventScroll: true });
    settle();
  }

  function step(from: number, by: 1 | -1): number | null {
    const index = tasks.findIndex((entry) => entry.number === from);
    return index < 0 ? null : (tasks[index + by]?.number ?? null);
  }

  function remaining(besides: number): number | null {
    return waiting.find((entry) => entry.number !== besides)?.number ?? null;
  }

  function about(number: number): AboutView | null {
    return view.kind === "ready" ? (view.daily.about.find((entry) => entry.number === number) ?? null) : null;
  }

  function numbers(list: number[]): string {
    return list.map((number) => `#${number}`).join(", ");
  }

  function count(n: number): string {
    return new Intl.NumberFormat(strings.language).format(n);
  }

  /** An instant of a note in this computer's time, or a day alone (the start a week ago). */
  function when(at: string): string {
    const day = /^\d{4}-\d{2}-\d{2}$/.test(at);
    const date = new Date(day ? `${at}T00:00:00Z` : at);
    return day
      ? new Intl.DateTimeFormat(strings.language, { dateStyle: "medium", timeZone: "UTC" }).format(date)
      : new Intl.DateTimeFormat(strings.language, { dateStyle: "medium", timeStyle: "short" }).format(date);
  }

  /** The start the header tells: the newest note's, when one covers a project; else the day a week ago. */
  function start(daily: DailyView): SinceView | null {
    return daily.since.find((entry) => entry.note !== null && entry.note === daily.last_note) ?? daily.since[0] ?? null;
  }

  /** The minute the note's name carries, in this computer's time: the name stays in UTC (#474/V4). */
  function local(opened: string): string {
    return new Intl.DateTimeFormat(strings.language, { timeStyle: "short" }).format(new Date(`${opened.slice(0, 16)}:00Z`));
  }

  function kind(report: ReportView): string | null {
    const known = ["gate", "failed", "done", "proposal"];
    return report.kind === null ? null : known.includes(report.kind) ? strings.message(`report-${report.kind}`) : report.kind;
  }

  function choiceOf(row: Done): string {
    const outcome = row.decision === "answer" ? (row.option ? "option" : "words") : row.decision;
    return strings.message("brief-done-choice", { outcome, choice: row.option ?? "" });
  }

  function heldLine(row: Done): string {
    const left = decisions.left(row);
    if (row.state === "waiting" && left !== null) {
      return strings.message("toast-seconds", { s: left });
    }
    return row.state === "deferred" ? strings.message("memo-deferred") : strings.message(`brief-done-${row.state}`);
  }

  function first(): void {
    const next = waiting[0];
    if (next) {
      location.hash = dailyHref(next.number);
    }
  }

  async function close(): Promise<void> {
    if (busy > 0 || closing.kind === "closing") {
      return;
    }
    closing = { kind: "closing" };
    // The note says what is deferred, so from here on it is: no `z` leaves the note saying what was undone (#968).
    decisions.keepDeferrals();
    try {
      const closed = await source.close(deferred(tasks, decisions, reading), tasks.filter((entry) => discussed.has(entry.number)).map((entry) => entry.number));
      discussed.clear();
      closing = { kind: "closed", closed };
    } catch (error) {
      // The guided demo writes no note (#845): it says so in the catalog's words.
      closing = { kind: "failed", reason: isUnavailable(error) ? strings.message("demo-unavailable") : String(error) };
    }
    await tick();
    screen?.scrollTo({ top: 0 });
    screen?.querySelector<HTMLElement>("h1")?.focus({ preventScroll: true });
  }

  /** The next dailies, read anew: their story starts from the note just written (#439/D23). */
  async function again(): Promise<void> {
    closing = { kind: "open" };
    await read();
  }

  function synced(closed: ClosedView): string {
    switch (closed.sync) {
      case "pushed":
        return strings.message("daily-end-pushed");
      case "local_commit":
        return strings.message("daily-end-local", { reason: closed.reason ?? "" });
      case "no_remote":
        return strings.message("daily-end-noremote");
      case "nothing":
        return strings.message("daily-end-nothing-new");
      case "unavailable":
        return strings.message("daily-end-unavailable", { reason: closed.reason ?? "" });
    }
  }

  onMount(read);
</script>

{#snippet report(entry: ReportView)}
  <span class="daily-report">
    {#if entry.task !== null}<span class="issue">#{entry.task}</span>{/if}
    {#if kind(entry)}<span class="pill neutral" data-raw>{kind(entry)}</span>{/if}
    {#if entry.summary}<span data-raw>{entry.summary}</span>{:else}<span class="mono" data-raw>{entry.path}</span>{/if}
  </span>
{/snippet}

{#snippet closedTasks(list: IssueLinkView[])}
  <ul class="daily-closed">
    {#each list as issue (issue.number)}
      <li data-closed-task={issue.number}>
        {#if issue.url}<ExternalLink {strings} url={issue.url} text={`#${issue.number}`} mono />{:else}<span class="issue">#{issue.number}</span>{/if}
        <span class="daily-closed-title" data-raw>{issue.title}</span>
      </li>
    {/each}
  </ul>
{/snippet}

<div class="screen" data-daily={view.kind} aria-busy={view.kind === "loading"} bind:this={screen}>
  {#if closing.kind === "closed"}
    {@const closed = closing.closed}
    <header class="titlerow">
      <div class="titlerow-main">
        <h1 tabindex="-1">{strings.message("daily-end-title")}</h1>
        <p class="titlerow-sub">{strings.message("daily-end-sub", { n: closed.applied, left: closed.left })}</p>
      </div>
    </header>
    <section class="qgroup" data-closed={closed.sync}>
      <header class="qgroup-head"><h2>{strings.message("daily-end-file")}</h2></header>
      <p><span class="mono" data-raw>{closed.note}</span></p>
      <p role="status">{synced(closed)}</p>
      {#if closed.sha}<p class="note"><span>{strings.message("daily-end-commit")}</span> <span class="mono" data-raw>{closed.sha.slice(0, 12)}</span></p>{/if}
      <details class="daily-note">
        <summary>{strings.message("daily-end-text")}</summary>
        <pre class="memo-comment" data-raw>{closed.text}</pre>
      </details>
    </section>
    <div class="memo-actions">
      <button type="button" class="btn primary" onclick={again}>{strings.message("daily-new")}</button>
      <a class="btn" href={href("brief")}>{strings.message("daily-to-brief")}</a>
    </div>
  {:else if task !== null}
    {@const index = tasks.findIndex((entry) => entry.number === task)}
    {#if index >= 0}
      <p class="note daily-position">
        {strings.message("daily-position", { i: index + 1, total: tasks.length })} · {strings.message("daily-progress", { done: tasks.length - waiting.length, total: tasks.length })}
      </p>
    {/if}
    {#key task}
      <Memo
        {strings}
        {decisions}
        number={task}
        due={tasks.find((entry) => entry.number === task)?.due ?? null}
        {step}
        {remaining}
        {reading}
        onready={memoDrawn}
        back={{ href: href("daily"), label: "daily-back-story" }}
        address={dailyHref}
        finish={href("daily")}
        onward
        onedge={() => decisions.notify(strings.message("daily-last"))}
        ondiscuss={(number) => discussed.add(number)}
      />
    {/key}
  {:else}
    <header class="titlerow">
      <div class="titlerow-main">
        <h1 tabindex="-1">{strings.message("daily-title")}</h1>
        {#if view.kind === "loading"}
          <p class="titlerow-sub" role="status">{strings.message("daily-loading")}</p>
        {:else if view.kind === "ready"}
          {@const daily = view.daily}
          {@const from = start(daily)}
          <p class="titlerow-sub">
            {#if from && from.note !== null}
              {strings.message("daily-since", { n: daily.stories.length, when: when(from.at) })}
            {:else if from}
              {strings.message("daily-since-week", { date: when(from.at), n: daily.stories.length })}
            {/if}
          </p>
        {/if}
      </div>
    </header>

    {#if view.kind === "failed"}
      <div class="error-box" role="alert">
        <span class="alert-icon" aria-hidden="true"></span>
        <p><span>{strings.message("daily-error-lead")}</span> <span data-raw>{view.reason}</span></p>
        <button type="button" class="btn" onclick={read}>{strings.message("error-retry")}</button>
      </div>
    {:else if view.kind === "loading"}
      <div class="skeleton" aria-hidden="true"><div class="bar"></div><div class="bar"></div><div class="bar"></div></div>
    {:else}
      {@const daily = view.daily}
      <div class="queue">
        <section class="qgroup daily-story">
          <header class="qgroup-head">
            <h2>{strings.message("daily-story")}</h2>
            <span class="count">{count(daily.stories.length)}</span>
          </header>
          {#if daily.stories.length === 0}
            <p class="empty">{strings.message("daily-story-empty")}</p>
          {/if}
          {#each daily.stories as story (story.project)}
            <article class="daily-project">
              <h3><span class="project" data-raw>{story.project}</span> <span class="note">{strings.message("daily-story-since", { when: when(story.since) })}</span></h3>
              <ul class="mini">
                {#if story.closed.length > 0}
                  {@const others = story.closed.slice(CLOSED_SHOWN)}
                  <li>
                    <span>{strings.message("daily-closed", { n: story.closed.length })}:</span>
                    {@render closedTasks(story.closed.slice(0, CLOSED_SHOWN))}
                    {#if others.length > 0}
                      <details class="daily-closed-others">
                        <summary>{strings.message("daily-closed-others", { n: others.length })}</summary>
                        {@render closedTasks(others)}
                      </details>
                    {/if}
                  </li>
                {/if}
                {#each story.reports as entry (entry.path)}
                  <li>{@render report(entry)}</li>
                {/each}
                {#if story.changed > 0 || story.commits > 0 || story.decisions > 0}
                  <li class="note">
                    {strings.message("daily-changed", { n: story.changed })} · {strings.message("daily-commits", { n: story.commits })} · {strings.message("daily-decisions", { n: story.decisions })}
                  </li>
                {/if}
                {#if story.in_brief}
                  <li><span>{strings.message("daily-in-brief")}</span> <span data-raw>{story.in_brief}</span></li>
                {/if}
              </ul>
            </article>
          {/each}
          {#if daily.idle.length > 0}
            <p class="note"><span>{strings.message("daily-still")}</span> <span data-raw>{daily.idle.join(", ")}</span></p>
          {/if}
          {#each daily.unread as entry (entry.project)}
            <p class="note">
              <span>{strings.message("daily-unread")}</span> <span class="project" data-raw>{entry.project}</span>
              {#if entry.reason === null}<span>{strings.message("daily-unread-folder")}</span>{:else}<span data-raw>{entry.reason}</span>{/if}
            </p>
          {/each}
          {#if daily.brief.graph}
            {@const { cycles, truncated } = daily.brief.graph}
            <ul class="warnings">
              {#each cycles as cycle, index (index)}
                <li>{strings.message("brief-cycle", { reason: numbers(cycle) })}</li>
              {/each}
              {#if truncated.length > 0}<li>{strings.message("brief-truncated", { reason: numbers(truncated) })}</li>{/if}
            </ul>
          {/if}
          <p class="daily-folders" role="status" data-folders={folders.kind}>
            {#if folders.kind === "checking"}
              {strings.message("daily-warn-checking")}
            {:else if folders.kind === "failed" || folders.count > 0}
              {folders.kind === "failed" ? strings.message("daily-warn-unchecked") : strings.message("daily-warn-dossiers", { n: folders.count })}
              <a href={href("brief")}>{strings.message("daily-to-brief")}</a>
            {/if}
          </p>
        </section>

        <section class="qgroup daily-queue">
          <header class="qgroup-head">
            <h2>{strings.message("daily-queue")}</h2>
            <span class="count">{count(waiting.length)}</span>
          </header>
          {#if tasks.length === 0}
            <p class="empty">{strings.message("daily-queue-empty")}</p>
          {:else}
            {#if waiting.length > 0}
              <div class="memo-actions">
                <button type="button" class="btn primary" onclick={first}>{strings.message("daily-start", { n: waiting.length })}</button>
              </div>
            {/if}
            <ul class="qlist">
              {#each tasks as entry (entry.number)}
                {@const held = decisions.held(entry.number, reading)}
                {@const what = about(entry.number)}
                <li class="qrow daily-item" data-daily-item={entry.number} data-state={held?.state ?? (discussed.has(entry.number) ? "discussed" : "waiting")}>
                  <a class="qrow-top" href={dailyHref(entry.number)}>
                    <span class="issue">#{entry.number}</span>
                    <span class="qrow-title" data-raw>{entry.title}</span>
                    {#if held}
                      <span class="pill neutral">{held.state === "deferred" ? heldLine(held) : `${choiceOf(held)} · ${heldLine(held)}`}</span>
                    {:else if discussed.has(entry.number)}
                      <span class="pill neutral">{strings.message("daily-discussed")}</span>
                    {/if}
                  </a>
                  <div class="daily-about">
                    <span class="daily-about-label">{strings.message("daily-about")}</span>
                    {#if what?.goal}<span class="daily-clamp" data-raw>{what.goal}</span>{/if}
                    {#if what?.report}{@render report(what.report)}{/if}
                    {#if !what?.goal && !what?.report}<span class="note">{strings.message("daily-about-none")}</span>{/if}
                    {#if what?.url}<span class="daily-address"><ExternalLink {strings} url={what.url} mono /></span>{/if}
                  </div>
                </li>
              {/each}
            </ul>
          {/if}
        </section>

        {#if byProject(daily.brief, decisions, reading).length > 0}
          <section class="qgroup">
            <header class="qgroup-head"><h2>{strings.message("daily-per-project")}</h2></header>
            <table class="daily-table">
              <thead>
                <tr>
                  <th scope="col">{strings.message("daily-col-project")}</th>
                  <th scope="col">{strings.message("daily-col-waiting")}</th>
                  <th scope="col">{strings.message("daily-col-ready")}</th>
                  <th scope="col">{strings.message("daily-col-running")}</th>
                </tr>
              </thead>
              <tbody>
                {#each byProject(daily.brief, decisions, reading) as row (row.project)}
                  <tr>
                    <th scope="row"><span class="project" data-raw>{row.project || "—"}</span></th>
                    <td>{count(row.waiting)}</td>
                    <td>{count(row.ready)}</td>
                    <td>{count(row.running)}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </section>
        {/if}

        <section class="qgroup daily-close">
          <header class="qgroup-head"><h2>{strings.message("daily-close-title")}</h2></header>
          <p>{strings.message("daily-close-note")}</p>
          <details class="daily-note">
            <summary>{strings.message("daily-close-where")}</summary>
            <p class="note">{strings.message("daily-close-file", { name: daily.note, local: local(daily.opened) })}</p>
          </details>
          {#if !daily.home}
            <!-- #975: where the note goes and what to do. With no project at all the first idea makes the desk, one click away. -->
            <p class="note" role="status">{strings.message(daily.since.length === 0 ? "daily-close-home-first" : "daily-close-home")}</p>
          {:else if busy > 0}
            <p class="note" role="status">{strings.message("daily-close-wait", { n: busy })}</p>
          {:else if closing.kind === "closing"}
            <p class="note" role="status">{strings.message("daily-closing")}</p>
          {:else if closing.kind === "failed"}
            <div class="error-box" role="alert">
              <span class="alert-icon" aria-hidden="true"></span>
              <p><span>{strings.message("daily-close-failed")}</span> <span data-raw>{closing.reason}</span></p>
              <button type="button" class="btn" onclick={again}>{strings.message("daily-read-again")}</button>
            </div>
          {/if}
          <div class="memo-actions">
            <button type="button" data-close class={waiting.length === 0 ? "btn primary" : "btn"} disabled={!daily.home || busy > 0 || closing.kind === "closing"} onclick={close}>
              {strings.message("daily-close")}
            </button>
            {#if !daily.home && daily.since.length === 0}
              <a class="btn" href={setupHref("first")}>{strings.message("first-open")}</a>
            {/if}
          </div>
        </section>
      </div>
    {/if}
  {/if}
</div>

<script lang="ts">
  // A session on a task (#478; R10): in the host app, where the core hands over the folder and the prompt and stops;
  // without it, with no interface (the agent runs detached and its log and transcript are read here, with a button to
  // stop it) or in the system's terminal (the agent started there, the prompt on the clipboard). Nothing here is a
  // terminal (R09). A task a worker is at work on shows that worker and offers no second session (#439/D24); a session
  // shows the service it started with, whatever the principal is now (#439/D17). The back link returns where the page
  // was opened from. Text of the agents and the tracker sits in elements marked data-raw, never as markup (§3.7).
  import { onMount, tick } from "svelte";

  import ExternalLink from "../lib/content/ExternalLink.svelte";
  import type { SessionEntryView, SessionMode, SessionRecordView, SessionView, TranscriptSource } from "../lib/bindings";
  import type { Catalog } from "../lib/i18n";
  import { backHref, type From } from "../lib/route";
  import { POLL_MS, type SessionSource } from "../lib/session";

  interface Props {
    strings: Catalog;
    source: SessionSource;
    task: number;
    from: From | null;
    onsettled?: () => void;
  }

  let { strings, source, task, from, onsettled }: Props = $props();

  let view = $state<SessionView | null>(null);
  let failure: string | null = $state(null);
  let record = $state<SessionRecordView | null>(null);
  let opening: SessionMode | null = $state(null);
  let refused: string | null = $state(null);
  let reading: TranscriptSource = $state("log");
  let entries: SessionEntryView[] = $state([]);
  let cursor = 0;
  let stopping = $state(false);
  let marker = $derived(view ? "ready" : failure !== null ? "failed" : "loading");

  let timer: ReturnType<typeof setTimeout> | null = null;
  let gone = false;

  const BACK: Record<From, string> = {
    brief: "session-back-brief",
    daily: "session-back-daily",
    console: "session-back-console",
    idea: "session-back-idea",
  };

  /** The session the page shows: the one just opened or stopped, else the newest of the task. */
  let shown = $derived(record ?? view?.record ?? null);
  let live = $derived(shown?.state === "running");

  async function read(): Promise<void> {
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
    const session = shown;
    if (!session || session.mode !== "headless") {
      return;
    }
    // Every page there is, in turn; an answer for a source no longer chosen is dropped.
    const asked = reading;
    try {
      let page;
      do {
        page = await source.page(session.reference, asked, cursor);
        if (gone || asked !== reading) {
          return;
        }
        entries = [...entries, ...page.entries];
        cursor = page.next;
      } while (page.more);
      if (page.state !== session.state) {
        record = { ...session, state: page.state };
      }
    } catch (error) {
      refused = String(error);
    }
    if (!gone && shown?.state === "running") {
      timer = setTimeout(() => void read(), POLL_MS);
    }
  }

  function switchTo(next: TranscriptSource): void {
    if (next === reading) {
      return;
    }
    reading = next;
    entries = [];
    cursor = 0;
    void read();
  }

  async function open(mode: SessionMode): Promise<void> {
    opening = mode;
    refused = null;
    try {
      record = await source.open(task, mode);
      entries = [];
      cursor = 0;
      await read();
    } catch (error) {
      refused = String(error);
    }
    opening = null;
    await tick();
    document.getElementById("session-outcome")?.focus();
  }

  async function stop(): Promise<void> {
    const session = shown;
    if (!session) {
      return;
    }
    stopping = true;
    refused = null;
    try {
      record = await source.stop(session.reference);
      // What it wrote before the stop.
      await read();
    } catch (error) {
      refused = String(error);
    }
    stopping = false;
  }

  function started(at: string): string {
    const date = new Date(at);
    return Number.isNaN(date.getTime())
      ? at
      : date.toLocaleString(strings.language, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
  }

  onMount(() => {
    void source
      .view(task)
      .then(async (found) => {
        view = found;
        // The session asked for with the idea did not open: why, above the other ways.
        refused = found.refused;
        await read();
      })
      .catch((error: unknown) => (failure = String(error)))
      .finally(() => void tick().then(() => onsettled?.()));
    return () => {
      gone = true;
      if (timer !== null) {
        clearTimeout(timer);
      }
    };
  });
</script>

<div class="screen session" data-session={marker}>
  <header class="titlerow">
    <div class="titlerow-main">
      <h1 tabindex="-1">{strings.message("session-title")}</h1>
      <p class="titlerow-sub">
        <span class="mono">#{task}</span>
        {#if view}<span data-raw>{view.title}</span>{/if}
      </p>
    </div>
    <div class="titlerow-side">
      <a class="btn" href={backHref(from, task)}>{strings.message(from ? BACK[from] : "session-back")}</a>
    </div>
  </header>

  {#if failure !== null}
    <p class="note" role="alert">{strings.message("session-failed", { reason: failure })}</p>
  {:else if view}
    <dl class="session-facts">
      <dt>{strings.message("session-project")}</dt>
      <dd data-raw>{view.project ?? "—"}</dd>
      <dt>{strings.message("session-service")}</dt>
      <dd data-raw>{shown ? shown.service : view.principal}</dd>
      {#if view.url}
        <dt>{strings.message("session-issue")}</dt>
        <dd><ExternalLink {strings} url={view.url} mono /></dd>
      {/if}
    </dl>
    {#if shown && shown.service !== view.principal}
      <p class="note">{strings.message("session-service-kept", { service: view.principal })}</p>
    {/if}

    {#if refused !== null}
      <p class="note" role="alert" id="session-outcome" tabindex="-1">{strings.message("session-failed", { reason: refused })}</p>
    {/if}

    {#if view.busy}
      <section class="qgroup session-panel" aria-labelledby="session-busy">
        <h2 id="session-busy">{strings.message("session-busy-title")}</h2>
        <p>{strings.message("session-busy")}</p>
      </section>
    {:else if shown && (live || shown.state === "unheld" || (shown.mode === "headless" && entries.length > 0))}
      <section class="qgroup session-run" aria-labelledby="session-run">
        <div class="session-run-head">
          <h2 id="session-run">{strings.message(`session-state-${shown.state}`)}</h2>
          <span class="note">{strings.message("session-started", { at: started(shown.started) })}</span>
          <div class="seg" role="group" aria-label={strings.message("session-run-view")}>
            {#each ["log", "transcript"] as const as which (which)}
              <button
                type="button"
                class="seg-item"
                class:on={reading === which}
                aria-pressed={reading === which}
                disabled={which === "transcript" && !shown.transcript}
                onclick={() => switchTo(which)}>{strings.message(`session-run-${which}`)}</button
              >
            {/each}
          </div>
          {#if live}
            <button class="btn" type="button" onclick={stop} disabled={stopping}>{strings.message("session-run-stop")}</button>
          {/if}
        </div>
        {#if shown.state === "unheld"}<p class="note">{strings.message("session-unheld")}</p>{/if}
        {#if shown.reason}<p class="note" data-raw>{shown.reason}</p>{/if}
        <p class="note session-author">{strings.message("session-run-by-agent")}</p>
        {#if entries.length === 0}
          <p class="empty">{strings.message("session-run-empty")}</p>
        {:else}
          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          <!-- A list that scrolls: the keyboard reaches it to scroll it, as the moviola's list of moments. -->
          <ol class="session-entries" tabindex="0" aria-label={strings.message(`session-run-${reading}`)}>
            {#each entries as entry, index (index)}
              <li class="session-entry kind-{entry.kind}">
                <span class="session-kind">{strings.message(`session-kind-${entry.kind}`)}</span>
                <pre class="session-text" data-raw>{entry.text}</pre>
              </li>
            {/each}
          </ol>
        {/if}
        <p class="note">{strings.message("session-run-note")}</p>
      </section>
    {/if}
    {#if !view.busy && shown && shown.state === "opened"}
      <section class="qgroup session-panel" aria-labelledby="session-opened" id="session-outcome" tabindex="-1">
        <h2 id="session-opened">{strings.message(shown.mode === "host" ? "session-host-state" : "session-terminal-title")}</h2>
        {#if shown.mode === "host"}
          <p>{strings.message("session-host-opened")}</p>
        {:else if shown.command}
          <p>{strings.message("session-terminal-start")}</p>
          <pre class="session-command" data-raw>{shown.command}</pre>
        {:else}
          <p>{strings.message("session-terminal-opened")}</p>
        {/if}
        {#if shown.reason}<p class="note" data-raw>{shown.reason}</p>{/if}
      </section>
    {/if}
    {#if !view.busy && !live && !view.folder}
      <p class="note">{strings.message("session-no-folder")}</p>
    {:else if !view.busy && !live}
      {#if view.host}
        <section class="qgroup session-panel" aria-labelledby="session-host">
          <h2 id="session-host">{strings.message("session-host-title")}</h2>
          <p>{strings.message("session-host-body")}</p>
          <div class="session-actions">
            <button class="btn primary" type="button" disabled={opening !== null} onclick={() => open("host")}
              >{strings.message("session-host-open")}</button
            >
          </div>
          <p class="note">{strings.message("session-host-boundary")}</p>
        </section>
      {:else if !view.deepen}
        <p class="note">{strings.message("session-nohost-notice")}</p>
        <section class="qgroup session-panel" aria-labelledby="session-headless">
          <h2 id="session-headless">{strings.message("session-headless-title")}</h2>
          <p>{strings.message("session-headless-body")}</p>
          <div class="session-actions">
            <button class="btn primary" type="button" disabled={opening !== null} onclick={() => open("headless")}
              >{strings.message("session-headless-start")}</button
            >
          </div>
        </section>
      {/if}
      <section class="qgroup session-panel" aria-labelledby="session-terminal">
        <h2 id="session-terminal">{strings.message("session-terminal-title")}</h2>
        <p>{strings.message("session-terminal-body")}</p>
        <div class="session-actions">
          <button class="btn" type="button" disabled={opening !== null} onclick={() => open("terminal")}
            >{strings.message("session-terminal-open")}</button
          >
        </div>
      </section>
    {/if}

    <section class="qgroup session-panel" aria-labelledby="session-prompt">
      <h2 id="session-prompt">{strings.message("session-prompt-title")}</h2>
      <p class="session-prompt" data-raw>{view.prompt}</p>
    </section>
  {/if}
</div>

<script lang="ts">
  // The first project (#846): the way out of the guided setup for whoever has no project yet, in the setup's own room.
  // Three questions, then what will be created and where, all on the screen before the system's window asks for a yes.
  // The core reads the tracker, chooses nothing by itself, opens the folder picker and keeps the folder: this screen
  // sends the three answers and never a path. When something stops half way it says what is there and what is not, and
  // the same button goes on from there. With a project on the tracker already, it hands over to «Leave an idea».
  import { onMount, tick } from "svelte";

  import type { FirstAnswers, FirstProjectAnswer, FirstProjectView, IdeaView } from "../lib/bindings";
  import type { Catalog } from "../lib/i18n";
  import { IDEA_FROM_SETUP, sessionHref, setupHref } from "../lib/route";
  import type { SetupSource } from "../lib/setup";

  interface Props {
    strings: Catalog;
    source: SetupSource;
    /** The three answers: the setup keeps them, so a step back and forth loses no word. */
    answers: FirstAnswers;
    /** Says `text` in the setup's status line, for a screen reader. */
    say: (text: string) => void;
    /** Called once the tracker's answer, or its error, is in the DOM. */
    onsettled?: (() => void) | undefined;
  }

  let { strings, source, answers = $bindable(), say, onsettled }: Props = $props();

  /** The most the three answers may weigh, in bytes of UTF-8: the core's cap on an idea, less its own words. */
  const MAX_BYTES = 16_000;

  let view = $state<FirstProjectView | null>(null);
  let failed = $state<string | null>(null);
  let busy = $state<"reading" | "choosing" | "starting" | null>("reading");
  /** How the last start ended, when it did not go on to the session. */
  let ended = $state<{ kind: "declined" | "changed" | "stopped" | "failed"; reason: string | null } | null>(null);
  let left = $state<{ idea: IdeaView; warnings: string[] } | null>(null);

  const bytes = (words: string): number => new TextEncoder().encode(words).length;
  const tooLong = $derived(bytes(answers.work) + bytes(answers.delegate) + bytes(answers.name) > MAX_BYTES);
  const empty = $derived(answers.work.trim() === "");
  const waiting = $derived(busy !== null || empty || tooLong);
  const note = $derived(
    busy === "starting"
      ? strings.message("first-starting")
      : tooLong
        ? strings.message("first-too-long", { max: MAX_BYTES })
        : strings.message(empty ? "first-work-empty" : "first-confirm-note"),
  );

  /** Another project is there: the idea goes to it. In place of this address, so Back does not come here again. */
  function toTheIdea(): void {
    location.replace(IDEA_FROM_SETUP);
  }

  async function look(): Promise<void> {
    busy = "reading";
    say(strings.message("first-reading"));
    try {
      const answer = await source.first({ kind: "look" });
      failed = null;
      if (answer.view.standing === "exists") {
        toTheIdea();
        return;
      }
      view = answer.view;
      say(strings.message("first-read-done"));
    } catch (error) {
      failed = String(error);
      say(`${strings.message("first-read-failed")} ${failed}`);
    } finally {
      busy = null;
    }
    await tick();
    onsettled?.();
  }

  async function choose(): Promise<void> {
    if (busy !== null) return;
    busy = "choosing";
    try {
      const answer = await source.first({ kind: "choose_folder" });
      if (answer.view.folder !== view?.folder) {
        say(strings.message("first-folder-now", { path: answer.view.folder ?? "" }));
      }
      view = answer.view;
    } catch (error) {
      ended = { kind: "failed", reason: String(error) };
    } finally {
      busy = null;
    }
  }

  async function start(): Promise<void> {
    if (waiting || view?.standing !== "ready") return;
    busy = "starting";
    ended = null;
    say(strings.message("first-starting"));
    let answer: FirstProjectAnswer | null = null;
    try {
      answer = await source.first({ kind: "start", ...answers });
      view = answer.view;
    } catch (error) {
      ended = { kind: "failed", reason: String(error) };
    } finally {
      busy = null;
    }
    if (answer?.view.standing === "exists") {
      toTheIdea();
      return;
    }
    if (answer?.outcome === "done" && answer.idea) {
      const warnings = [...answer.warnings, ...(answer.idea.warning ? [answer.idea.warning] : [])];
      answers = { work: "", delegate: "", name: "" };
      if (warnings.length === 0) {
        location.hash = sessionHref(answer.idea.number, "brief");
        return;
      }
      left = { idea: answer.idea, warnings };
    } else if (answer && answer.outcome !== "shown" && answer.outcome !== "done") {
      ended = { kind: answer.outcome, reason: answer.reason };
    }
    await tick();
    const outcome = document.getElementById("first-outcome");
    say(outcome?.innerText ?? "");
    outcome?.focus();
  }

  onMount(() => {
    void look();
  });
</script>

{#snippet mark(done: boolean, text: string)}
  <li class="check" data-done={done}>
    <span class="check-mark {done ? 'ok' : 'todo'}" aria-hidden="true">{done ? "✓" : "!"}</span>
    <span class="check-body">{text}</span>
  </li>
{/snippet}

<h1 tabindex="-1">{strings.message("first-title")}</h1>
{#if left}
  <section class="first-ended" id="first-outcome" tabindex="-1" data-first-ended="done">
    <p class="notice ok">{strings.message("first-left", { n: left.idea.number })}</p>
    <p>{strings.message("first-left-warnings")}</p>
    <ul class="first-raw">
      {#each left.warnings as warning, index (index)}<li data-raw>{warning}</li>{/each}
    </ul>
  </section>
  <footer class="setup-foot">
    <span class="setup-note"></span>
    <a class="btn primary" data-primary href={sessionHref(left.idea.number, "brief")}>{strings.message("idea-session")}</a>
  </footer>
{:else}
  <p class="lead">{strings.message("first-lead")}</p>
  {#if busy === "reading" && view === null}
    <p class="note">{strings.message("first-reading")}</p>
  {/if}
  {#if failed !== null}
    <p class="warning">{strings.message("first-read-failed")} <span data-raw>{failed}</span></p>
    <p><button type="button" class="btn" data-again aria-disabled={busy !== null ? "true" : undefined} onclick={() => void look()}>{strings.message("setup-retry")}</button></p>
  {/if}
  {#if view && view.standing !== "ready"}
    <p class="warning" data-first-standing={view.standing}>
      {view.standing === "no_desk" ? strings.message("first-no-desk") : strings.message("first-desk-unusable", { desk: view.desk ?? "" })}
    </p>
    <p><a class="btn" href={setupHref("tracker")}>{strings.message("first-to-tracker")}</a></p>
  {:else if view}
    <div class="first-form" role="group" aria-label={strings.message("first-title")} data-first-standing="ready">
      <div class="idea-field">
        <label for="first-work">{strings.message("first-work")}</label>
        <textarea id="first-work" rows="4" bind:value={answers.work} readonly={busy === "starting"} aria-describedby="first-work-hint" aria-invalid={tooLong}></textarea>
        <span class="note" id="first-work-hint">{strings.message("first-work-hint")}</span>
      </div>
      <div class="idea-field">
        <label for="first-delegate">{strings.message("first-delegate")} <span class="faint">({strings.message("first-optional")})</span></label>
        <textarea id="first-delegate" rows="3" bind:value={answers.delegate} readonly={busy === "starting"}></textarea>
      </div>
      <div class="idea-field">
        <label for="first-name">{strings.message("first-name")} <span class="faint">({strings.message("first-optional")})</span></label>
        <input id="first-name" class="field" type="text" maxlength="120" autocomplete="off" bind:value={answers.name} readonly={busy === "starting"} aria-describedby="first-name-hint" />
        <span class="note" id="first-name-hint">{strings.message("first-name-hint")}</span>
      </div>
    </div>

    <section aria-labelledby="first-plan">
      <h2 id="first-plan">{strings.message(view.project === null ? "first-plan-title" : "first-plan-title-there")}</h2>
      <dl class="first-plan">
        <dt>{strings.message("first-plan-project")}</dt>
        <dd data-first-plan="project">
          {view.project === null
            ? strings.message("first-plan-project-text", { repo: view.tracker ?? "", desk: view.desk ?? "" })
            : strings.message("first-plan-project-there", { repo: view.tracker ?? "", desk: view.desk ?? "", n: view.project })}
        </dd>
        <dt>{strings.message("first-plan-folder")}</dt>
        <dd data-first-plan="folder">
          {strings.message(view.folder_ready ? "first-plan-folder-ready" : "first-plan-folder-text")}
          <span class="first-path" data-raw>{view.folder}</span>
          {#if view.project === null}
            <span class="first-choose">
              <button type="button" class="btn" data-first-choose aria-disabled={busy !== null ? "true" : undefined} aria-describedby="first-folder-hint" onclick={choose}>{strings.message("first-folder-choose")}</button>
              <span class="note" id="first-folder-hint">{strings.message("first-folder-hint")}</span>
            </span>
          {/if}
        </dd>
        <dt>{strings.message("first-plan-idea")}</dt>
        <dd data-first-plan="idea">{strings.message("first-plan-idea-text")}</dd>
        {#if view.host}
          <dt>{strings.message("first-plan-host")}</dt>
          <dd data-first-plan="host">{strings.message("first-plan-host-text")}</dd>
        {:else}
          <dt>{strings.message("first-plan-terminal")}</dt>
          <dd data-first-plan="terminal">{strings.message("first-plan-terminal-text")}</dd>
        {/if}
      </dl>
    </section>

    {#if ended}
      <section class="first-ended" id="first-outcome" tabindex="-1" data-first-ended={ended.kind}>
        {#if ended.kind === "stopped"}
          <p class="warning">{strings.message(view.project === null ? "first-stopped-nothing" : "first-stopped")}</p>
          <ul class="checks">
            {@render mark(view.project !== null, view.project === null ? strings.message("first-todo-project") : strings.message("first-done-project", { desk: view.desk ?? "", n: view.project }))}
            {@render mark(view.folder_ready, strings.message(view.folder_ready ? "first-done-folder" : "first-todo-folder"))}
            {@render mark(false, strings.message("first-todo-idea"))}
          </ul>
          {#if ended.reason}<p class="faint first-raw" data-raw>{ended.reason}</p>{/if}
        {:else}
          <p class="warning">{ended.kind === "failed" ? strings.message("first-failed", { reason: ended.reason ?? "" }) : strings.message(`first-${ended.kind}`)}</p>
        {/if}
      </section>
    {/if}
  {/if}
  <footer class="setup-foot">
    <a class="btn" href={setupHref("finish")}>{strings.message("setup-back")}</a>
    {#if view?.standing === "ready"}
      <span class="setup-note" id="first-note">{note}</span>
      <button type="button" class="btn primary" data-primary aria-disabled={waiting ? "true" : undefined} aria-describedby="first-note" onclick={start}>{strings.message(ended?.kind === "stopped" ? "first-again" : "first-start")}</button>
    {/if}
  </footer>
{/if}

<script lang="ts">
  // The guided setup (#483): the first minute after installing, in the prototype's six steps, as a room of its own
  // with no sidebar. It writes nothing before the user has seen the list: the core reads the state and keeps it, and
  // each write is one value of a closed list that the core asks about in the system's own window first. The programs
  // and the principal are the settings' own areas, so each has one way to change.
  import { tick, untrack } from "svelte";

  import type { Density, LanguageTag, ProgramsView, Settings as Saved, SettingsChange, SetupAnswer, SetupItemView, SetupStep, SetupView } from "../lib/bindings";
  import ExternalLink from "../lib/content/ExternalLink.svelte";
  import type { Catalog } from "../lib/i18n";
  import type { LeversSource } from "../lib/levers";
  import type { Look } from "../lib/look";
  import { SETUP_STEPS, type SetupPage, type SetupStepId, setupHref } from "../lib/route";
  import { DESK_MAX, ghCommand, itemsIn, leftToTheCommandLine, missingText, reasons, type SetupSource, stepOf } from "../lib/setup";
  import LanguageSwitch from "../shell/LanguageSwitch.svelte";
  import FirstProject from "./FirstProject.svelte";
  import Programs from "./settings/Programs.svelte";
  import Services from "./settings/Services.svelte";

  interface Props {
    strings: Catalog;
    catalogFor: (language: LanguageTag) => Catalog;
    product: string;
    /** The step, or the first project (#846), which the last step opens. */
    step: SetupPage;
    look: Look;
    onlook: (change: Partial<Look>) => void;
    onlanguage: (language: LanguageTag) => void;
    source: SetupSource;
    /** The settings' areas the setup shows: the programs, and the agents' services with the principal. */
    levers: LeversSource | null;
    save: (change: SettingsChange) => Promise<Saved>;
    /** This machine had a tracker's configuration at start: the setup may be left before its end, back to the app. */
    configured?: boolean;
    /** Where gh is downloaded, for a machine without it (#820): the address is the core's. */
    ghUrl?: string | null;
    /** Opens the guided demo on a sample project (#845), from the last step, beside the way to the control room. */
    ondemo?: (() => void) | null;
    /** The setup's main element, for the shell's focus and skip link. */
    main?: HTMLElement | undefined;
    onsettled?: (() => void) | undefined;
  }

  let { strings, catalogFor, product, step, look, onlook, onlanguage, source, levers, save, configured = true, ghUrl = null, ondemo = null, main = $bindable(), onsettled }: Props = $props();

  const READS: readonly SetupStepId[] = ["github", "tracker", "services", "finish"];
  const SCOPES: readonly SetupItemView["scope"][] = ["environment", "tracker", "local", "manual"];
  const DENSITIES: { density: Density; key: string }[] = [
    { density: "compact", key: "setup-density-often" },
    { density: "comfortable", key: "setup-density-sometimes" },
  ];

  let view = $state<SetupView | null>(null);
  let reading = $state(false);
  let failed = $state<string | null>(null);
  // The desk project's id: the catalog's suggestion, in the language of the read, until the user writes another.
  let desk = $state(untrack(() => strings.message("setup-desk-suggested")));
  let deskTyped = $state(false);
  let programs = $state<ProgramsView | null>(null);
  let programsKey = $state(0);
  let running = $state<SetupStep | null>(null);
  let said = $state<{ outcome: SetupAnswer["outcome"]; text: string } | null>(null);
  /** What the status line says to a screen reader: that a read or a write is under way, then how it ended. */
  let announce = $state("");

  /** The three answers of the first project: kept here, so a way back to the last step loses no word. */
  let first = $state({ work: "", delegate: "", name: "" });

  /** The step the rail marks: the first project belongs to the last one. */
  const railStep = $derived<SetupStepId>(step === "first" ? "finish" : step);
  const at = $derived(SETUP_STEPS.indexOf(railStep));
  const ghFound = $derived(programs === null ? null : programs.programs.some((row) => row.name === "gh" && row.state !== "not_found"));
  const current = $derived(stepOf(view, railStep));
  /** A read or a write is under way: the step stays on the page, and its actions wait. */
  const busy = $derived(reading || running !== null);
  /** The plan on the screen was read with another desk project than the field now holds. */
  const stale = $derived(view !== null && view.desk !== null && desk.trim() !== view.desk);
  /** The setup may be left before its end once the app works without it: a tracker's configuration was there at start,
   * or the tracker's step has written it. Settings › General opens the setup again (#483/V12). */
  const canLeave = $derived(configured || (stepOf(view, "tracker")?.done ?? false));
  /** The footer's words while the core is at work, in place of its own. */
  const busyNote = $derived(reading ? strings.message("setup-reading") : running !== null ? strings.message("setup-running") : null);

  /**
   * Keeps the focus through a read or a write. What held it keeps it; when it is gone («Check again» once the step is
   * done, the apply button once the plan is applied, «Read again» once the read works), the focus goes to the step's
   * way on, or to its heading, and never falls to the page. A focus the user moved meanwhile stays where they put it.
   */
  function holdFocus(): () => Promise<void> {
    const before = document.activeElement;
    const held = before instanceof HTMLElement && main?.contains(before) === true ? before : null;
    return async () => {
      await tick();
      const now = document.activeElement;
      if (held === null || (now !== null && now !== document.body)) return;
      if (held.isConnected) {
        held.focus({ preventScroll: true });
        return;
      }
      const onward = main?.querySelector<HTMLElement>('[data-primary]:not([disabled]):not([aria-disabled="true"])');
      (onward ?? main?.querySelector<HTMLElement>("h1"))?.focus();
    };
  }

  /** Reads the state; without a desk project first, so the installed copies' one holds, and with the suggestion only
   * when the skill needs one. What failed before stays on the page until the read ends, with its «Read again». */
  async function read(given: string | null): Promise<void> {
    reading = true;
    announce = strings.message("setup-reading");
    try {
      let next = await source.status(given);
      if (given === null && next.needs_desk) {
        if (!deskTyped) desk = strings.message("setup-desk-suggested");
        next = await source.status(desk);
      }
      // An id no project can have, in the skill's copies: said, never replaced. The field waits for the owner's own.
      if (next.desk_unusable !== null && !deskTyped) desk = "";
      view = next;
      failed = null;
      announce = strings.message("setup-read-done");
    } catch (error) {
      failed = String(error);
      announce = `${strings.message("setup-read-failed")} ${failed}`;
    } finally {
      reading = false;
    }
  }

  async function arrive(to: SetupPage): Promise<void> {
    said = null;
    announce = "";
    if (to === "first") {
      return; // It reads the tracker itself, and says when it has drawn.
    }
    if (READS.includes(to) && view === null && !reading) {
      await read(null);
    }
    if (to === "tools" && levers) {
      return; // The programs' area says when it has drawn.
    }
    await tick();
    onsettled?.();
  }

  $effect(() => {
    const to = step;
    untrack(() => void arrive(to));
  });

  // Another language: the plan's words and the labels it would create are the read's, so the state is read again.
  let language = untrack(() => strings.language);
  $effect(() => {
    if (strings.language !== language) {
      language = strings.language;
      untrack(() => {
        view = null;
      });
    }
  });

  async function again(): Promise<void> {
    if (busy) return;
    said = null;
    const restore = holdFocus();
    await read(view?.desk ?? null);
    await restore();
    onsettled?.();
  }

  async function changeDesk(): Promise<void> {
    if (busy) return;
    said = null;
    deskTyped = true;
    const restore = holdFocus();
    await read(desk.trim());
    await restore();
  }

  /** The tools' «Check again»: the programs' area reads again, and says it in `onview`. */
  let toolsFocus: (() => Promise<void>) | null = null;
  function recheckTools(): void {
    toolsFocus = holdFocus();
    programsKey += 1;
  }

  function outcomeText(answer: SetupAnswer): string {
    switch (answer.outcome) {
      case "done":
        return strings.message("setup-run-done");
      case "nothing":
        return strings.message("setup-run-nothing");
      case "declined":
        return strings.message("setup-run-declined");
      case "changed":
        return strings.message("setup-run-changed");
      case "blocked":
        return strings.message("setup-run-blocked");
      case "failed":
        return strings.message("setup-run-failed", { reason: answer.reason ?? "" });
    }
  }

  /** Runs `which`, then goes to `next` when it wrote, or had nothing to write. The plan is applied only as the screen
   * shows it: not while the field names another desk project, nor after a read that failed. */
  async function run(which: SetupStep, next: SetupStepId | null): Promise<void> {
    if (busy || (which === "apply_plan" && (stale || failed !== null))) return;
    running = which;
    said = null;
    announce = strings.message("setup-running");
    const restore = holdFocus();
    let moved = false;
    try {
      const answer = await source.run(which);
      view = answer.view;
      said = { outcome: answer.outcome, text: outcomeText(answer) };
      if (next !== null && (answer.outcome === "done" || answer.outcome === "nothing")) {
        moved = true;
        location.hash = setupHref(next);
      }
    } catch (error) {
      said = { outcome: "failed", text: strings.message("setup-run-failed", { reason: String(error) }) };
    } finally {
      running = null;
    }
    announce = saidText();
    // The shell puts the focus on the next step's heading.
    if (!moved) await restore();
  }

  /** What a step's answer says on the screen: the plan applied and read again, or the answer's own words. */
  function saidText(): string {
    if (said === null) return "";
    return said.outcome === "done" && step === "tracker" && current?.done ? strings.message("setup-tracker-applied", { n: view?.items.length ?? 0 }) : said.text;
  }

  function owner(): string {
    return view?.tracker?.repo.split("/")[0] ?? "";
  }

  function repo(): string {
    return view?.tracker?.repo.split("/").slice(1).join("/") ?? "";
  }

  /** The command line that does what the guided setup leaves to it (#928/V4), always on the tracker the plan is for:
   * `init apply`, with the Project's title when the configured one is another, and the desk project when given;
   * `init derive --overwrite` only when the local configuration alone says something else. */
  function commandLine(): string {
    if (!view) return "";
    const missing = view.steps.flatMap((s) => s.missing);
    const tracker = ` --owner ${owner()} --repo ${repo()}`;
    const other = missing.some((m) => m.kind === "other_tracker");
    if (!other && missing.some((m) => m.kind === "local_different")) {
      return `${product} init derive${tracker} --overwrite`;
    }
    const title = other ? ` --project-title "${strings.message("setup-cli-title")}"` : "";
    const desk = view.desk ? ` --desk-project ${view.desk}` : "";
    return `${product} init apply${tracker}${title}${desk}`;
  }

  const ghItem = $derived(view?.items.find((item) => item.scope === "environment") ?? null);
  const signInCommand = $derived(ghItem && ghItem.outcome !== "present" ? ghCommand(ghItem.detail) : null);
  const applyLabel = $derived(
    view === null
      ? ""
      : view.writes.length > 0
        ? strings.message("setup-tracker-apply", { n: view.writes.length })
        : strings.message(view.places.some((place) => place.kind === "folder") ? "setup-tracker-apply-local" : "setup-tracker-apply-config"),
  );
  const toApply = $derived(view !== null && view.can_apply && view.places.length > 0);
  const viewsItem = $derived(view?.items.find((item) => item.scope === "manual") ?? null);
  /** The items applying would create, update or install: what the lead counts. */
  const toDo = $derived(view?.items.filter((item) => item.action === "create" || item.action === "update" || item.action === "install").length ?? 0);

  function pill(outcome: SetupItemView["outcome"]): string {
    return { present: "positive", missing: "neutral", different: "accent", error: "negative" }[outcome];
  }
</script>

<div class="setup" data-setup={reading ? "reading" : failed !== null ? "failed" : view ? "ready" : "idle"} data-step={step}>
  <aside class="setup-side">
    <span class="setup-mark" data-raw>{product}</span>
    <ol class="rail" aria-label={strings.message("setup-steps")}>
      {#each SETUP_STEPS as id, index (id)}
        {@const done = index < at || (stepOf(view, id)?.done ?? false)}
        <li class:now={index === at} class:done aria-current={index === at ? "step" : undefined}>
          <span class="rail-mark" aria-hidden="true">{done && index !== at ? "✓" : index + 1}</span>
          {#if index <= at}
            <a href={setupHref(id)}>{strings.message(`setup-step-${id}`)}</a>
          {:else}
            <span>{strings.message(`setup-step-${id}`)}</span>
          {/if}
        </li>
      {/each}
    </ol>
  </aside>
  <main class="setup-main" id="main" tabindex="-1" bind:this={main}>
    <div class="setup-col">
      <!-- Always in the page, so a screen reader hears each change of its words: a read or a write under way, then
           how it ended. Sighted users see the same in the step's footer. -->
      <p class="visually-hidden" role="status" data-setup-status>{announce}</p>
      {#if step === "welcome"}
        <h1 tabindex="-1">{strings.message("setup-welcome-title")}</h1>
        <p class="lead">{strings.message("setup-welcome-lead")}</p>
        <section class="field-group" aria-labelledby="setup-language">
          <h2 id="setup-language" class="field-label">{strings.message("setup-language")}</h2>
          <LanguageSwitch {strings} {catalogFor} name="setup-language" labelledby="setup-language" {onlanguage} />
        </section>
        <section class="field-group" aria-labelledby="setup-density">
          <h2 id="setup-density" class="field-label">{strings.message("setup-density-question")}</h2>
          <div class="choices" role="radiogroup" aria-labelledby="setup-density">
            {#each DENSITIES as choice (choice.density)}
              <label class="choice">
                <input type="radio" name="setup-density" value={choice.density} checked={look.density === choice.density} onchange={() => onlook({ density: choice.density })} />
                <span>{strings.message(choice.key)}</span>
              </label>
            {/each}
          </div>
          <p class="note">{strings.message("setup-density-help")}</p>
        </section>
        <ul class="promises">
          <li>{strings.message("setup-promise-time")}</li>
          <li>{strings.message("setup-promise-nowrite")}</li>
          <li>{strings.message("setup-promise-secrets")}</li>
        </ul>
        <footer class="setup-foot">
          <span></span>
          <span class="setup-note"></span>
          <a class="btn primary" data-primary href={setupHref("tools")}>{strings.message("setup-begin")}</a>
        </footer>
      {:else if step === "tools"}
        <h1 tabindex="-1">{strings.message("setup-tools-title")}</h1>
        <p class="lead">{strings.message(ghFound === false ? "setup-tools-lead-missing" : "setup-tools-lead")}</p>
        {#if levers}
          {#key programsKey}
            <Programs
              {strings}
              source={levers}
              onview={(read) => {
                programs = read;
                // A program confirmed here changes what gh may do: the state is read again at the next step.
                view = null;
                void toolsFocus?.();
                toolsFocus = null;
              }}
              ondrawn={() => onsettled?.()}
            />
          {/key}
        {/if}
        {#if ghFound === false}
          <p class="warning">{strings.message("setup-tools-gh-where")}</p>
          {#if ghUrl}<p><ExternalLink {strings} url={ghUrl} text={strings.message("setup-tools-gh-open")} raw={false} /></p>{/if}
          <p><button type="button" class="btn quiet" onclick={recheckTools}>{strings.message("setup-tools-recheck")}</button></p>
        {/if}
        <p class="note">{strings.message("setup-tools-codex")}</p>
        <footer class="setup-foot">
          <a class="btn" href={setupHref("welcome")}>{strings.message("setup-back")}</a>
          <span class="setup-note">{ghFound === false ? strings.message("setup-tools-blocked") : ""}</span>
          {#if ghFound === false}
            <button type="button" class="btn primary" data-primary disabled>{strings.message("setup-next")}</button>
          {:else}
            <a class="btn primary" data-primary href={setupHref("github")}>{strings.message("setup-next")}</a>
          {/if}
        </footer>
      {:else if step === "first"}
        <FirstProject {strings} {source} bind:answers={first} say={(text) => (announce = text)} {onsettled} />
      {:else}
        {#if step === "github"}
          <h1 tabindex="-1">{strings.message("setup-github-title")}</h1>
          <p class="lead">{strings.message(current?.done ? "setup-github-done" : "setup-github-lead")}</p>
        {:else if step === "tracker"}
          <h1 tabindex="-1">{strings.message("setup-tracker-title")}</h1>
        {:else if step === "services"}
          <h1 tabindex="-1">{strings.message("setup-services-title")}</h1>
          <p class="lead">{strings.message("setup-services-lead")}</p>
        {:else}
          <h1 tabindex="-1">{strings.message(current?.done ? "setup-finish-title" : "setup-finish-title-pending")}</h1>
          <p class="lead">{strings.message(current?.done ? "setup-finish-lead" : "setup-finish-lead-pending")}</p>
        {/if}

        {#if reading && view === null}
          <p class="note">{strings.message("setup-reading")}</p>
        {/if}
        {#if failed !== null}
          <p class="warning">{strings.message("setup-read-failed")} <span data-raw>{failed}</span></p>
          <p><button type="button" class="btn" aria-disabled={busy ? "true" : undefined} onclick={again}>{strings.message("setup-retry")}</button></p>
        {/if}

        <!-- The step stays on the page while the core reads again: the focus stays where it was. -->
        {#if view}
          {#if step === "github"}
            {#if ghItem && ghItem.outcome === "present"}
              <ul class="checks">
                <li class="check">
                  <span class="check-mark ok" aria-hidden="true">✓</span>
                  <span class="check-body"><b>{strings.message("setup-github-account")}</b><span class="faint" data-raw>{ghItem.detail}</span></span>
                </li>
              </ul>
            {/if}
            {#each reasons(view, current) as missing, index (index)}
              {@const words = missingText(missing, strings)}
              <div class="setup-missing" data-missing={missing.kind}>
                <p>{words.text}</p>
                {#if words.raw}<p class="faint" data-raw>{words.raw}</p>{/if}
              </div>
            {/each}
            {#if signInCommand}
              <div class="setup-command">
                <p>{strings.message(signInCommand.startsWith("gh auth refresh") ? "setup-github-run-refresh" : "setup-github-run-login")}</p>
                <code class="selectable" data-raw>{signInCommand}</code>
                <p class="note">{strings.message("setup-github-terminal")}</p>
              </div>
            {/if}
            {#if !current?.done}
              <p><button type="button" class="btn" data-again aria-disabled={busy ? "true" : undefined} onclick={again}>{strings.message("setup-github-recheck")}</button></p>
            {/if}
            {#if leftToTheCommandLine(view)}
              <div class="setup-command">
                <p>{strings.message("setup-cli-lead")}</p>
                <code class="selectable" data-raw>{commandLine()}</code>
              </div>
            {/if}
            <footer class="setup-foot">
              <a class="btn" href={setupHref("tools")}>{strings.message("setup-back")}</a>
              <span class="setup-note">{busyNote ?? (current?.done ? "" : strings.message("setup-github-blocked"))}</span>
              {#if current?.done}
                <a class="btn primary" data-primary href={setupHref("tracker")}>{strings.message("setup-next")}</a>
              {:else}
                <button type="button" class="btn primary" data-primary disabled>{strings.message("setup-next")}</button>
              {/if}
            </footer>
          {:else if step === "tracker"}
            {#if view.needs_desk || view.desk !== null || view.desk_unusable !== null}
              <section class="field-group" aria-labelledby="setup-desk">
                {#if view.desk_unusable !== null}
                  <p class="warning" data-desk-unusable>{strings.message("setup-desk-unusable", { desk: view.desk_unusable })}</p>
                {/if}
                <label id="setup-desk" class="field-label" for="setup-desk-id">{strings.message("setup-desk-label")}</label>
                <input id="setup-desk-id" class="field" type="text" maxlength={DESK_MAX} spellcheck="false" autocomplete="off" readonly={busy} bind:value={desk} onchange={changeDesk} aria-describedby="setup-desk-help" />
                <p class="note" id="setup-desk-help">{strings.message("setup-desk-help")}</p>
              </section>
            {/if}
            <p class="lead">
              {#if !stepOf(view, "github")?.done}
                {strings.message("setup-tracker-lead-unchecked")}
              {:else if leftToTheCommandLine(view)}
                {strings.message("setup-tracker-lead-cli")}
              {:else if toDo > 0}
                {strings.message("setup-tracker-lead", { n: toDo })}
                {#if view.writes.includes("repo")}{strings.message("setup-tracker-private")}{/if}
              {:else if view.places.length > 0}
                {strings.message("setup-tracker-lead-config", { repo: view.tracker?.repo ?? "" })}
              {:else if current?.done}
                {strings.message("setup-tracker-lead-existing", { repo: view.tracker?.repo ?? "" })}
              {:else}
                {strings.message("setup-tracker-lead-blocked")}
              {/if}
            </p>
            {#if view.tracker}
              <p class="note">{strings.message("setup-tracker-for")} <span data-raw>{view.tracker.repo}</span> · <span data-raw>{view.tracker.project_title}</span></p>
            {/if}
            <div class="plan">
              {#each SCOPES as scope (scope)}
                {@const rows = itemsIn(view, scope)}
                {#if rows.length > 0}
                  <section aria-labelledby="plan-{scope}">
                    <h2 id="plan-{scope}">{strings.message(`plan-scope-${scope}`)}</h2>
                    <table class="table plan-table">
                      <tbody>
                        {#each rows as row (row.item)}
                          <tr data-item={row.item} data-scope={row.scope} data-outcome={row.outcome} data-action={row.action}>
                            <th scope="row" data-raw>{row.name}</th>
                            <td class="plan-detail" data-raw>{row.detail}</td>
                            <td class="plan-state">
                              <span class="pill {pill(row.outcome)}">{strings.message(`plan-outcome-${row.outcome}`)}</span>
                              {#if row.action !== "none"}
                                <span class="faint">{strings.message(`plan-action-${row.action}`)}</span>
                              {/if}
                            </td>
                          </tr>
                        {/each}
                      </tbody>
                    </table>
                  </section>
                {/if}
              {/each}
            </div>
            {#each reasons(view, current).filter((m) => m.kind !== "item" && m.kind !== "local_to_write") as missing, index (index)}
              {@const words = missingText(missing, strings)}
              <div class="setup-missing" data-missing={missing.kind}>
                <p>{words.text}</p>
                {#if words.raw}<p class="faint" data-raw>{words.raw}</p>{/if}
              </div>
            {/each}
            {#if leftToTheCommandLine(view)}
              <div class="setup-command">
                <p>{strings.message("setup-cli-lead")}</p>
                <code class="selectable" data-raw>{commandLine()}</code>
              </div>
            {/if}
            {#if toApply}
              <details class="why">
                <summary>{strings.message("setup-tracker-where")}</summary>
                <ul class="proofs">
                  {#each view.places as place, index (index)}
                    <li>
                      {#if place.kind === "tracker"}
                        {strings.message("setup-place-tracker", { repo: place.repo, n: place.writes })}
                      {:else if place.kind === "folder"}
                        {strings.message("setup-place-folder")} <span data-raw>{place.path}</span>
                      {:else}
                        {strings.message("setup-place-file")} <span data-raw>{place.path}</span>
                      {/if}
                    </li>
                  {/each}
                </ul>
              </details>
            {/if}
            {#if said}
              <p class={said.outcome === "done" || said.outcome === "nothing" ? "notice ok" : "warning"} data-said={said.outcome}>{saidText()}</p>
            {/if}
            <footer class="setup-foot">
              <a class="btn" href={setupHref("github")}>{strings.message("setup-back")}</a>
              <span class="setup-note">
                {busyNote ?? (toApply ? strings.message(stale ? "setup-desk-pending" : "setup-tracker-confirm-note") : current?.done ? "" : strings.message("setup-tracker-fix"))}
              </span>
              {#if toApply}
                <button type="button" class="btn primary" data-primary aria-disabled={busy || stale || failed !== null ? "true" : undefined} onclick={() => run("apply_plan", null)}>{applyLabel}</button>
              {:else if current?.done}
                <a class="btn primary" data-primary href={setupHref("services")}>{strings.message("setup-next")}</a>
              {:else}
                <button type="button" class="btn primary" data-primary disabled>{strings.message("setup-next")}</button>
              {/if}
            </footer>
          {:else if step === "services"}
            {#if levers}
              <Services {strings} source={levers} {save} />
            {/if}
            <section class="setting" aria-labelledby="setup-probes">
              <div class="setting-label">
                <h2 id="setup-probes">{strings.message("setup-probes-question")}</h2>
                <p class="note">{strings.message("setup-probes-why")}</p>
              </div>
              <div class="lever-body">
                <p>{strings.message("setup-promise-secrets")}</p>
                <p class="note">{strings.message("setup-probes-no")}</p>
                {#if view.probes}
                  <p data-probes={view.probes}>{strings.message(view.probes === "granted" ? "setup-probes-granted" : "setup-probes-refused")}</p>
                {/if}
                <div class="choices">
                  <button type="button" class="btn" data-probes-answer="grant" aria-disabled={busy ? "true" : undefined} onclick={() => run("grant_probes", "finish")}>{strings.message("setup-probes-grant")}</button>
                  <button type="button" class="btn" data-probes-answer="refuse" aria-disabled={busy ? "true" : undefined} onclick={() => run("refuse_probes", "finish")}>{strings.message("setup-probes-refuse")}</button>
                </div>
                {#if said}
                  <p class={said.outcome === "done" || said.outcome === "nothing" ? "note" : "warning"} data-said={said.outcome}>{said.text}</p>
                {/if}
              </div>
            </section>
            <section class="setting" aria-labelledby="setup-controller">
              <div class="setting-label">
                <h2 id="setup-controller">{strings.message("setup-controller-title")}</h2>
              </div>
              <div class="lever-body">
                <p>{strings.message("setup-controller-text")}</p>
              </div>
            </section>
            <footer class="setup-foot">
              <a class="btn" href={setupHref("tracker")}>{strings.message("setup-back")}</a>
              <span class="setup-note">{busyNote ?? (current?.done ? "" : strings.message("setup-probes-blocked"))}</span>
              {#if current?.done}
                <a class="btn primary" data-primary href={setupHref("finish")}>{strings.message("setup-next")}</a>
              {/if}
            </footer>
          {:else}
            <ul class="checks">
              {#each ["tools", "github", "tracker", "services"] as const as id (id)}
                {@const done = stepOf(view, id)?.done ?? false}
                <li class="check" data-done={done} data-check={id}>
                  <span class="check-mark {done ? 'ok' : 'ko'}" aria-hidden="true">{done ? "✓" : "✗"}</span>
                  <span class="check-body"><b>{strings.message(`setup-step-${id}`)}</b><span class="faint">{strings.message(done ? "setup-finish-step-done" : "setup-finish-step-open")}</span></span>
                  {#if !done}<a class="btn quiet" href={setupHref(id)}>{strings.message("setup-finish-step-go")}</a>{/if}
                </li>
              {/each}
              {#if viewsItem}
                <li class="check">
                  <span class="check-mark todo" aria-hidden="true">!</span>
                  <span class="check-body"><b data-raw>{viewsItem.name}</b><span class="faint" data-raw>{viewsItem.detail}</span>{#if view?.board_url}<span><ExternalLink {strings} url={view.board_url} text={strings.message("setup-finish-board")} raw={false} /></span>{/if}</span>
                </li>
              {/if}
            </ul>
            <p>{strings.message("setup-finish-controller")}</p>
            <footer class="setup-foot">
              <a class="btn" href={setupHref("services")}>{strings.message("setup-back")}</a>
              <span class="setup-note">{busyNote ?? ""}</span>
              {#if ondemo}
                {@const openDemo = ondemo}
                <!-- Not the primary: the way on stays the control room (data-primary), and the demo is a side trip. -->
                <button type="button" class="btn" data-demo-open onclick={() => openDemo()}>{strings.message("demo-open")}</button>
              {/if}
              {#if current?.done}
                <!-- The first project (#846): not the primary either, and only once everything it writes with is set. -->
                <a class="btn" data-first-open href={setupHref("first")}>{strings.message("first-open")}</a>
                <a class="btn primary" data-primary href="#/brief">{strings.message("setup-finish-go")}</a>
              {:else}
                <button type="button" class="btn primary" data-primary disabled>{strings.message("setup-finish-go")}</button>
              {/if}
            </footer>
          {/if}
        {/if}
      {/if}
      {#if canLeave && step !== "first"}
        <!-- The way out before the end, after the step's own way on: quiet, and in the main column, which stays wide. -->
        <p class="setup-leave">
          <a href="#/brief" aria-describedby="setup-leave-help">{strings.message("setup-leave")}</a>
          <span class="note" id="setup-leave-help">{strings.message("setup-leave-help")}</span>
        </p>
      {/if}
    </div>
  </main>
</div>

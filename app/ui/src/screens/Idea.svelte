<script lang="ts">
  // «Leave an idea» (#478, R13): a project, the owner's words, and «Let's discuss it». By default the idea goes to the
  // project's Inbox in one go, and an agent turns it into a proposal later; with the box the issue comes first, then a
  // session opens on it. The words are the owner's: the core writes them as they are, the first line as the title.
  // The draft stays on this computer until the idea is left (#551/V10). Esc leaves the field; g and ? typed in it stay
  // words (the shell's keyboard, App.svelte).
  import { onMount, tick, untrack } from "svelte";

  import ExternalLink from "../lib/content/ExternalLink.svelte";
  import type { IdeaView } from "../lib/bindings";
  import type { Catalog } from "../lib/i18n";
  import type { ProjectSummary } from "../lib/moviola/types";
  import { sessionHref } from "../lib/route";
  import { forgetDraft, loadDraft, saveDraft, type SessionSource } from "../lib/session";

  interface Props {
    strings: Catalog;
    source: SessionSource;
    /** The first project handed over (#846): there is a project already, so the box is on and a line says why. */
    handed?: boolean;
    /** Called once the projects, or their error, are in the DOM. */
    onsettled?: () => void;
  }

  let { strings, source, handed = false, onsettled }: Props = $props();

  /** The most the core takes, in bytes of UTF-8. */
  const MAX_BYTES = 16 * 1024;

  let projects: ProjectSummary[] | null = $state(null);
  let failure: string | null = $state(null);
  let project = $state("");
  let text = $state("");
  let discuss = $state(untrack(() => handed));
  let sending = $state(false);
  let left: IdeaView | null = $state(null);
  let refused: string | null = $state(null);
  let marker = $derived(projects ? "ready" : failure !== null ? "failed" : "loading");

  const bytes = (words: string): number => new TextEncoder().encode(words).length;
  let tooLong = $derived(bytes(text) > MAX_BYTES);
  let empty = $derived(text.trim() === "");

  function keep(): void {
    saveDraft({ project, text, discuss }, source.drafts);
  }

  async function submit(): Promise<void> {
    if (sending || empty || tooLong || project === "") {
      return;
    }
    sending = true;
    refused = null;
    try {
      left = await source.leave(project, text, discuss);
      forgetDraft(source.drafts);
    } catch (error) {
      refused = String(error);
    }
    sending = false;
    await tick();
    document.getElementById("idea-outcome")?.focus();
  }

  function another(): void {
    left = null;
    text = "";
    discuss = false;
    void tick().then(() => document.getElementById("idea-text")?.focus());
  }

  onMount(() => {
    const draft = loadDraft(source.drafts);
    void source
      .projects()
      .then((found) => {
        projects = found;
        const ids = found.map((summary) => summary.id);
        project = draft && ids.includes(draft.project) ? draft.project : (ids[0] ?? "");
        if (draft) {
          text = draft.text;
          discuss = draft.discuss || handed;
        }
      })
      .catch((error: unknown) => (failure = String(error)))
      .finally(() => void tick().then(() => onsettled?.()));
  });
</script>

<div class="screen" data-idea={marker}>
  <header class="titlerow">
    <div class="titlerow-main">
      <h1 tabindex="-1">{strings.message("idea-title")}</h1>
      <p class="titlerow-sub">{strings.message("idea-lead")}</p>
    </div>
  </header>

  {#if failure !== null}
    <p class="note" role="alert">{strings.message("idea-projects-failed", { reason: failure })}</p>
  {:else if projects && projects.length === 0}
    <p class="empty">{strings.message("idea-project-none")}</p>
  {:else if left}
    <section class="qgroup idea-outcome" aria-labelledby="idea-outcome">
      <h2 id="idea-outcome" tabindex="-1">
        {left.again ? strings.message("idea-left-again", { n: left.number }) : strings.message("idea-left", { n: left.number })}
      </h2>
      <p class="idea-left-title" data-raw>{left.title}</p>
      {#if left.url}<p class="note"><ExternalLink {strings} url={left.url} mono /></p>{/if}
      {#if left.warning}<p class="note" data-raw>{left.warning}</p>{/if}
      {#if left.session_error}
        <p class="note" role="alert">{strings.message("idea-session-failed", { reason: left.session_error })}</p>
      {/if}
      <div class="idea-actions">
        {#if left.session || left.session_error}
          <a class="btn primary" href={sessionHref(left.number, "idea")}>{strings.message("idea-session")}</a>
        {/if}
        <button class="btn" type="button" onclick={another}>{strings.message("idea-another")}</button>
      </div>
    </section>
  {:else if projects}
    {#if handed}<p class="note idea-handed">{strings.message("first-exists")}</p>{/if}
    <div class="idea-form" role="group" aria-label={strings.message("idea-title")}>
      <div class="idea-field">
        <label for="idea-project">{strings.message("idea-project")}</label>
        <select id="idea-project" bind:value={project} onchange={keep} disabled={sending}>
          {#each projects as summary (summary.id)}
            <option value={summary.id} data-raw>{summary.id}</option>
          {/each}
        </select>
      </div>
      <div class="idea-field">
        <label for="idea-text">{strings.message("idea-text")}</label>
        <textarea
          id="idea-text"
          rows="8"
          bind:value={text}
          oninput={keep}
          disabled={sending}
          aria-describedby="idea-text-hint"
          aria-invalid={tooLong}
        ></textarea>
        <span class="note" id="idea-text-hint">
          {tooLong ? strings.message("idea-too-long", { max: MAX_BYTES }) : strings.message("idea-text-hint")}
          {strings.message("idea-draft")}
        </span>
      </div>
      <label class="choice idea-discuss">
        <input type="checkbox" bind:checked={discuss} onchange={keep} disabled={sending} aria-describedby="idea-discuss-hint" />
        <span>{strings.message("idea-discuss")}</span>
      </label>
      <p class="note" id="idea-discuss-hint">{strings.message("idea-discuss-hint")}</p>
      {#if refused !== null}
        <p class="note" role="alert" id="idea-outcome" tabindex="-1">{strings.message("idea-failed", { reason: refused })}</p>
      {/if}
      <div class="idea-actions">
        <button class="btn primary" type="button" onclick={submit} disabled={sending || empty || tooLong || project === ""}>
          {sending ? strings.message("idea-submitting") : strings.message("idea-submit")}
        </button>
        {#if empty && !sending}<span class="note">{strings.message("idea-empty")}</span>{/if}
      </div>
    </div>
  {/if}
</div>

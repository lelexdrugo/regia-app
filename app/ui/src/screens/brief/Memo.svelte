<script lang="ts">
  // The memo of a task that waits for the owner (#477, F34), as the core reads it (`get_task`): the question, then
  // the options in the memo's order, the recommended one marked and none chosen, then the fields. The options come
  // before the fields, so a long memo keeps them in the first screen (1024×700). A digit chooses, the arrows move
  // between the options (they are radios), Enter confirms; nothing is written for eight seconds, and `z` undoes
  // (lib/decisions.svelte.ts). «What it will write» is the core's plan, with the owner's reason after it (#439/D27).
  // Text of the tracker is text, in elements marked data-raw (threat model §3.7). The same pane is the dailies'
  // question (#479): there it lives at the dailies' address, offers «Next» on a task already answered and says the end
  // of the queue (#439/D20), and «Let's discuss it» copies the context for a chat and goes on.
  import { onMount, tick } from "svelte";

  import type { OptionView, PlanView, TaskDetailView } from "../../lib/bindings";
  import type { Decisions, Done, GateRequest, Reading } from "../../lib/decisions.svelte";
  import { isUnavailable } from "../../lib/demo/unavailable";
  import type { Catalog } from "../../lib/i18n";
  import { href, taskHref } from "../../lib/route";

  interface Props {
    strings: Catalog;
    decisions: Decisions;
    number: number;
    /** The task's due date, as the queue shows it, for «Done today» (#439/D21). */
    due: string | null;
    /** The waiting task before or after `number`, in the queue's order; `remaining` is the first still undecided. */
    step: (from: number, by: 1 | -1) => number | null;
    remaining: (besides: number) => number | null;
    /** The read whose queue the pane is in, or none while it loads: an answer it knows of holds nothing (#968). */
    reading: Reading | null;
    /** The harness's negative control puts the fields first; the app never does. */
    fieldsFirst?: boolean;
    onready?: () => void;
    /** Where the pane lives: the back link (its address and catalog message), the address of a task, and where the pane
     * goes once no task is left. The brief's by default. */
    back?: { href: string; label: string };
    address?: (number: number) => string;
    finish?: string;
    /** «Next» on a task already answered or deferred, before anything else (#439/D20). */
    onward?: boolean;
    /** `j` past the last task. */
    onedge?: () => void;
    /** «Let's discuss it»: once the context is copied for a chat, before the pane goes on. */
    ondiscuss?: (number: number) => void;
  }

  let {
    strings,
    decisions,
    number,
    due,
    step,
    remaining,
    reading,
    fieldsFirst = false,
    onready,
    back,
    address = taskHref,
    finish,
    onward = false,
    onedge,
    ondiscuss,
  }: Props = $props();

  type State = { kind: "loading" } | { kind: "ready"; task: TaskDetailView } | { kind: "failed"; reason: string };
  let view: State = $state({ kind: "loading" });
  /** A letter of the memo, `other` for an answer in words, or none. */
  let choice: string | null = $state(null);
  let words = $state("");
  let why = $state("");
  let group: HTMLElement | undefined = $state();

  let task = $derived.by(() => (view.kind === "ready" ? view.task : null));
  /** The options answered with a letter: a memo of one question. One of several questions is answered in words. */
  let options: OptionView[] = $derived(task?.memo?.questions.length === 1 ? (task.memo.questions[0]?.options ?? []) : []);
  let proposal = $derived(task?.status === "proposal");
  /** The row that holds the task: a decision blocks the options; a deferral does not, and a decision replaces it. */
  let held: Done | null = $derived(decisions.held(number, reading));
  let decided: Done | null = $derived(held && held.state !== "deferred" ? held : null);
  let chosen = $derived(options.find((option) => option.letter === choice) ?? null);
  let ready = $derived(task !== null && decided === null && (chosen?.writes != null || (choice === "other" && words.trim() !== "")));

  async function load(): Promise<void> {
    try {
      view = { kind: "ready", task: await decisions.source.task(number) };
    } catch (error) {
      view = { kind: "failed", reason: String(error) };
    }
    await tick();
    onready?.();
  }

  function stateName(status: PlanView["status"]): string {
    return strings.message(`state-${status}`);
  }

  /** What the new state does, in the words of the task's own: a Proposal's work has not started, so it does not restart
   * (#949). */
  function move(status: NonNullable<PlanView["status"]>): string {
    const closes = status === "discarded";
    if (proposal) {
      return closes ? "proposal-will-close" : "proposal-will-start";
    }
    return closes ? "memo-will-close" : "memo-will-restart";
  }

  /** The plan's lines: the comment as the core writes it, the reason after it, then the status. */
  function writes(plan: PlanView | null | undefined, reason: string): { comment: string | null; status: string | null } {
    if (!plan) {
      return { comment: null, status: null };
    }
    const said = reason.trim();
    const comment = plan.comment === null ? null : said === "" ? plan.comment : `${plan.comment}\n\n${said}`;
    return { comment, status: plan.status === null ? null : strings.message(move(plan.status), { state: stateName(plan.status) }) };
  }

  let planned = $derived.by(() => {
    if (chosen) {
      return chosen.writes ? writes(chosen.writes, why) : null;
    }
    if (choice === "other" && task) {
      const plan: PlanView = { comment: `${task.answer_prefix} ${words.trim()}`, status: task.status === "decision" || proposal ? "approved" : null };
      return writes(plan, "");
    }
    return null;
  });

  function named() {
    return { number, title: task?.title ?? "", due };
  }

  function request(decision: GateRequest["decision"], option: string | null, text: string | null): GateRequest {
    return { task_ref: number, decision, option, answer_text: text, spec_hash: task?.spec_hash ?? "" };
  }

  function advance(): void {
    const next = remaining(number);
    location.hash = next === null ? (finish ?? href("brief")) : address(next);
  }

  function confirm(): void {
    if (!ready) {
      return;
    }
    const option = choice === "other" ? null : choice;
    const text = choice === "other" ? words.trim() : why.trim() || null;
    decisions.decide(named(), request("answer", option, text));
    advance();
  }

  function judge(decision: "approve" | "discard"): void {
    if (task === null || decided !== null) {
      return;
    }
    decisions.decide(named(), request(decision, null, null));
    advance();
  }

  function defer(): void {
    if (task !== null && decisions.defer(named(), task.spec_hash, reading)) {
      advance();
    }
  }

  async function copy(): Promise<void> {
    try {
      await decisions.source.copy(number);
      decisions.notify(strings.message("toast-copied"));
    } catch (error) {
      // The guided demo copies nothing (#845): it says so, and blames no clipboard.
      decisions.notify(strings.message(isUnavailable(error) ? "demo-unavailable" : "memo-copy-failed"));
    }
  }

  /** «Let's discuss it»: the context copied for a chat, nothing written; the task stays in the queue. */
  async function discuss(): Promise<void> {
    try {
      await decisions.source.copy(number);
    } catch (error) {
      decisions.notify(strings.message(isUnavailable(error) ? "demo-unavailable" : "memo-copy-failed"));
      return;
    }
    ondiscuss?.(number);
    decisions.notify(strings.message("memo-discussed"));
    advance();
  }

  async function choose(letter: string): Promise<void> {
    choice = letter;
    await tick();
    group?.querySelector<HTMLInputElement>(`input[value="${letter}"]`)?.focus();
  }

  function keydown(event: KeyboardEvent): void {
    if (event.ctrlKey || event.metaKey || event.altKey || document.querySelector("dialog[open]")) {
      return;
    }
    const target = event.target instanceof HTMLElement ? event.target : null;
    if (target?.matches("textarea, select, [contenteditable], input:not([type=radio], [type=checkbox])")) {
      return;
    }
    const digit = /^[1-9]$/.test(event.key) ? Number(event.key) : null;
    if (digit !== null && decided === null) {
      const option = options[digit - 1];
      if (option) {
        event.preventDefault();
        void choose(option.letter);
      }
    } else if (event.key === "Enter" && !target?.matches("button, a, summary")) {
      event.preventDefault();
      confirm();
    } else if (event.key === "r" && held === null) {
      event.preventDefault();
      defer();
    } else if (event.key === "j" || event.key === "k") {
      const next = step(number, event.key === "j" ? 1 : -1);
      if (next !== null) {
        event.preventDefault();
        location.hash = address(next);
      } else if (event.key === "j") {
        onedge?.();
      }
    }
  }

  function heldLine(row: Done): string {
    const left = decisions.left(row);
    if (row.state === "waiting" && left !== null) {
      return strings.message("toast-seconds", { s: left });
    }
    if (row.state === "deferred") {
      return strings.message("memo-deferred");
    }
    return strings.message(`brief-done-${row.state}`);
  }

  function choiceOf(row: Done): string {
    const outcome = row.decision === "answer" ? (row.option ? "option" : "words") : row.decision;
    return strings.message("brief-done-choice", { outcome, choice: row.option ?? "" });
  }

  onMount(load);
</script>

<svelte:window onkeydown={keydown} />

{#snippet fields(task: TaskDetailView)}
  {@const memo = task.memo}
  {#if memo}
    {#each [["memo-context", memo.context], [proposal ? "proposal-fact" : "memo-fact", memo.fact], ["memo-gaps", memo.gaps], ["memo-criterion", memo.criterion], ["memo-proofs", memo.proofs]] as [label, text] (label)}
      {#if text}
        <section class="memo-field">
          <h3>{strings.message(label ?? "")}</h3>
          <p class="memo-text" data-raw>{text}</p>
        </section>
      {/if}
    {/each}
    {#if memo.silence}
      <p class="memo-silence"><span>{strings.message("memo-silence-label")}</span> <span data-raw>{memo.silence}</span></p>
    {/if}
  {/if}
  {#if task.blocks.length > 0}
    <section class="memo-field">
      <h3>{strings.message("memo-blocks")}</h3>
      <ul class="memo-blocks">
        {#each task.blocks as blocked (blocked.number)}
          <li><span class="issue">#{blocked.number}</span> <span data-raw>{blocked.title}</span></li>
        {/each}
      </ul>
    </section>
  {/if}
{/snippet}

{#snippet answer(task: TaskDetailView)}
  {#if held}
    <p class="memo-held" role="status">
      <span>{choiceOf(held)}</span> · <span>{heldLine(held)}</span>
      {#if held.deadline !== null}
        <button type="button" class="btn quiet" onclick={() => decisions.undoKey(held?.key ?? "")}>{strings.message("toast-undo")}</button>
      {/if}
    </p>
  {/if}
  {#if decided}
    <!-- Decided: no options, no «What it will write», no deferral (#439/D10, D27). -->
  {:else if proposal && options.length === 0}
    <div class="memo-actions">
      <button type="button" class="btn primary" onclick={() => judge("approve")}>{strings.message("proposal-approve")}</button>
      <button type="button" class="btn" onclick={() => judge("discard")}>{strings.message("proposal-discard")}</button>
    </div>
    <div class="memo-writes">
      <h3>{strings.message("proposal-will")}</h3>
      {#if task.approve?.status}<p>{strings.message("proposal-approve")}: {writes(task.approve, "").status}</p>{/if}
      {#if task.discard?.status}<p>{strings.message("proposal-discard")}: {writes(task.discard, "").status}</p>{/if}
    </div>
  {:else}
    <fieldset class="memo-options" bind:this={group}>
      <legend id="memo-options">{strings.message("memo-options")}</legend>
      {#each options as option, index (option.letter)}
        <label class="memo-option" class:recommended={option.recommended}>
          <input type="radio" name="memo-choice" value={option.letter} bind:group={choice} />
          <span class="memo-key" aria-hidden="true">{index + 1}</span>
          <span class="memo-option-text">
            <span class="memo-option-title" data-raw><span class="mono">{option.letter})</span> {option.title}</span>
            {#if option.recommended}<span class="pill accent">{strings.message("memo-recommended")}</span>{/if}
            {#if option.detail}<span class="memo-option-detail" data-raw>{option.detail}</span>{/if}
          </span>
        </label>
      {/each}
      <label class="memo-option">
        <input type="radio" name="memo-choice" value="other" bind:group={choice} />
        <span class="memo-key" aria-hidden="true"></span>
        <span class="memo-option-text">{strings.message("memo-other")}</span>
      </label>
      {#if choice === "other"}
        <textarea class="memo-words" bind:value={words} maxlength="8192" placeholder={strings.message("memo-other-placeholder")}></textarea>
      {/if}
    </fieldset>
    {#if choice !== "other"}
      <details class="memo-why">
        <summary>{strings.message("memo-why-toggle")}</summary>
        <textarea bind:value={why} maxlength="8192" placeholder={strings.message("memo-why-placeholder")}></textarea>
      </details>
    {/if}
    <div class="memo-actions">
      <button type="button" class="btn primary" disabled={!ready} onclick={confirm}>
        {#if chosen}
          {strings.message("memo-confirm", { choice: chosen.letter })}
        {:else if choice === "other"}
          {strings.message("memo-confirm-words")}
        {:else}
          {strings.message("memo-confirm-none")}
        {/if}
      </button>
    </div>
    <div class="memo-writes" aria-live="polite">
      <h3>{strings.message("memo-will-write")}</h3>
      {#if chosen && !chosen.writes}
        <p>{strings.message("memo-will-chat")}</p>
      {:else if planned}
        {#if planned.comment}
          <p>{strings.message("memo-will-comment")}</p>
          <pre class="memo-comment" data-raw>{planned.comment}</pre>
        {/if}
        <p>{planned.status ?? strings.message("memo-will-status-same")}</p>
      {:else}
        <p>{strings.message("memo-will-nothing")}</p>
      {/if}
    </div>
  {/if}
  <div class="memo-actions">
    {#if onward && held !== null}
      <button type="button" class="btn primary" onclick={advance}>{strings.message("memo-next")}</button>
    {/if}
    {#if held === null}
      <button type="button" class="btn quiet" onclick={defer}>{strings.message("memo-defer")}</button>
    {/if}
    {#if ondiscuss && decided === null}
      <button type="button" class="btn quiet" onclick={discuss}>{strings.message("memo-discuss-copy")}</button>
    {:else}
      <button type="button" class="btn quiet" onclick={copy}>{strings.message("memo-copy")}</button>
    {/if}
  </div>
{/snippet}

<article class="memo" data-memo={view.kind} data-number={number}>
  <header class="titlerow">
    <div class="titlerow-main">
      <p class="memo-back"><a href={back?.href ?? href("brief")}>{strings.message(back?.label ?? "memo-back")}</a></p>
      <h1 tabindex="-1"><span class="issue">#{number}</span> {#if task}<span data-raw>{task.title}</span>{/if}</h1>
      {#if task}
        <p class="titlerow-sub">
          {#if task.status}<span class="pill {task.status === 'decision' ? 'accent' : 'neutral'}">{strings.message(`state-${task.status}`)}</span>{/if}
          {#if task.project}<span class="project" data-raw>{task.project}</span>{/if}
        </p>
      {:else if view.kind === "loading"}
        <p class="titlerow-sub" role="status">{strings.message("memo-loading")}</p>
      {/if}
    </div>
  </header>
  {#if view.kind === "failed"}
    <div class="error-box" role="alert">
      <span class="alert-icon" aria-hidden="true"></span>
      <p><span>{strings.message("memo-error")}</span> <span data-raw>{view.reason}</span></p>
      <button type="button" class="btn" onclick={load}>{strings.message("error-retry")}</button>
    </div>
  {:else if task}
    {#if task.irreversible}
      <p class="memo-irreversible">{strings.message("memo-irreversible")}</p>
    {/if}
    {#if task.memo}
      <p class="memo-question" data-raw>{task.memo.question}</p>
      {#if task.memo.questions.length > 1}
        <p class="note">{strings.message("memo-question-many")}</p>
        {#each task.memo.questions as question, index (index)}
          <p class="memo-text" data-raw>{question.title}: {question.options.map((option: OptionView) => `${option.letter}) ${option.title}`).join(" · ")}</p>
        {/each}
      {/if}
    {:else if !proposal}
      <p class="note">{strings.message("memo-none")}</p>
    {/if}
    {#if fieldsFirst}
      {@render fields(task)}
      {@render answer(task)}
    {:else}
      {@render answer(task)}
      {@render fields(task)}
    {/if}
  {/if}
</article>

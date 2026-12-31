<script lang="ts">
  // The memo of a task that waits for the owner (#477, F34), as the core reads it (`get_task`): the question, then
  // the options in the memo's order, the recommended one marked and none chosen, then the fields. The options come
  // before the fields, so a long memo keeps them in the first screen (1024×700). A digit chooses, the arrows move
  // between the options (they are radios), Enter confirms; nothing is written for eight seconds, and `z` undoes
  // (lib/decisions.svelte.ts). «What it will write» is the core's plan, with the owner's reason after it (#439/D27).
  // Text of the tracker is text, in elements marked data-raw (threat model §3.7); the title opens the issue on GitHub, and
  // the links the core found in the fields open too (#820). The same pane is the dailies'
  // question (#479): there it lives at the dailies' address, offers «Next» on a task already answered and says the end
  // of the queue (#439/D20), and «Let's discuss it» copies the context for a chat and goes on.
  //
  // A memo often asks more than one thing (#969). Each question with letters is a group of its own, under the number the
  // memo gives it, and the answers go in one comment by those numbers, as the contract has it: «1: A; 2: B». A digit
  // answers the question with the focus and moves on to the next. The memo's whole text opens under the options; where
  // it has numbered points that are no question here, a line says so before the confirmation, the text is open and a
  // field takes the answer to them, never required: the app cannot tell a question from a list.
  //
  // The task's own text (#972) is where a Proposal has its question, and a Decision with no memo in its comments. It is
  // the last thing of the pane, open where no memo asks, so the buttons and its first lines are in the first screen. A
  // Proposal is approved or discarded with its status alone, or answered in words, which approves it too; what is written
  // here and those two would not send turns them off. A Decision is discarded with the same answer that lets it go on: an
  // option may mean «don't do it», and the app does not guess which. Each button has the state it leaves beside it.
  import { onMount, tick } from "svelte";

  import type { OptionView, PlanView, TaskDetailView, TextView } from "../../lib/bindings";
  import type { Decisions, Done, GateRequest, Reading } from "../../lib/decisions.svelte";
  import ExternalLink from "../../lib/content/ExternalLink.svelte";
  import LinkNote from "../../lib/content/LinkNote.svelte";
  import Words from "../../lib/content/Words.svelte";
  import { isUnavailable } from "../../lib/demo/unavailable";
  import type { Catalog } from "../../lib/i18n";
  import { opensLinks, Press } from "../../lib/links.svelte";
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

  /** The title's link to the issue: what is said of it goes under the heading, not in it. */
  const heading = new Press(opensLinks());

  /** The longest `answer_text` the core takes, in bytes (`MAX_ANSWER_BYTES`, threat model §3.4). */
  const ANSWER_BYTES = 8192;

  /** A question the pane offers: with its number in a memo of several, alone and with no number otherwise. */
  interface Ask {
    number: number | null;
    title: string;
    options: OptionView[];
  }

  /** What the owner chose for a question: a letter of the memo, `other` for an answer in words, or none. */
  interface Pick {
    choice: string | null;
    words: string;
  }

  type State = { kind: "loading" } | { kind: "ready"; task: TaskDetailView } | { kind: "failed"; reason: string };
  let view: State = $state({ kind: "loading" });
  /** One for each of `asks`, in their order. */
  let picks: Pick[] = $state([]);
  let why = $state("");
  /** The answer to the numbered points that are no question here. */
  let rest = $state("");
  let groups: HTMLElement[] = $state([]);
  /** The question that has the focus, of several. */
  let within: number | null = $state(null);

  let task = $derived.by(() => (view.kind === "ready" ? view.task : null));
  let proposal = $derived(task?.status === "proposal");
  /** A Proposal that asks for a session opens in a chat: words written here would approve it (the dailies' reference, §4). */
  let inChat = $derived(proposal && task?.session === true);
  /** The task can be discarded here: a Decision that asks for a session is answered in its chat. */
  let discards = $derived(proposal || (task?.status === "decision" && !task.session));
  let asks: Ask[] = $derived(task ? asksOf(task) : []);
  let several = $derived(asks.length > 1);
  /** The options answered with a letter alone: a memo of one question. */
  let options: OptionView[] = $derived(several ? [] : (asks[0]?.options ?? []));
  /** A Proposal with no letters to choose: its buttons, and a field to answer in words. */
  let bare = $derived(proposal && options.length === 0);
  let choice = $derived(several ? null : (picks[0]?.choice ?? null));
  /** The questions still without an answer, by their place in `asks`. */
  let missing = $derived(asks.flatMap((_, index) => (answered(picks[index]) ? [] : [index])));
  /** The question a digit answers now, whose options show their digits: the one with the focus, or the first missing. */
  let current = $derived(several ? (within ?? missing[0] ?? null) : 0);
  /** The memo has numbered points that are no question here. A session's lists its gaps, which have their own place. */
  let points = $derived(task !== null && !task.session && (task.memo?.unread.length ?? 0) > 0);
  /** Their answer has a field of its own, unless the whole answer is in words already. */
  let apart = $derived(points && (several || options.length > 0));
  /** The memo's text is open where the pane does not offer all of it to answer: points left out, or no option at all. */
  let unfolded = $derived(points || (task !== null && !task.session && !proposal && !several && options.length === 0));
  /** The row that holds the task: a decision blocks the options; a deferral does not, and a decision replaces it. */
  let held: Done | null = $derived(decisions.held(number, reading));
  let decided: Done | null = $derived(held && held.state !== "deferred" ? held : null);
  let chosen = $derived(options.find((option) => option.letter === choice) ?? null);
  /** What the core gets with the decision: with a letter alone the reason, otherwise the answer and the reason after it;
   * then the answer to the other points. In a Proposal what is written stays on the screen whatever is chosen after it,
   * and all of it goes. */
  let text = $derived.by(() => {
    const more = apart ? rest : "";
    if (several) {
      return paragraphs(byNumber(), why, more);
    }
    if (proposal) {
      return paragraphs(picks[0]?.words ?? "", why, more);
    }
    return choice === "other" ? paragraphs(picks[0]?.words ?? "", more) : paragraphs(why, more);
  });
  let tooLong = $derived(new TextEncoder().encode(text).length > ANSWER_BYTES);
  let ready = $derived(task !== null && decided === null && missing.length === 0 && !tooLong && (several || choice === "other" || chosen?.writes != null));

  /** In a Proposal, something written here that approving and discarding would not send: they write no comment. */
  let unsent = $derived(proposal && [why, rest, ...picks.map((pick) => pick.words)].some((written) => written.trim() !== ""));
  let confirmName = $derived.by(() => {
    if (several) {
      return missing.length === 0
        ? strings.message("memo-confirm", { choice: byNumber(true) })
        : strings.message("memo-confirm-missing", { count: missing.length, numbers: missing.map((index) => asks[index]?.number).join(", ") });
    }
    if (chosen) {
      return strings.message("memo-confirm", { choice: chosen.letter });
    }
    return strings.message(choice === "other" ? "memo-confirm-words" : "memo-confirm-none");
  });
  /** The button that discards: a Decision's says the answer it sends too. */
  let discardName = $derived.by(() => {
    if (proposal) {
      return strings.message("proposal-discard");
    }
    if (chosen || (several && missing.length === 0)) {
      return strings.message("memo-discard", { choice: chosen?.letter ?? byNumber(true) });
    }
    return strings.message(choice === "other" ? "memo-discard-words" : "memo-discard-none");
  });

  /** The questions of `task` to answer here. Several have a group each, by the numbers the core gives them; without
   * those, one answer in words for all. A session's memo is never split, since its first letter opens a chat, nor is a
   * Proposal's, which is answered in words. */
  function asksOf(task: TaskDetailView): Ask[] {
    const questions = task.memo?.questions ?? [];
    if (questions.length > 1 && !task.session && task.status !== "proposal" && questions.every((question) => question.number !== null)) {
      return questions;
    }
    return [{ number: null, title: "", options: questions.length === 1 ? (questions[0]?.options ?? []) : [] }];
  }

  function answered(pick: Pick | undefined): boolean {
    return pick !== undefined && pick.choice !== null && (pick.choice !== "other" || pick.words.trim() !== "");
  }

  /** The answers by number, as the contract writes them: «1: A; 2: B». One in words is on one line and in quotes, so
   * nothing in it reads as another question's answer; on the confirmation's button it is a «…». */
  function byNumber(short = false): string {
    return asks
      .map((ask, index) => {
        const pick = picks[index];
        const words = short ? "…" : `«${pick?.words.trim().replace(/\s+/g, " ")}»`;
        return `${ask.number}: ${pick?.choice === "other" ? words : (pick?.choice ?? "")}`;
      })
      .join("; ");
  }

  function paragraphs(...parts: string[]): string {
    return parts
      .map((part) => part.trim())
      .filter((part) => part !== "")
      .join("\n\n");
  }

  async function load(): Promise<void> {
    try {
      const read = await decisions.source.task(number);
      // Read twice, as by two presses of Retry, the same task keeps what was answered in between.
      if (task?.spec_hash !== read.spec_hash) {
        // A Proposal with no letters has one answer to give, in words: nothing to choose first.
        picks = asksOf(read).map((ask) => ({ choice: read.status === "proposal" && ask.options.length === 0 ? "other" : null, words: "" }));
        why = "";
        rest = "";
      }
      view = { kind: "ready", task: read };
    } catch (error) {
      // The other press of Retry already has the task, and perhaps an answer in it.
      if (view.kind !== "ready") {
        view = { kind: "failed", reason: String(error) };
      }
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
      return chosen.writes ? writes(chosen.writes, text) : null;
    }
    if (task && (several || bare ? missing.length === 0 : choice === "other")) {
      const plan: PlanView = { comment: `${task.answer_prefix} ${text}`, status: task.status === "decision" || proposal ? "approved" : null };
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

  /** The answer, and what becomes of the task: it goes on, or it is discarded (#972). */
  function confirm(decision: "answer" | "discard"): void {
    if (!ready) {
      return;
    }
    decisions.decide(named(), request(decision, chosen?.letter ?? null, text || null));
    advance();
  }

  function judge(decision: "approve" | "discard"): void {
    if (task === null || decided !== null || unsent) {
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

  /** The question a digit answers, pressed on `target`; none when all have an answer and none has the focus. */
  function asked(target: HTMLElement | null): number | null {
    const inside = target?.closest<HTMLElement>("[data-ask]")?.dataset["ask"];
    return inside === undefined ? (several ? (missing[0] ?? null) : 0) : Number(inside);
  }

  /** A digit's choice. Of several questions the focus goes on to the next with no answer, whole on the screen; after
   * the last it stays, and Enter confirms. */
  async function choose(index: number, letter: string): Promise<void> {
    const pick = picks[index];
    if (!pick) {
      return;
    }
    pick.choice = letter;
    await tick();
    const next = missing.find((other) => other > index) ?? missing[0] ?? index;
    const group = groups[next];
    (group?.querySelector<HTMLInputElement>("input:checked") ?? group?.querySelector("input"))?.focus();
    if (next !== index) {
      group?.scrollIntoView({ block: "nearest" });
    }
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
    // A digit held down is one answer: the focus has moved on, and the same press does not answer the next question.
    if (digit !== null && decided === null && !event.repeat) {
      const index = asked(target);
      const option = index === null ? undefined : asks[index]?.options[digit - 1];
      if (index !== null && option) {
        event.preventDefault();
        void choose(index, option.letter);
      }
    } else if (event.key === "Enter" && !target?.matches("button, a, summary")) {
      event.preventDefault();
      confirm("answer");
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
    {#each [["memo-context", memo.context], [proposal ? "proposal-fact" : "memo-fact", memo.fact], ["memo-gaps", memo.gaps], ["memo-criterion", memo.criterion], ["memo-proofs", memo.proofs]] as const as [label, text] (label)}
      {#if text?.length}
        <section class="memo-field">
          <h3>{strings.message(label)}</h3>
          <p class="memo-text"><Words {strings} parts={text} /></p>
        </section>
      {/if}
    {/each}
    {#if memo.silence?.length}
      <p class="memo-silence"><span>{strings.message("memo-silence-label")}</span> <Words {strings} parts={memo.silence} /></p>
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

<!-- A whole text of the tracker, closed or open: as it was written, never as markup (threat model §3.7). -->
{#snippet written(label: string, whole: TextView, open: boolean)}
  <details class="memo-whole" {open}>
    <summary>{label}</summary>
    <p class="memo-text" data-raw>{whole.text}</p>
    {#if whole.truncated}<p class="note">{strings.message("content-truncated", { limit: "256 KiB" })}</p>{/if}
  </details>
{/snippet}

{#snippet notice()}
  <p class="memo-notice" id="memo-points">{strings.message("memo-points")}</p>
{/snippet}

<!-- The issue's own text (#972): open where no memo asks, and until the task is decided. -->
{#snippet issue(task: TaskDetailView)}
  {#if task.body}
    {@render written(strings.message("task-text"), task.body, decided === null && !task.memo)}
  {:else}
    <p class="note">{strings.message("task-text-none")}</p>
  {/if}
{/snippet}

<!-- A button, and beside it the state it leaves; for a Decision discarded, also the line its comment ends with. -->
{#snippet act(key: string, name: string, run: () => void, on: boolean, primary: boolean, effect: string | null, ending: string | null = null)}
  <button type="button" class="btn" class:primary disabled={!on} aria-describedby={points ? "memo-points" : effect ? `memo-does-${key}` : undefined} onclick={run}>{name}</button>
  <p class="memo-effect" id={`memo-does-${key}`}>
    {#if effect}
      <span>{effect}</span>
      {#if ending}<span data-raw>«{ending}»</span>{/if}
    {/if}
  </p>
{/snippet}

<!-- What the answer writes: the comment, once, then each button with what it does. -->
{#snippet writing(task: TaskDetailView)}
  {#if discards && !(bare && inChat)}<p class="note">{strings.message("memo-not-to-do", { button: discardName })}</p>{/if}
  {#if tooLong}<p class="memo-too-long" role="alert">{strings.message("memo-too-long")}</p>{/if}
  <div class="memo-writes">
    <h3>{strings.message(bare && !planned ? "proposal-will" : "memo-will-write")}</h3>
    <div aria-live="polite">
      {#if chosen && !chosen.writes}
        <p>{strings.message("memo-will-chat")}</p>
      {:else if planned?.comment}
        <p>{strings.message("memo-will-comment")}</p>
        <pre class="memo-comment" data-raw>{planned.comment}</pre>
      {:else if !planned && !bare}
        <p>{strings.message("memo-will-nothing")}</p>
      {/if}
      {#if unsent}<p>{strings.message(bare ? "proposal-unsent" : "proposal-unsent-discard")}</p>{/if}
    </div>
    <div class="memo-actions memo-acts">
      {#if bare}
        {@render act("approve", strings.message("proposal-approve"), () => judge("approve"), !unsent, !unsent, writes(task.approve, "").status)}
        {@render act("discard", discardName, () => judge("discard"), !unsent, false, writes(task.discard, "").status)}
        {#if !inChat}
          {@render act("answer", strings.message("proposal-answer"), () => confirm("answer"), ready, unsent, strings.message("proposal-will-answer", { state: stateName("approved") }))}
        {/if}
      {:else}
        {@render act("answer", confirmName, () => confirm("answer"), ready, true, planned && (planned.status ?? strings.message("memo-will-status-same")))}
        {#if proposal}
          {@render act("discard", discardName, () => judge("discard"), !unsent, false, strings.message(planned?.comment ? "proposal-will-close-alone" : "proposal-will-close", { state: stateName("discarded") }))}
        {:else if discards}
          {@render act("discard", discardName, () => confirm("discard"), ready, false, planned && strings.message("memo-will-discard", { state: stateName("discarded") }), task.discard_line)}
        {/if}
      {/if}
    </div>
  </div>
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
    {#if task.memo}{@render written(strings.message("memo-whole"), task.memo.whole, false)}{/if}
  {:else if bare}
    {#if points}{@render notice()}{/if}
    {#if inChat}
      <p class="note">{strings.message("proposal-session")}</p>
    {:else}
      {#each picks as pick, index (index)}
        <label class="memo-rest">
          <span>{strings.message("proposal-answer-label")}</span>
          <textarea class="memo-words" bind:value={pick.words} maxlength={ANSWER_BYTES} placeholder={strings.message("proposal-answer-placeholder")}></textarea>
        </label>
      {/each}
    {/if}
    {@render writing(task)}
    {#if task.memo}{@render written(strings.message("memo-whole"), task.memo.whole, unfolded)}{/if}
  {:else}
    {#each picks as pick, index (index)}
      {@const ask = asks[index]}
      {@const name = several ? `memo-choice-${ask?.number}` : "memo-choice"}
      <fieldset
        class="memo-options"
        data-ask={several ? index : undefined}
        aria-describedby={points && index === 0 ? "memo-points" : undefined}
        bind:this={groups[index]}
        onfocusin={() => (within = index)}
        onfocusout={() => (within = null)}
      >
        {#if several}
          <legend class="memo-ask"><span class="mono">{ask?.number}.</span> <span data-raw>{ask?.title}</span></legend>
        {:else}
          <legend id="memo-options">{strings.message("memo-options")}</legend>
        {/if}
        {#each ask?.options ?? [] as option, place (option.letter)}
          <label class="memo-option" class:recommended={option.recommended}>
            <input type="radio" {name} value={option.letter} bind:group={pick.choice} />
            <span class="memo-key" class:idle={index !== current} aria-hidden="true">{place + 1}</span>
            <span class="memo-option-text">
              <span class="memo-option-title" data-raw><span class="mono">{option.letter})</span> {option.title}</span>
              {#if option.recommended}<span class="pill accent">{strings.message("memo-recommended")}</span>{/if}
              {#if option.detail}<span class="memo-option-detail" data-raw>{option.detail}</span>{/if}
            </span>
          </label>
        {/each}
        {#if !inChat}
          <label class="memo-option">
            <input type="radio" {name} value="other" bind:group={pick.choice} />
            <span class="memo-key" aria-hidden="true"></span>
            <span class="memo-option-text">{strings.message("memo-other")}</span>
          </label>
        {/if}
        {#if pick.choice === "other" || (unsent && pick.words.trim() !== "")}
          <textarea class="memo-words" bind:value={pick.words} maxlength={ANSWER_BYTES} placeholder={strings.message("memo-other-placeholder")}></textarea>
        {/if}
      </fieldset>
    {/each}
    {#if points}{@render notice()}{/if}
    {#if task.memo}{@render written(strings.message("memo-whole"), task.memo.whole, unfolded)}{/if}
    {#if apart}
      <label class="memo-rest">
        <span>{strings.message("memo-points-answer")}</span>
        <textarea bind:value={rest} maxlength={ANSWER_BYTES} placeholder={strings.message("memo-points-placeholder", { number: task.memo?.unread[0] ?? "" })}></textarea>
      </label>
    {/if}
    {#if choice !== "other" || (unsent && why.trim() !== "")}
      <details class="memo-why">
        <summary>{strings.message("memo-why-toggle")}</summary>
        <textarea bind:value={why} maxlength={ANSWER_BYTES} placeholder={strings.message("memo-why-placeholder")}></textarea>
      </details>
    {/if}
    {#if inChat}<p class="note">{strings.message("proposal-session")}</p>{/if}
    {@render writing(task)}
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
      <h1 tabindex="-1"><span class="issue">#{number}</span> {#if task?.url}<ExternalLink {strings} url={task.url} text={task.title} press={heading} />{:else if task}<span data-raw>{task.title}</span>{/if}</h1>
      {#if task?.url}<LinkNote {strings} press={heading} url={task.url} />{/if}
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
      {#if task.memo.questions.length > 1 && !several}
        {#if !inChat && decided === null}<p class="note">{strings.message("memo-question-many")}</p>{/if}
        {#each task.memo.questions as question, index (index)}
          <p class="memo-text" data-raw>{question.title}: {question.options.map((option: OptionView) => `${option.letter}) ${option.title}`).join(" · ")}</p>
        {/each}
      {/if}
    {:else if !proposal && decided === null}
      <p class="note">{strings.message(task.body ? "memo-none" : "memo-none-bare")}</p>
    {/if}
    {#if fieldsFirst}
      {@render fields(task)}
      {@render answer(task)}
    {:else}
      {@render answer(task)}
      {@render fields(task)}
    {/if}
    {#if proposal || !task.memo}{@render issue(task)}{/if}
  {/if}
</article>

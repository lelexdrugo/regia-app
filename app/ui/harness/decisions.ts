// The memo's commands on fixtures (#477): a synthetic memo for each Decision of the brief's fixture, Proposals approved
// or discarded with their status alone, a session's memo whose first road opens a chat, and a long irreversible memo
// for the first screen at 1024×700. Nothing is written anywhere: the calls are kept in `window.harnessDecided` and
// `window.harnessCopied`, for the proofs. `decide=<outcome>` makes every decision end that way (written by default).
//
// The tracker and the core behind it move with what the owner does (#968): `read` gives the brief of a read made now. A
// task answered is approved, so it no longer waits, unless `then=<task>:<what>,…` says what it does next: `ask`, a
// Decision with another memo; `none`, a Decision with no memo; `same`, the question it had. The journal's rows come with
// each read, and a deferral only while it holds, as `Decisions::today` gives them (app/src-tauri/src/decide.rs);
// `disk=<name>` keeps the journal through a reload, which is the app restarted. The day ends at this machine's midnight,
// by `Date.now()`, which a proof may move.
//
// `memo=<name>` gives every Decision but the session's a memo of the core's corpus, as the core reads it (memos.json,
// #969): several questions, numbered points that are no question. Two controls of prove/memo.js go after its name:
// `:position`, a core that numbers the questions by their place, and `:untold`, one that says nothing of the points left
// out. `:unsplit` is one of prove/links.js: a core that finds no link in the fields (#820). `memo=none` gives them no memo: their question is in the task's text (#972).
//
// `proposal=<shape>` is what the Proposals are (#972). Each has a text of its own, with markup and Markdown that stay
// characters: `long`, one of 16,000 characters; `empty`, none; `letters`, a memo with three options in a comment; `many`,
// one that asks several questions; `session`, one that asks for a session with the owner, and `session-letters` with its
// three roads. `reads=held` refuses the first read of a task and makes each later one wait for `window.harnessRead()`, one
// at a time; with `reads=failing` the last of two is refused, and with `reads=moved` it finds another version.
import type { BriefView, DecidedOutcome, DoneView, MemoView, OptionView, PlanView, StatusView, TaskDetailView, TaskView, TextPart, TextView } from "../src/lib/bindings";
import type { DecisionSource, GateRequest } from "../src/lib/decisions.svelte";
import format from "./decisions.json";
import memos from "./memos.json";

declare global {
  interface Window {
    harnessDecided?: GateRequest[];
    harnessCopied?: number[];
    /** The deferrals the page asked the core to keep: the task and the version. */
    harnessDeferred?: [number, string][];
    /** With `reads=`, answers the oldest read that waits. */
    harnessRead?: () => void;
  }
}

/** The fixture's core: the memo's commands, and what a read of the brief gives at that moment. */
export interface Desk {
  source: DecisionSource;
  read(view: BriefView): BriefView;
}

/** Format v1's prefix of an answer, as the core sends it: a protocol word, never translated, so it is data, in
 * decisions.json, like the tracker's words in the core's format file (#147). */
const PREFIX = format.answer_prefix;

const LONG = Array.from(
  { length: 9 },
  (_, index) =>
    `Paragraph ${index + 1} of a synthetic memo written long on purpose: the fixture's pages, the sizes of its two exports and the notes of three reviews, with every figure spelled out so the text wraps over many lines at the smallest window.`,
).join("\n");

/** The text of an issue as the core gives it, its data block last, of at least `length` characters. */
function issueText(length = 0): TextView {
  const head = [
    "**In brief.** A synthetic proposal: the <b>tool shed</b> moves next to the [greenhouse](https://example.invalid/shed).",
    "1. Which side of the path? A) north · B) south\n2. When? A) before the rain · B) after it",
  ];
  const tail = ["The last line of the synthetic proposal.", "```yaml\nproject: garden\nsize: S\n```"];
  const text = () => [...head, ...tail].join("\n\n");
  for (let n = 1; text().length < length; n++) {
    head.push(`Paragraph ${n} of a text written long on purpose: what the shed holds today, what each path around it is for, and who passes there in a week, so that it wraps over many lines.`);
  }
  return { text: text(), truncated: false };
}

/** A field as the core splits it: words with no link among them, or a lone address. */
function words(text: string): TextPart[] {
  return [{ kind: "words", text }];
}

function address(url: string): TextPart[] {
  return [{ kind: "link", text: url, url, host: null }];
}

function plan(status: StatusView | null, comment: string | null): PlanView {
  return { comment, status };
}

function option(letter: string, title: string, detail: string, recommended: boolean, writes: PlanView | null): OptionView {
  return { letter, title, detail, recommended, writes };
}

/** The memo `memo=` names, as its control has it, or none. */
function corpusMemo(asked: string | null): MemoView | null {
  const [name = "", control] = (asked ?? "").split(":");
  const memo = (memos as Record<string, MemoView>)[name];
  if (!memo) {
    return null;
  }
  return {
    ...memo,
    questions: memo.questions.map((question, index) => (control === "position" ? { ...question, number: index + 1 } : question)),
    unread: control === "untold" ? [] : memo.unread,
    proofs: control === "unsplit" && memo.proofs ? words(memo.proofs.map((part) => part.text).join("")) : memo.proofs,
  };
}

/** The memo of a Decision: three options, B recommended; the session's has a first road that writes nothing. A Proposal
 * is what `shape` says. */
function detailOf(task: TaskView, corpus: MemoView | null, memoless: boolean, shape: string | null): TaskDetailView {
  const decision = task.status === "decision";
  const session = task.number === 105 || (!decision && (shape?.startsWith("session") ?? false));
  const irreversible = task.number === 104;
  const answered = (letter: string, title: string, status: StatusView | null = "approved") => plan(status, `${PREFIX} ${letter}) ${title}`);
  const options = session
    ? [
        option("A", "open the session in a chat", "", true, null),
        option("B", "answer the first three gaps here", "", false, answered("B", "answer the first three gaps here", null)),
        option("C", "go on with the defaults: CSV, weekly", "", false, answered("C", "go on with the defaults: CSV, weekly")),
      ]
    : [
        option("A", "keep the synthetic layout as it is", "", false, answered("A", "keep the synthetic layout as it is")),
        option("B", "use the second synthetic layout", "it reads better at the smallest window", true, answered("B", "use the second synthetic layout")),
        option("C", "drop both and start again", "", false, answered("C", "drop both and start again")),
      ];
  const question = `Which way for ${task.title.toLowerCase()}?`;
  const context = irreversible ? LONG : "The synthetic task needs one choice before it goes on.";
  const fact = irreversible ? LONG : "Two layouts are drawn; both pass the checks.";
  const own: MemoView = {
    question,
    questions: [{ number: null, title: task.title, options, advice: null }],
    unread: [],
    whole: { text: [question, context, fact, ...options.map((option) => `${option.letter}) ${option.title}`)].join("\n\n"), truncated: false },
    at: "2026-12-21T08:00:00Z",
    context: words(context),
    fact: words(fact),
    gaps: session ? words("the budget\nthe deadline\nwho reviews") : null,
    proofs: address("https://github.com/example/tracker/issues/7"),
    criterion: words("reading against speed"),
    advice: "B, because it reads better.",
    silence: words("I stay put."),
  };
  const asked = (): MemoView | null => {
    if (decision) {
      return session ? own : memoless ? null : (corpus ?? own);
    }
    return shape === "many" ? corpusMemo("three-questions") : shape?.endsWith("letters") ? own : null;
  };
  return {
    number: task.number,
    title: task.title,
    status: task.status,
    project: task.project,
    url: `https://github.com/example/tracker/issues/${task.number}`,
    body: !decision && shape === "empty" ? null : issueText(shape === "long" ? 16_000 : 0),
    memo: asked(),
    blocks: task.number === 101 ? [{ number: 140, title: "Draw the welcome screen in the chosen direction", status: "approved" }] : [],
    irreversible,
    session,
    spec_hash: task.number.toString(16).padStart(64, "0"),
    approve: decision ? null : plan("approved", null),
    discard: decision ? null : plan("discarded", null),
    answer_prefix: PREFIX,
    discard_line: format.discard_line,
  };
}

/** The question a task asks after the one answered: other options, C recommended. */
function askedAgain(detail: TaskDetailView): TaskDetailView {
  const second = (letter: string, title: string, recommended = false) => option(letter, title, "", recommended, plan("approved", `${PREFIX} ${letter}) ${title}`));
  const options = [second("A", "print the synthetic proofs first"), second("C", "send them without a print", true)];
  return {
    ...detail,
    status: "decision",
    spec_hash: (detail.number + 0xa000).toString(16).padStart(64, "0"),
    approve: null,
    discard: null,
    memo: {
      question: "The layout is in: are the proofs printed now?",
      questions: [{ number: null, title: detail.title, options, advice: null }],
      unread: [],
      whole: { text: "The layout is in: are the proofs printed now?", truncated: false },
      at: null,
      context: null,
      fact: null,
      gaps: null,
      proofs: null,
      criterion: null,
      advice: null,
      silence: null,
    },
  };
}

const OUTCOMES: readonly DecidedOutcome[] = ["written", "partial", "declined", "changed", "failed"];

export function decisionsOf(brief: BriefView | null, params: URLSearchParams): Desk {
  const tasks = brief ? [...brief.waiting_on_owner, ...brief.session, ...brief.ready, ...brief.in_progress] : [];
  const asked = params.get("decide");
  const outcome: DecidedOutcome = OUTCOMES.find((name) => name === asked) ?? "written";
  window.harnessDecided = [];
  window.harnessCopied = [];
  window.harnessDeferred = [];
  const corpus = corpusMemo(params.get("memo"));
  const memoless = params.get("memo") === "none";
  const reads = params.get("reads");
  let turns = 0;
  const waiting: (() => void)[] = [];
  window.harnessRead = () => waiting.shift()?.();
  const next = new Map((params.get("then") ?? "").split(",").map((entry) => entry.split(":") as [string, string]));
  const disk = params.get("disk");
  const journal: DoneView[] = disk === null ? [] : JSON.parse(sessionStorage.getItem(disk) ?? "[]");
  const keep = (done: Omit<DoneView, "at" | "until">, ago = 0): DoneView => {
    const at = new Date(Date.now() - ago);
    const until = new Date(at);
    until.setHours(24, 0, 0, 0);
    const instant = (date: Date) => date.toISOString().replace(/\.\d+Z$/, "Z");
    const row = { at: instant(at), until: instant(until), ...done };
    journal.push(row);
    if (disk !== null) sessionStorage.setItem(disk, JSON.stringify(journal));
    return row;
  };
  /** What the tracker does with task `number` once it was answered, or none before. */
  const after = (number: number): string | null =>
    journal.some((row) => row.number === number && (row.outcome === "written" || row.outcome === "partial")) ? (next.get(String(number)) ?? "approved") : null;
  const read = (view: BriefView): BriefView => {
    const queue = (tasks: TaskView[]) =>
      tasks.filter((task) => after(task.number) !== "approved").map((task) => (after(task.number) === null || after(task.number) === "same" ? task : { ...task, status: "decision" as const }));
    const waiting = queue(view.waiting_on_owner);
    const holds = (row: DoneView) => journal.filter((other) => other.number === row.number).at(-1) === row && waiting.some((task) => task.number === row.number);
    const rows = journal.filter((row) => Date.now() < Date.parse(row.until ?? "") && (row.decision !== "defer" || holds(row)));
    return { ...view, waiting_on_owner: waiting, session: queue(view.session), done_today: [...view.done_today, ...rows] };
  };
  const source: DecisionSource = {
    task: async (number) => {
      const task = tasks.find((entry) => entry.number === number);
      if (!task) {
        throw `#${number} is not an open task of the tracker`;
      }
      const detail = detailOf(task, corpus, memoless, params.get("proposal"));
      if (reads !== null) {
        const turn = turns++;
        if (turn === 0) {
          throw "the synthetic tracker did not answer";
        }
        await new Promise<void>((resolve) => waiting.push(resolve));
        if (reads === "failing" && turn > 1) {
          throw "the synthetic tracker did not answer";
        }
        return reads === "moved" && turn > 1 ? { ...detail, spec_hash: "f".repeat(64) } : detail;
      }
      switch (after(number)) {
        case "approved":
          return { ...detail, status: "approved" };
        case "ask":
          return askedAgain(detail);
        case "none":
          return { ...detail, status: "decision", memo: null, approve: null, discard: null };
        default:
          return detail;
      }
    },
    decide: async (request) => {
      window.harnessDecided?.push(request);
      const task = tasks.find((entry) => entry.number === request.task_ref);
      const written = outcome === "written" || outcome === "partial";
      const status: StatusView | null = request.decision === "discard" ? "discarded" : "approved";
      return keep({
        number: request.task_ref,
        title: task?.title ?? "",
        decision: request.decision,
        option: request.option,
        outcome,
        status: outcome === "written" ? status : null,
        comment_url: written && (request.option !== null || request.answer_text !== null) ? `https://github.com/example/tracker/issues/${request.task_ref}#issuecomment-1` : null,
        reason: written && outcome === "written" ? null : "the synthetic tracker said no",
      });
    },
    copy: async (number) => {
      window.harnessCopied?.push(number);
    },
    defer: async (number, version) => {
      window.harnessDeferred?.push([number, version]);
      const title = tasks.find((entry) => entry.number === number)?.title ?? "";
      return keep({ number, title, decision: "defer", option: null, outcome: "deferred", status: null, comment_url: null, reason: null }, 8_000);
    },
  };
  return { source, read };
}

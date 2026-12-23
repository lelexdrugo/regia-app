// The memo's commands on fixtures (#477): a synthetic memo for each Decision of the brief's fixture, Proposals approved
// or discarded with their status alone, a session's memo whose first road opens a chat, and a long irreversible memo
// for the first screen at 1024×700. Nothing is written anywhere: the calls are kept in `window.harnessDecided` and
// `window.harnessCopied`, for the proofs. `decide=<outcome>` makes every decision end that way (written by default).
import type { BriefView, DecidedOutcome, OptionView, PlanView, StatusView, TaskDetailView, TaskView } from "../src/lib/bindings";
import type { DecisionSource, GateRequest } from "../src/lib/decisions.svelte";
import format from "./decisions.json";

declare global {
  interface Window {
    harnessDecided?: GateRequest[];
    harnessCopied?: number[];
  }
}

/** Format v1's prefix of an answer, as the core sends it: a protocol word, never translated, so it is data, in
 * decisions.json, like the tracker's words in the core's format file (#147). */
const PREFIX = format.answer_prefix;

const LONG = Array.from(
  { length: 9 },
  (_, index) =>
    `Paragraph ${index + 1} of a synthetic memo written long on purpose: the fixture's pages, the sizes of its two exports and the notes of three reviews, with every figure spelled out so the text wraps over many lines at the smallest window.`,
).join("\n");

function plan(status: StatusView | null, comment: string | null): PlanView {
  return { comment, status };
}

function option(letter: string, title: string, detail: string, recommended: boolean, writes: PlanView | null): OptionView {
  return { letter, title, detail, recommended, writes };
}

/** The memo of a Decision: three options, B recommended; the session's has a first road that writes nothing. */
function detailOf(task: TaskView): TaskDetailView {
  const decision = task.status === "decision";
  const session = task.number === 105;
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
  return {
    number: task.number,
    title: task.title,
    status: task.status,
    project: task.project,
    url: `https://github.com/example/tracker/issues/${task.number}`,
    memo: decision
      ? {
          question: `Which way for ${task.title.toLowerCase()}?`,
          questions: [{ title: task.title, options, advice: null }],
          skipped: [],
          at: "2026-12-21T08:00:00Z",
          context: irreversible ? LONG : "The synthetic task needs one choice before it goes on.",
          fact: irreversible ? LONG : "Two layouts are drawn; both pass the checks.",
          gaps: session ? "the budget\nthe deadline\nwho reviews" : null,
          proofs: "https://github.com/example/tracker/issues/7",
          criterion: "reading against speed",
          advice: "B, because it reads better.",
          silence: "I stay put.",
        }
      : null,
    blocks: task.number === 101 ? [{ number: 140, title: "Draw the welcome screen in the chosen direction", status: "approved" }] : [],
    irreversible,
    session,
    spec_hash: task.number.toString(16).padStart(64, "0"),
    approve: decision ? null : plan("approved", null),
    discard: decision ? null : plan("discarded", null),
    answer_prefix: PREFIX,
  };
}

const OUTCOMES: readonly DecidedOutcome[] = ["written", "partial", "declined", "changed", "failed"];

export function decisionsOf(brief: BriefView | null, params: URLSearchParams): DecisionSource {
  const tasks = brief ? [...brief.waiting_on_owner, ...brief.session, ...brief.ready, ...brief.in_progress] : [];
  const asked = params.get("decide");
  const outcome: DecidedOutcome = OUTCOMES.find((name) => name === asked) ?? "written";
  window.harnessDecided = [];
  window.harnessCopied = [];
  return {
    task: async (number) => {
      const task = tasks.find((entry) => entry.number === number);
      if (!task) {
        throw `#${number} is not an open task of the tracker`;
      }
      return detailOf(task);
    },
    decide: async (request) => {
      window.harnessDecided?.push(request);
      const task = tasks.find((entry) => entry.number === request.task_ref);
      const written = outcome === "written" || outcome === "partial";
      const status: StatusView | null = request.decision === "discard" ? "discarded" : "approved";
      return {
        at: new Date().toISOString().replace(/\.\d+Z$/, "Z"),
        number: request.task_ref,
        title: task?.title ?? "",
        decision: request.decision,
        option: request.option,
        outcome,
        status: outcome === "written" ? status : null,
        comment_url: written && request.decision === "answer" ? `https://github.com/example/tracker/issues/${request.task_ref}#issuecomment-1` : null,
        reason: written && outcome === "written" ? null : "the synthetic tracker said no",
      };
    },
    copy: async (number) => {
      window.harnessCopied?.push(number);
    },
  };
}

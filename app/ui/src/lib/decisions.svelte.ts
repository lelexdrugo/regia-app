// The owner's decisions in the webview (#477, F34): each one waits eight seconds, its time on screen, and only then
// goes to the core (`decide_gate`), which reads the task again, plans the writes and makes them with the CLI's calls.
// `z` undoes the newest decision or deferral still in its seconds; its own notice's button undoes that one. Every
// decision has a timer of its own: another notice, or a second decision, leaves the first one's seconds alone
// (#439/D8, D9). A choice is kept by its ids, the decision and the letter, never by its words (#439/D13). A deferral
// writes nothing on the tracker and keeps its due date (#439/D21); a task decided or deferred offers no deferral
// (#439/D10).
//
// What a row holds out of the queue is judged against a read of the tracker (#968). Up to when that read began the core
// has weighed the journal: a task answered by then and still in its queue is asking again, and it is this page's turn
// only for what came after. A deferral goes to the core once its seconds are over (`defer_gate`), which gives it back
// with each read, after a restart too, and lasts until the day ends or the task changes.
import type { BriefView, DecidedOutcome, DoneDecision, DoneView, GateDecision, TaskDetailView } from "./bindings";

/** The seconds to undo, before anything is sent. */
export const UNDO_SECONDS = 8;

/** `decide_gate`'s arguments, as the threat model lists them (§3.4). */
export interface GateRequest {
  task_ref: number;
  decision: GateDecision;
  option: string | null;
  answer_text: string | null;
  spec_hash: string;
}

/** The app's commands of the memo, or the harness's fixtures. The guided demo keeps no deferral: it calls no command. */
export interface DecisionSource {
  task(number: number): Promise<TaskDetailView>;
  decide(request: GateRequest): Promise<DoneView>;
  copy(number: number): Promise<void>;
  defer?(number: number, specHash: string): Promise<DoneView>;
}

/** A read of the tracker, which the rows are judged against: the brief's, or the dailies' as they opened. */
export interface Reading {
  brief: BriefView;
  /** When it began, in this machine's time. */
  began: number;
  /** The dailies stay as they opened, past midnight too: the brief lets go of what ended with the day. */
  still?: boolean;
}

/** A task as the queue names it: enough for «Done today» and a notice. */
export interface Named {
  number: number;
  title: string;
  due: string | null;
}

/** What a row says was done: the core's word for it, or a Decision discarded, which had an answer too (#972). */
export type Said = DoneDecision | "discard_option" | "discard_words";

/** A row of «Done today»: a decision in its seconds, being written, or answered by the core; or a deferral. */
export interface Done extends Named {
  key: string;
  decision: Said;
  /** The letter chosen, or the letters of an answer to several questions, by their numbers. */
  option: string | null;
  state: "waiting" | "writing" | DecidedOutcome;
  /** When its seconds end, while it waits. */
  deadline: number | null;
  /** When the core had it, or none until then: a read that began later has it from the core. */
  settled: number | null;
  /** The core's own time for it, which tells its line of the journal. */
  at: string | null;
  /** When its day ends, as the core counts days, or none when it did not say. */
  until: number | null;
  /** The core's reason, when not all of it was written. */
  reason: string | null;
}

/** A short notice in the corner. One with `undo` offers to undo the row of that key. */
export interface Notice {
  id: number;
  text: string;
  undo: string | null;
}

/** The states of a decision that hold its task out of the queue. A deferral has a rule of its own (`held`). */
const HOLDING: readonly Done["state"][] = ["waiting", "writing", "written", "partial"];

const NOTICE_MS = 4_000;

/** How often a brief on screen looks at the clock, for what ends with the day. */
const LOOK_MS = 5_000;

/** The last of `rows` that `test` keeps, or none. */
function newest(rows: Done[], test: (row: Done) => boolean): Done | null {
  for (let index = rows.length - 1; index >= 0; index--) {
    const row = rows[index];
    if (row && test(row)) {
      return row;
    }
  }
  return null;
}

export class Decisions {
  /** This session's decisions and deferrals, oldest first. */
  rows: Done[] = $state([]);
  notices: Notice[] = $state([]);
  /** The clock the seconds are drawn with: ticks while something waits. */
  now: number = $state(Date.now());

  readonly source: DecisionSource;
  readonly seconds: number;
  /** Every row holds for as long as this object lives: the guided demo's, whose sample tracker never changes. */
  readonly endless: boolean;
  private timers = new Map<string, ReturnType<typeof setTimeout>>();
  /** The version each deferral still in its seconds is of, by its row's key. */
  private versions = new Map<string, string>();
  private ticker: ReturnType<typeof setInterval> | null = null;
  private next = 0;

  constructor(source: DecisionSource, seconds: number = UNDO_SECONDS, endless = false) {
    this.source = source;
    this.seconds = seconds;
    this.endless = endless;
  }

  /** Whether `reading` may not know `row`, a row of this session: the core had it only after that read began. */
  private news(row: Done, reading: Reading | null): boolean {
    return this.endless || reading === null || row.settled === null || row.settled >= reading.began;
  }

  /** The day of `row` is over. */
  private over(row: Done, reading: Reading | null): boolean {
    return row.until !== null && !reading?.still && this.now >= row.until;
  }

  /** What was done, oldest first, as far as `reading` and this session know: the journal's rows, then the news. */
  private known(reading: Reading | null): Done[] {
    const news = this.rows.filter((row) => this.news(row, reading));
    const journal = (reading?.brief.done_today ?? [])
      .filter((view) => !news.some((row) => row.number === view.number && row.at === view.at))
      .map((view) => this.fromJournal(view, reading?.brief ?? null));
    return [...journal, ...news];
  }

  /** A row of the journal. Its due date is this session's, or for a deferral its task's, which still waits. */
  private fromJournal(view: DoneView, brief: BriefView | null): Done {
    const own = this.rows.find((row) => row.number === view.number && row.at === view.at);
    const task = view.decision === "defer" ? brief?.waiting_on_owner.find((entry) => entry.number === view.number) : undefined;
    return {
      key: `j${view.at}-${view.number}-${view.outcome}`,
      number: view.number,
      title: view.title,
      due: own?.due ?? task?.due ?? null,
      // The letters of several questions went as words, which the core's row does not have: this session's does.
      ...(own ? { decision: own.decision, option: own.option } : saying(view.decision, view.option, view.option !== null || view.comment_url !== null)),
      state: view.outcome,
      deadline: null,
      settled: null,
      at: view.at,
      until: ended(view),
      reason: view.reason,
    };
  }

  /** The row that holds task `number` out of the queue of `reading`, if any. A deferral does while it is the last thing
   * done to the task, until its day ends. An answer does when that read may not know it, or no longer has the task
   * waiting; a task it knows was answered and still has waiting is asking again. */
  held(number: number, reading: Reading | null): Done | null {
    const rows = this.known(reading).filter((row) => row.number === number);
    const last = rows.at(-1);
    if (last?.state === "deferred") {
      return this.over(last, reading) ? null : last;
    }
    const waits = reading?.brief.waiting_on_owner.some((task) => task.number === number) ?? false;
    const said = waits ? this.rows.filter((row) => this.news(row, reading)) : [...rows, ...this.rows];
    return newest(said, (row) => row.number === number && HOLDING.includes(row.state));
  }

  /** «Done today»: what was done, without the rows of a day that is over, nor the deferrals that hold nothing. */
  done(reading: Reading | null): Done[] {
    return this.known(reading).filter(
      (row) => !this.over(row, reading) && (row.state !== "deferred" || this.held(row.number, reading)?.key === row.key),
    );
  }

  /** While a brief is on screen its clock goes on, so what ends with the day ends with nothing pressed. The answer stops
   * it. */
  watch(): () => void {
    const timer = setInterval(() => (this.now = Date.now()), LOOK_MS);
    return () => clearInterval(timer);
  }

  /** The seconds left to undo `row`, or none once they are over. */
  left(row: Done): number | null {
    return row.deadline === null ? null : Math.max(0, Math.ceil((row.deadline - this.now) / 1000));
  }

  /** A decision: it waits its seconds, then goes to the core. A second one on the same task, while the first still
   * waits, takes its place, and the first's timer stops: nothing of the first is sent (#439/D9). A deferral still in its
   * seconds gives way to it too; one the core has stays under it, so undoing the decision leaves the task deferred, as
   * the core still has it. */
  decide(task: Named, request: GateRequest): void {
    for (const row of this.rows.filter((row) => row.number === task.number && this.timers.has(row.key))) {
      this.drop(row.key);
    }
    const key = `d${this.next++}`;
    const letters = request.option ?? lettersOf(request.answer_text);
    this.rows.push({
      ...task,
      key,
      ...saying(request.decision, letters, letters !== null || request.answer_text !== null),
      state: "waiting",
      deadline: Date.now() + this.seconds * 1000,
      settled: null,
      at: null,
      until: null,
      reason: null,
    });
    this.timers.set(
      key,
      setTimeout(() => void this.write(key, request), this.seconds * 1000),
    );
    this.tick();
  }

  /** A deferral of the version `specHash` of a task: it writes nothing on the tracker, can be undone in the same seconds,
   * and only after them is kept on this machine (#968). False on a task already held (#439/D10). */
  defer(task: Named, specHash: string, reading: Reading | null): boolean {
    if (this.held(task.number, reading)) {
      return false;
    }
    const key = `r${this.next++}`;
    this.rows.push({ ...task, key, decision: "defer", option: null, state: "deferred", deadline: Date.now() + this.seconds * 1000, settled: null, at: null, until: null, reason: null });
    this.versions.set(key, specHash);
    this.timers.set(
      key,
      setTimeout(() => void this.keep(key), this.seconds * 1000),
    );
    this.tick();
    return true;
  }

  /** Undoes the newest decision or deferral still in its seconds, and gives it back; none when nothing is left. */
  undo(): Done | null {
    const row = newest(this.rows, (row) => row.deadline !== null && this.timers.has(row.key));
    return row ? this.undoKey(row.key) : null;
  }

  /** Undoes the row of `key`, if it is still in its seconds. */
  undoKey(key: string): Done | null {
    const row = this.rows.find((row) => row.key === key);
    if (!row || !this.timers.has(key)) {
      return null;
    }
    this.drop(key);
    return row;
  }

  /** A notice that goes away by itself; it changes no decision's seconds (#439/D8). */
  notify(text: string, undo: string | null = null): void {
    const id = this.next++;
    this.notices.push({ id, text, undo });
    setTimeout(() => {
      this.notices = this.notices.filter((notice) => notice.id !== id);
    }, NOTICE_MS);
  }

  /** Ends the seconds of every deferral now, as when they are over. */
  keepDeferrals(): void {
    for (const key of [...this.versions.keys()]) {
      clearTimeout(this.timers.get(key));
      void this.keep(key);
    }
  }

  private drop(key: string): void {
    clearTimeout(this.timers.get(key));
    this.timers.delete(key);
    this.versions.delete(key);
    this.rows = this.rows.filter((row) => row.key !== key);
    this.notices = this.notices.filter((notice) => notice.undo !== key);
  }

  /** A deferral past its seconds: the core keeps it, and `z` no longer undoes it. One it does not take lasts until the
   * next read. */
  private async keep(key: string): Promise<void> {
    const specHash = this.versions.get(key);
    this.timers.delete(key);
    this.versions.delete(key);
    const row = this.rows.find((row) => row.key === key);
    if (!row || specHash === undefined) {
      return;
    }
    row.deadline = null;
    try {
      const kept = await this.source.defer?.(row.number, specHash);
      row.at = kept?.at ?? null;
      row.until = kept ? ended(kept) : null;
    } catch {
      // Said by nobody: the task is back at the next read, as one deferred before a restart was.
    }
    row.settled = Date.now();
  }

  private async write(key: string, request: GateRequest): Promise<void> {
    this.timers.delete(key);
    const row = this.rows.find((row) => row.key === key);
    if (!row) {
      return;
    }
    row.state = "writing";
    row.deadline = null;
    try {
      const done = await this.source.decide(request);
      row.state = done.outcome;
      row.reason = done.reason;
      row.at = done.at;
      row.until = ended(done);
    } catch (error) {
      row.state = "failed";
      row.reason = String(error);
    }
    row.settled = Date.now();
  }

  private tick(): void {
    this.now = Date.now();
    if (this.ticker !== null) {
      return;
    }
    this.ticker = setInterval(() => {
      this.now = Date.now();
      if (this.timers.size === 0 && this.ticker !== null) {
        clearInterval(this.ticker);
        this.ticker = null;
      }
    }, 250);
  }
}

/** What a row says of a decision: its letters, if it has any, and for a Decision discarded that there was an answer. A
 * Proposal is discarded with none. */
function saying(decision: DoneDecision, letters: string | null, answered: boolean): Pick<Done, "decision" | "option"> {
  if (decision === "discard" && answered) {
    return { decision: letters === null ? "discard_words" : "discard_option", option: letters };
  }
  return { decision, option: letters };
}

/** The letters of an answer that has them, as the contract writes it: «B», or by number «1: A; 2: B», where an answer in
 * words is a «…» (#969). None for any other. */
function lettersOf(answer: string | null): string | null {
  const first = (answer ?? "").trim().split("\n\n")[0] ?? "";
  if (!/^(?:[A-Z]|\d+: (?:[A-Z]|«.*?»)(?:; \d+: (?:[A-Z]|«.*?»))*)$/.test(first)) {
    return null;
  }
  const short = first.replace(/«.*?»(?=; \d+: |$)/g, "…");
  return /[A-Z]/.test(short) ? short : null;
}

/** When the day of `view` ends, as the core says it. */
function ended(view: DoneView): number | null {
  return view.until === undefined ? null : Date.parse(view.until);
}

// The owner's decisions in the webview (#477, F34): each one waits eight seconds, its time on screen, and only then
// goes to the core (`decide_gate`), which reads the task again, plans the writes and makes them with the CLI's calls.
// `z` undoes the newest decision or deferral still in its seconds; its own notice's button undoes that one. Every
// decision has a timer of its own: another notice, or a second decision, leaves the first one's seconds alone
// (#439/D8, D9). A choice is kept by its ids, the decision and the letter, never by its words (#439/D13). A deferral
// writes nothing and keeps its due date (#439/D21); a task decided or deferred offers no deferral (#439/D10).
import type { DecidedOutcome, DoneView, GateDecision, TaskDetailView } from "./bindings";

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

/** The app's three commands of the memo, or the harness's fixtures. */
export interface DecisionSource {
  task(number: number): Promise<TaskDetailView>;
  decide(request: GateRequest): Promise<DoneView>;
  copy(number: number): Promise<void>;
}

/** A task as the queue names it: enough for «Done today» and a notice. */
export interface Named {
  number: number;
  title: string;
  due: string | null;
}

/** A row of «Done today»: a decision in its seconds, being written, or answered by the core; or a deferral. */
export interface Done extends Named {
  key: string;
  decision: GateDecision | "defer";
  option: string | null;
  state: "waiting" | "writing" | DecidedOutcome | "deferred";
  /** When its seconds end, while it waits. */
  deadline: number | null;
  /** The core's reason, when not all of it was written. */
  reason: string | null;
}

/** A short notice in the corner. One with `undo` offers to undo the row of that key. */
export interface Notice {
  id: number;
  text: string;
  undo: string | null;
}

/** The states that hold a task out of the queue: decided, being decided, or deferred. */
const HOLDING: readonly Done["state"][] = ["waiting", "writing", "written", "partial", "deferred"];

const NOTICE_MS = 4_000;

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
  /** When this session began, to the second: the journal's rows from then on are in `rows`. */
  readonly since: number = Math.floor(Date.now() / 1000) * 1000;
  private timers = new Map<string, ReturnType<typeof setTimeout>>();
  private ticker: ReturnType<typeof setInterval> | null = null;
  private next = 0;

  constructor(source: DecisionSource, seconds: number = UNDO_SECONDS) {
    this.source = source;
    this.seconds = seconds;
  }

  /** The row that holds task `number` out of the queue, if any: the newest. */
  held(number: number): Done | null {
    return newest(this.rows, (row) => row.number === number && HOLDING.includes(row.state));
  }

  /** The seconds left to undo `row`, or none once they are over. */
  left(row: Done): number | null {
    return row.deadline === null ? null : Math.max(0, Math.ceil((row.deadline - this.now) / 1000));
  }

  /** A decision: it waits its seconds, then goes to the core. A second one on the same task, while the first still
   * waits, takes its place, and the first's timer stops: nothing of the first is sent (#439/D9). A deferral of the
   * same task gives way to it. */
  decide(task: Named, request: GateRequest): void {
    for (const row of this.rows.filter((row) => row.number === task.number && (row.state === "waiting" || row.state === "deferred"))) {
      this.drop(row.key);
    }
    const key = `d${this.next++}`;
    this.rows.push({
      ...task,
      key,
      decision: request.decision,
      option: request.option,
      state: "waiting",
      deadline: Date.now() + this.seconds * 1000,
      reason: null,
    });
    this.timers.set(
      key,
      setTimeout(() => void this.write(key, request), this.seconds * 1000),
    );
    this.tick();
  }

  /** A deferral: it writes nothing, and can be undone in the same seconds. False on a task already held (#439/D10). */
  defer(task: Named): boolean {
    if (this.held(task.number)) {
      return false;
    }
    const key = `r${this.next++}`;
    this.rows.push({ ...task, key, decision: "defer", option: null, state: "deferred", deadline: Date.now() + this.seconds * 1000, reason: null });
    this.timers.set(
      key,
      setTimeout(() => this.settle(key), this.seconds * 1000),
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

  private drop(key: string): void {
    clearTimeout(this.timers.get(key));
    this.timers.delete(key);
    this.rows = this.rows.filter((row) => row.key !== key);
    this.notices = this.notices.filter((notice) => notice.undo !== key);
  }

  /** A deferral past its seconds: it stays, and can no longer be undone with `z`. */
  private settle(key: string): void {
    this.timers.delete(key);
    const row = this.rows.find((row) => row.key === key);
    if (row) {
      row.deadline = null;
    }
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
    } catch (error) {
      row.state = "failed";
      row.reason = String(error);
    }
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

/** «Done today» as the journal has it: decisions written by this app earlier today, with what the core answered. Those
 * from `since` on are this session's, already in its rows. */
export function fromJournal(views: DoneView[], since: number): Done[] {
  return views.filter((view) => Date.parse(view.at) < since).map((view, index) => ({
    key: `j${index}`,
    number: view.number,
    title: view.title,
    due: null,
    decision: view.decision,
    option: view.option,
    state: view.outcome,
    deadline: null,
    reason: view.reason,
  }));
}

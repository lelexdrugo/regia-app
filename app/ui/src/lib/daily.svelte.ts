// The dailies in the webview (#479, F36): the queue in the brief's order, the counts the views share (#439/D22), and
// what the closing names besides the journal's answers: the tasks deferred, which the decisions hold, and those taken to
// a chat. The answers themselves are the core's: it reads them from its journal (app/src-tauri/src/daily.rs).
import type { BriefView, ClosedView, DailyView, TaskView } from "./bindings";
import { groups } from "./brief";
import type { Decisions, Reading } from "./decisions.svelte";

/** The app's two commands of the dailies, or the harness's fixtures. */
export interface DailySource {
  read(): Promise<DailyView>;
  close(deferred: number[], discussed: number[]): Promise<ClosedView>;
}

/** The queue: the waiting tasks that need no session, then those that need one, each in the core's order. The brief
 * walks the same list with j and k. */
export function queue(brief: BriefView): TaskView[] {
  const sorted = groups(brief);
  return [...sorted.waiting, ...sorted.session].map((row) => row.task);
}

/** The tasks of `tasks`, the queue of `reading`, still waiting: no decision or deferral holds them. Every count of what
 * waits comes from here. */
export function pending(tasks: TaskView[], decisions: Decisions, reading: Reading | null): TaskView[] {
  return tasks.filter((task) => decisions.held(task.number, reading) === null);
}

/** A project's row of «By project». */
export interface ProjectCount {
  project: string;
  waiting: number;
  ready: number;
  running: number;
}

/** The projects of the brief with what waits for the owner, what is ready and what runs, in the order they come. */
export function byProject(brief: BriefView, decisions: Decisions, reading: Reading | null): ProjectCount[] {
  const rows = new Map<string, ProjectCount>();
  const row = (task: TaskView): ProjectCount => {
    const project = task.project ?? "";
    let found = rows.get(project);
    if (!found) {
      found = { project, waiting: 0, ready: 0, running: 0 };
      rows.set(project, found);
    }
    return found;
  };
  for (const task of pending(queue(brief), decisions, reading)) {
    row(task).waiting++;
  }
  for (const task of brief.ready) {
    row(task).ready++;
  }
  for (const task of brief.in_progress) {
    row(task).running++;
  }
  return [...rows.values()];
}

/** The tasks of `tasks` the owner deferred today, in the brief or here, before a restart too (#968). */
export function deferred(tasks: TaskView[], decisions: Decisions, reading: Reading | null): number[] {
  return tasks.filter((task) => decisions.held(task.number, reading)?.state === "deferred").map((task) => task.number);
}

/** The tasks taken to a chat in these dailies («Let's discuss it»): they stay in the queue. The shell keeps them, so a
 * trip to another screen keeps them too; a closing empties them. */
export class Discussed {
  numbers: number[] = $state([]);

  add(number: number): void {
    if (!this.numbers.includes(number)) {
      this.numbers.push(number);
    }
  }

  has(number: number): boolean {
    return this.numbers.includes(number);
  }

  clear(): void {
    this.numbers = [];
  }
}

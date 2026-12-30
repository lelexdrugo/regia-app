// What the console shows of the core's feed (#481), and nothing it decides: the controller's state, the rounds,
// their order and their failures are the core's (app/src-tauri/src/console.rs). This turns the controller's names
// into the catalog's plain words (N21), puts the controller's rounds and the owner's actions in the order they
// happened (N19), and says the quota as what is left and when it resets (N11).
import type { ConsoleFeedView, ControllerAction, ControllerStatusView, JournalView, LockRowView, RoundView, StepView, WindowView, WordView } from "./bindings";
import type { Catalog } from "./i18n";

/** The console's commands: the app's, or the harness's fixtures. */
export interface ConsoleSource {
  /** The feed with the newest `rounds` rounds, or the core's default. Rejects with the core's error, as text. */
  feed: (rounds: number | null) => Promise<ConsoleFeedView>;
  /** An action of the owner: starting, resuming and one round ask the system's own confirmation first. */
  act: (action: ControllerAction) => Promise<ControllerStatusView>;
  /** The controller's state alone, for a screen without the feed. */
  status: () => Promise<ControllerStatusView>;
  /** The owner won't resume a session the controller left to resume by hand, by its id (#992). The answer is the state
   * after it; rejects with the reason, as text. */
  release: (session: string) => Promise<ControllerStatusView>;
}

/** How often the console reads again while it is shown. */
export const REFRESH_MS = 5000;

/** The rounds the core shows at first, and each «older rounds» adds. */
export const PAGE = 60;

/** A sentence of the catalog for a word of the controller, and the controller's own word when the catalog does not
 * know it: then the person reads what the controller wrote, never a gap. */
export interface Said {
  text: string;
  raw: string | null;
}

/** `idle.wip_limit`, a name of the format, as the catalog's variant `idle-wip_limit`. */
function variant(word: WordView | null): string {
  return word?.name?.replace(/\./g, "-") ?? "";
}

/** The word in the select message `id`: a name the message has no variant for reads as its default, and the
 * controller's own word goes with it. */
export function said(id: string, word: WordView | null, strings: Catalog): Said {
  const text = strings.message(id, { name: variant(word) });
  const fallback = strings.message(id, { name: "" });
  return { text, raw: text === fallback ? (word?.word ?? null) : null };
}

/** What a round did, in a sentence. */
export function roundSaid(round: RoundView, strings: Catalog): Said {
  if (round.kind === "failed") {
    return { text: strings.message("console-round-failed"), raw: null };
  }
  if (round.kind === "wakeup") {
    return { text: strings.message("console-round-wakeup"), raw: null };
  }
  return said("console-decision", round.decision, strings);
}

/** Why the round started nothing or what it found, from the precheck's reason (N21), or none. */
export function roundWhy(round: RoundView, strings: Catalog): Said | null {
  const reason = round.precheck?.reason ?? null;
  return reason ? said("console-reason", reason, strings) : null;
}

/** An entry of the log: a round of the controller, or an action of the owner. */
export type Entry =
  | { by: "controller"; at: number; index: number; round: RoundView }
  | { by: "you"; at: number; index: number; action: JournalView };

export type Filter = "all" | "controller" | "you";

function time(value: string | null): number {
  const at = value ? Date.parse(value) : Number.NaN;
  return Number.isNaN(at) ? Number.NEGATIVE_INFINITY : at;
}

/**
 * The rounds and the owner's actions, newest first, in the order they happened (N19). A round the log wrote without
 * its time keeps the place of the round before it; at the same moment a round comes before an action, as its result
 * does. Nothing moves with activity: the same feed gives the same order.
 */
export function timeline(feed: ConsoleFeedView): Entry[] {
  const entries: Entry[] = [];
  let last = Number.NEGATIVE_INFINITY;
  feed.rounds.forEach((round, index) => {
    const at = time(round.t);
    last = at === Number.NEGATIVE_INFINITY ? last : at;
    entries.push({ by: "controller", at: last, index, round });
  });
  feed.journal.forEach((action, index) => entries.push({ by: "you", at: time(action.t), index, action }));
  const before = (a: Entry, b: Entry): number => {
    if (a.at !== b.at) {
      return a.at > b.at ? -1 : 1;
    }
    if (a.by !== b.by) {
      return a.by === "controller" ? -1 : 1;
    }
    return b.index - a.index;
  };
  return entries.sort(before);
}

/** A round marked as failed by the core, or an action of the owner that failed (N20). */
export function failed(entry: Entry): boolean {
  return entry.by === "controller" ? entry.round.failure : entry.action.outcome === "failed";
}

export function shown(entries: Entry[], filter: Filter, onlyFailures: boolean): Entry[] {
  return entries.filter((entry) => (filter === "all" || entry.by === filter) && (!onlyFailures || failed(entry)));
}

/**
 * The state as the screen says it: the core's, or `waiting` for a controller turned on again while its last run finishes,
 * which starts at that run's end (#958).
 */
export function saidState(status: ControllerStatusView): ControllerStatusView["state"] | "waiting" {
  return status.waiting === "controller" ? "waiting" : status.state;
}

/** The finished steps the console lists, of all the ones it counts: a week can hold hundreds. */
export const ENDED_SHOWN = 20;

/**
 * The registry's steps as the console shows them (#932): the ones not finished, in the registry's order, and apart the
 * ones that ended, the last first. The core says which ended; one in a state it does not know is not one of them.
 */
export function stepsOf(feed: ConsoleFeedView): { open: StepView[]; ended: StepView[] } {
  const ended = feed.steps.filter((step) => step.finished);
  return {
    open: feed.steps.filter((step) => !step.finished),
    ended: ended.sort((a, b) => (time(a.updated) === time(b.updated) ? 0 : time(a.updated) > time(b.updated) ? -1 : 1)),
  };
}

/**
 * How a lock reads (#952): what it is on is in use by this app, while its own controller runs, one run asked for and a run
 * that ends before a stop included; by an agent for a project; or by whoever the core names. The last two have their name
 * beside, which is the holder's as written.
 */
export function inUse(lock: LockRowView, status: ControllerStatusView): { state: string; holder: string | null } {
  if (lock.state !== "held") {
    return { state: lock.state, holder: lock.holder };
  }
  if (lock.controller && (status.state === "on" || status.round || status.stopping)) {
    return { state: "own", holder: null };
  }
  return { state: !lock.holder ? "unnamed" : lock.controller ? "held" : "agent", holder: lock.holder };
}

/** A length of time, in days, hours and minutes, the largest two. */
export function duration(seconds: number, strings: Catalog): string {
  const unit = (value: number, name: string) => new Intl.NumberFormat(strings.language, { style: "unit", unit: name, unitDisplay: "short" }).format(value);
  const total = Math.max(0, Math.round(seconds));
  const days = Math.floor(total / 86_400);
  const hours = Math.floor((total % 86_400) / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  if (days > 0) {
    return hours > 0 ? `${unit(days, "day")} ${unit(hours, "hour")}` : unit(days, "day");
  }
  if (hours > 0) {
    return minutes > 0 ? `${unit(hours, "hour")} ${unit(minutes, "minute")}` : unit(hours, "hour");
  }
  return unit(total > 0 ? Math.max(1, minutes) : 0, "minute");
}

/** The window's name in the catalog's words: the 5-hour window and the week; another name as the probe gave it. */
export function windowName(window: WindowView, strings: Catalog): Said {
  const names: Record<string, string> = { "5h": "console-budget-five", "7d": "console-budget-week" };
  const id = names[window.name];
  return id ? { text: strings.message(id), raw: null } : { text: "", raw: window.name };
}

/** The percent left, rounded, from 0 to 100. */
export function left(window: WindowView): number | null {
  return window.remaining_pct === null ? null : Math.min(100, Math.max(0, Math.round(window.remaining_pct)));
}

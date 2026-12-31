// The guided demo's sample project (#845): one invented project, an open day at a community garden, in the shapes
// the core's commands answer with, so the app's own screens draw it. The structure is typed here, so a change of the
// bindings breaks the build; every text a person reads is in sample.json, in English and Italian, with the format's
// v1 words. The times are counted back from the moment the demo opens, so the dates never look stale.
import type {
  BriefView,
  ConsoleFeedView,
  DailyView,
  DoneView,
  OptionView,
  ReportView,
  RoundView,
  StepView,
  TaskDetailView,
  TaskView,
  TextPart,
  WordView,
} from "../bindings";
import type { LinkedMilestone, MilestoneKind, ProjectSummary, Snapshot, Timeline, Health } from "../moviola/types";
import file from "./sample.json";

/** The sample project's id: the same in every language, as a project's id is. */
export const PROJECT = "open-day";
/** The Decision the tour asks to take, and the Proposal before it. */
export const DECISION = 7;
export const PROPOSAL = 8;
/** The number the first idea left in the demo takes: after every task of the sample. */
export const FIRST_IDEA = 17;

const RAIN = "rain-plan";
const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;

type Texts = Record<string, { en: string; it: string }>;
const TEXTS = file.text as Texts;
const FORMAT = file.format;
const WORDS = FORMAT.words as Record<string, string>;

/** The sample's language: Italian or English, which also stands for any other catalog (the proofs' pseudo-locale). */
export function sampleLanguage(language: string): "en" | "it" {
  return language === "it" ? "it" : "en";
}

/** A word of the controller's log: its name, and the v1 word the log writes. */
function word(name: string): WordView {
  return { name, word: WORDS[name] ?? name };
}

const pad = (n: number): string => String(n).padStart(2, "0");

/** An instant in UTC to the second, as the core writes it. */
export function instant(ms: number): string {
  return new Date(ms).toISOString().replace(/\.\d{3}Z$/, "Z");
}

/** An instant in UTC to the minute, with zero seconds: a note's. */
function minute(ms: number): string {
  return instant(Math.floor(ms / MINUTE) * MINUTE);
}

/** A local day, `YYYY-MM-DD`: a due date. */
function localDay(ms: number): string {
  const date = new Date(ms);
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

/** Local time to the minute with its offset, as the probes write a window's reset. */
function localMinute(ms: number): string {
  const date = new Date(ms);
  const offset = -date.getTimezoneOffset();
  const sign = offset >= 0 ? "+" : "-";
  const hours = pad(Math.floor(Math.abs(offset) / 60));
  return `${localDay(ms)}T${pad(date.getHours())}:${pad(date.getMinutes())}${sign}${hours}:${pad(Math.abs(offset) % 60)}`;
}

/** A note's name, from the UTC minute: `YYYY-MM-DD-HHMM.md`. */
function noteName(ms: number): string {
  const date = new Date(ms);
  return `${date.getUTCFullYear()}-${pad(date.getUTCMonth() + 1)}-${pad(date.getUTCDate())}-${pad(date.getUTCHours())}${pad(date.getUTCMinutes())}.md`;
}

/** A moment's id: 26 characters, as the moviola's records have them. */
function momentId(n: number): string {
  return `01JD${String(n).padStart(22, "0")}`;
}

/** Everything the demo's screens read, in one language, for one opening. */
export interface Sample {
  language: "en" | "it";
  brief: BriefView;
  details: Map<number, TaskDetailView>;
  daily: DailyView;
  portfolio: ProjectSummary[];
  timeline: Timeline;
  snapshots: Map<string, Snapshot>;
  story: string;
  feed: ConsoleFeedView;
  /** A task's title, by number, for what the screens are answered with after an action. */
  title: (number: number) => string;
}

/** The sample in `language`, with its times counted back from `now`. */
export function sampleOf(language: string, now: number): Sample {
  const lang = sampleLanguage(language);
  const say = (key: string): string => TEXTS[key]?.[lang] ?? TEXTS[key]?.en ?? key;
  const title = (number: number): string => say(`task-${number}`);
  const ago = (minutes: number): string => instant(now - minutes * MINUTE);
  const prefix = FORMAT.answer_prefix;

  const task = (number: number, status: TaskView["status"], extra: Partial<TaskView> = {}): TaskView => ({
    number,
    title: title(number),
    status,
    project: PROJECT,
    unblocks: null,
    unblocks_total: null,
    chain: null,
    cycle: false,
    due: null,
    due_soon: false,
    overdue: false,
    ...extra,
  });

  // A decision of earlier today: before midnight's minute, so it is always today's.
  const midnight = new Date(now);
  midnight.setHours(0, 0, 0, 0);
  const earlier = Math.max(1, Math.min(95, Math.floor((now - midnight.getTime()) / MINUTE) - 1));
  const doneToday: DoneView = {
    at: ago(earlier),
    number: 6,
    title: title(6),
    decision: "answer",
    option: "B",
    outcome: "written",
    status: "approved",
    comment_url: null,
    reason: null,
  };

  const brief: BriefView = {
    waiting_on_owner: [
      task(DECISION, "decision", { unblocks: 2, unblocks_total: 3, chain: 3, due: localDay(now + 3 * DAY), due_soon: true }),
      task(PROPOSAL, "proposal", { unblocks: 0, unblocks_total: 0, chain: 1 }),
    ],
    session: [],
    ready: [task(13, "approved", { unblocks: 0, unblocks_total: 0, chain: 1, due: localDay(now + 12 * DAY) }), task(15, "approved", { unblocks: 0, unblocks_total: 0, chain: 1 })],
    in_progress: [task(10, "in_progress"), task(12, "in_progress")],
    graph: null,
    due_ignored: [],
    controller: null,
    dossier: [],
    outside_tracker: {},
    not_ported: [],
    done_today: [doneToday],
  };

  const option = (letter: string, recommended: boolean): OptionView => {
    const name = say(`memo-7-${letter.toLowerCase()}`);
    return {
      letter,
      title: name,
      detail: say(`memo-7-${letter.toLowerCase()}-detail`),
      recommended,
      writes: { comment: `${prefix} ${letter}) ${name}`, status: "approved" },
    };
  };
  /** A field of a memo as the core splits it: the sample's have no link. */
  const words = (text: string): TextPart[] => [{ kind: "words", text }];
  /** The whole text of a sample memo: what its fields say, a paragraph each. */
  const whole = (...parts: string[]) => ({ text: parts.join("\n\n"), truncated: false });
  const hash = (number: number): string => number.toString(16).padStart(64, "0");
  const plain = (number: number, status: TaskView["status"]): TaskDetailView => ({
    number,
    title: title(number),
    status,
    project: PROJECT,
    url: null,
    // The two that wait have a text of their own; what the others would say, no screen of the tour shows.
    body: number === DECISION || number === PROPOSAL ? whole(say(`goal-${number}`)) : null,
    memo: null,
    blocks: [],
    irreversible: false,
    session: false,
    spec_hash: hash(number),
    approve: null,
    discard: null,
    answer_prefix: prefix,
    discard_line: FORMAT.discard_line,
  });
  const details = new Map<number, TaskDetailView>([
    [
      DECISION,
      {
        ...plain(DECISION, "decision"),
        memo: {
          question: say("memo-7-question"),
          questions: [{ number: null, title: title(DECISION), options: [option("A", false), option("B", true), option("C", false)], advice: null }],
          unread: [],
          whole: whole(
            say("memo-7-question"),
            say("memo-7-context"),
            say("memo-7-fact"),
            ["a", "b", "c"].map((letter) => `${letter.toUpperCase()}) ${say(`memo-7-${letter}`)}: ${say(`memo-7-${letter}-detail`)}`).join("\n"),
            say("memo-7-advice"),
          ),
          at: ago(26 * 60),
          context: words(say("memo-7-context")),
          fact: words(say("memo-7-fact")),
          gaps: null,
          proofs: words(say("memo-7-proofs")),
          criterion: words(say("memo-7-criterion")),
          advice: say("memo-7-advice"),
          silence: words(say("memo-7-silence")),
        },
        blocks: [
          { number: 9, title: title(9), status: "approved" },
          { number: 11, title: title(11), status: "approved" },
        ],
      },
    ],
    [
      PROPOSAL,
      {
        ...plain(PROPOSAL, "proposal"),
        memo: {
          question: say("memo-8-question"),
          questions: [],
          unread: [],
          whole: whole(say("memo-8-question"), say("memo-8-context"), say("memo-8-fact"), say("memo-8-advice")),
          at: ago(5 * 60),
          context: words(say("memo-8-context")),
          fact: words(say("memo-8-fact")),
          gaps: null,
          proofs: null,
          criterion: null,
          advice: say("memo-8-advice"),
          silence: words(say("memo-8-silence")),
        },
        approve: { comment: null, status: "approved" },
        discard: { comment: null, status: "discarded" },
      },
    ],
    [10, plain(10, "in_progress")],
    [12, plain(12, "in_progress")],
    [13, plain(13, "approved")],
    [15, plain(15, "approved")],
  ]);

  // The dailies: the last ones were yesterday, a little earlier than now.
  const last = Math.floor((now - 26 * 60 * MINUTE) / MINUTE) * MINUTE;
  const report = (number: number, kind: string, daysAgo: number): ReportView => {
    const date = localDay(now - daysAgo * DAY);
    return { path: `.regia/report/${date}-${number}-${kind}.md`, date, task: number, kind, summary: say(`report-${number}`) };
  };
  const daily: DailyView = {
    brief,
    opened: instant(now),
    note: noteName(now),
    last_note: noteName(last),
    home: true,
    since: [{ project: PROJECT, at: minute(last), note: noteName(last) }],
    stories: [
      {
        project: PROJECT,
        since: minute(last),
        closed: [
          { number: 5, title: title(5), url: null },
          { number: 6, title: title(6), url: null },
        ],
        changed: 3,
        reports: [report(5, "done", 1), report(DECISION, "gate", 1), report(PROPOSAL, "proposal", 0)],
        commits: 4,
        decisions: 1,
        in_brief: say("daily-in-brief"),
      },
    ],
    idle: [],
    unread: [],
    about: [
      { number: DECISION, url: null, goal: say("goal-7"), report: report(DECISION, "gate", 1) },
      { number: PROPOSAL, url: null, goal: say("goal-8"), report: report(PROPOSAL, "proposal", 0) },
    ],
  };

  // The moviola: ten moments on two directions, the rain plan opened, then joined back into the main line.
  const main = FORMAT.main_direction;
  const at9 = (daysAgo: number): number => {
    const day = new Date(now - daysAgo * DAY);
    day.setHours(9, 30, 0, 0);
    return day.getTime();
  };
  const moment = (n: number, daysAgo: number, kind: MilestoneKind, direction: string, parents: number[], health: Health, issues: number[], opens: string | null = null): LinkedMilestone => ({
    id: momentId(n),
    ts: instant(at9(daysAgo) + n * MINUTE),
    kind,
    title: say(`moment-${n}`),
    direction,
    parents: parents.map(momentId),
    health,
    opens_direction: opens,
    refs: { issue: issues, commit: [], report: [] },
    process: null,
    author: { role: FORMAT.chronicler, agent: "claude", model: null, session: null },
    links: { issue: issues.map((issue) => ({ text: `#${issue}`, url: null })), commit: [], report: [] },
  });
  const milestones: LinkedMilestone[] = [
    moment(1, 20, "milestone", main, [], "healthy", [1]),
    moment(2, 18, "milestone", main, [1], "healthy", [5]),
    moment(3, 15, "decision", main, [2], "healthy", [6]),
    moment(4, 13, "exploration", RAIN, [3], "at_risk", [], RAIN),
    moment(5, 11, "milestone", RAIN, [4], "healthy", []),
    moment(6, 9, "milestone", main, [3], "healthy", [5]),
    moment(7, 7, "rejoin", main, [6, 5], "healthy", []),
    moment(8, 5, "milestone", main, [7], "healthy", [10]),
    moment(9, 3, "exception", main, [8], "at_risk", [9]),
    // The ideas of the Inbox, which no screen lists: the last moment names them, with their numbers.
    moment(10, 1, "gate", main, [9], "waiting_on_owner", [DECISION, 14, 16]),
  ];
  const timeline: Timeline = {
    project: PROJECT,
    project_url: null,
    main_direction: main,
    milestones,
    directions: [{ id: RAIN, title: say("rain"), opened_by: momentId(4), status: "rejoined", reason: say("rain-reason") }],
    aggregates: [],
  };
  const snapshot = (n: number, changed: string[], risks: string[], open: string[]): Snapshot => {
    const found = milestones[n - 1];
    return {
      id: momentId(n),
      ts: found?.ts ?? null,
      in_brief: say(`snap-${n}-brief`),
      changed,
      direction: null,
      open_decisions: open,
      risks,
      next: say(`snap-${n}-next`),
      changed_claims: [],
      deviations: [],
      process: null,
    };
  };
  const snapshots = new Map<string, Snapshot>([
    [momentId(1), snapshot(1, [], [], [])],
    [momentId(3), snapshot(3, [say("snap-3-changed")], [], [])],
    [momentId(7), snapshot(7, [say("snap-7-changed")], [], [])],
    [momentId(9), snapshot(9, [], [say("snap-9-risk")], [])],
    [momentId(10), snapshot(10, [say("snap-10-inbox")], [], [say("snap-10-open")])],
  ]);
  const first = milestones[0];
  const newest = milestones[milestones.length - 1];
  const portfolio: ProjectSummary[] = [
    {
      id: PROJECT,
      title: say("project"),
      milestones: milestones.length,
      directions: 2,
      health: "waiting_on_owner",
      last: newest ? { id: newest.id, ts: newest.ts, kind: newest.kind, title: newest.title, direction: newest.direction } : null,
      from: first?.ts ?? null,
      to: newest?.ts ?? null,
    },
  ];
  const story = [
    `# ${say("project")}`,
    "",
    ...milestones.map((entry) => `- ${localDay(Date.parse(entry.ts))} · ${entry.title}`),
    "",
    `## ${say("rain")}`,
    "",
    say("rain-reason"),
    "",
  ].join("\n");

  // The console: on since three days, a run every fifteen minutes, one step at work and the two before it finished.
  const round = (n: number, minutesAgo: number, launched: boolean, reason: string): RoundView => ({
    kind: "tick",
    t: ago(minutesAgo),
    round: 112 + n,
    decision: word(launched ? "launch" : "idle"),
    precheck: { exit: launched ? 0 : 3, outcome: word(launched ? "new_activity" : "idle"), reason: word(reason), error: null },
    projects: launched ? [{ project: PROJECT, outcome: null, reason: null, action: word("launched"), error: null }] : [],
    launched: [],
    error: null,
    budget_alarm: false,
    failure: false,
  });
  const step = (state: "alive" | "finished", started: number, updated: number): StepView => ({
    project: PROJECT,
    service: "claude",
    model: "opus",
    effort: "high",
    surface: null,
    state: word(state),
    finished: state === "finished",
    started: ago(started),
    updated: ago(updated),
  });
  const feed: ConsoleFeedView = {
    status: {
      state: "on",
      round: false,
      stopping: false,
      waiting: null,
      consent_at: ago(3 * 24 * 60),
      permissions: [{ service: "claude", flag: "--dangerously-skip-permissions" }],
      blocked_by: null,
      error: null,
      minutes: 15,
      agent: { service: "claude", model: "opus", effort: "high" },
      next_agent: null,
    },
    rounds: [
      round(0, 95, true, "new_activity.reports"),
      round(1, 80, false, "idle.work_in_progress"),
      round(2, 65, false, "idle.work_in_progress"),
      round(3, 50, true, "new_activity.answers"),
      round(4, 35, false, "idle.waiting_on_owner"),
      round(5, 20, true, "new_activity.inbox"),
      round(6, 5, false, "idle.work_in_progress"),
    ],
    more: false,
    journal: [{ t: ago(3 * 24 * 60), action: "start", outcome: "done", detail: null, consent: true }],
    steps: [step("finished", 95, 82), step("finished", 50, 37), step("alive", 20, 2)],
    locks: [
      { project: "controller", controller: true, state: "held", holder: "app", expires_in_s: 540 },
      { project: PROJECT, controller: false, state: "held", holder: "orchestrator", expires_in_s: 1500 },
    ],
    budget: {
      read: true,
      generated: ago(1),
      error: null,
      providers: [
        {
          provider: "claude",
          status: "ok",
          plan: null,
          reason: null,
          windows: [
            { name: "5h", state: "open", used_pct: 34, remaining_pct: 66, reset: localMinute(now + 2 * 60 * MINUTE), reset_in_s: 2 * 60 * 60, reason: null },
            { name: "7d", state: "open", used_pct: 18, remaining_pct: 82, reset: localMinute(now + 4 * DAY), reset_in_s: 4 * 24 * 60 * 60, reason: null },
          ],
        },
      ],
    },
    warnings: null,
    projects: {
      read: true,
      error: null,
      cards: [{ project: PROJECT, dossier: [], uncommitted: 0, last: { project: PROJECT, outcome: null, reason: null, action: word("launched"), error: null }, last_t: ago(20) }],
    },
    project_url: null,
    refused: [],
  };

  return { language: lang, brief, details, daily, portfolio, timeline, snapshots, story, feed, title };
}

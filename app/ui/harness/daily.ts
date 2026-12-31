// The dailies' fixtures (#479): the brief's fixture as their queue, the story of daily.json, and a close that writes
// nothing and answers as the core would, from the harness's decisions (`window.harnessDecided`). The calls are kept in
// `window.harnessClosed`, for the proofs. `close=fail` makes the close refuse, as a note already there does;
// `home=none` is a computer with no folder for the notes, `home=first` one whose tracker has no project yet either, and
// `sync=no_remote` a folder with no copy elsewhere (#975); `closed=<n>` gives the first project that many tasks closed, twelve
// at most, with long titles (#965); `worst` stretches every text and count. The dailies opened long ago, before
// anything the proofs do; with `disk=` (decisions.ts) they open at their first read instead, with the queue of that
// moment, and stay so until they close, as the core keeps them (#968).
import type { BriefView, ClosedView, DailyView, IssueLinkView, ReportView } from "../src/lib/bindings";
import { type DailySource, queue } from "../src/lib/daily.svelte";
import story from "./daily.json";
import type { Desk } from "./decisions";

declare global {
  interface Window {
    harnessClosed?: { deferred: number[]; discussed: number[] }[];
  }
}

type Story = Omit<DailyView, "brief" | "home">;

const HOSTILE = '<img src=x onerror="window.__pwned=1"> ‹U+202E›evil‹U+202C› مشروع 既定 🏳️‍🌈';

/** Every text long, every count large, markup and other scripts in the texts. */
function worst(daily: DailyView): DailyView {
  const long = (text: string) => `${text} ${HOSTILE} `.repeat(6).trim();
  const report = (entry: ReportView): ReportView => ({ ...entry, summary: long(entry.summary), kind: "an-unknown-kind-of-report" });
  const projects = [...new Set(daily.brief.waiting_on_owner.map((task) => task.project ?? ""))].filter((project) => project !== "");
  return {
    ...daily,
    stories: projects.slice(0, 3).map((project, index) => ({
      project,
      since: daily.since[0]?.at ?? "2026-03-03T08:15:00Z",
      // As long as the core lets a title be.
      closed: Array.from({ length: 40 }, (_, at) => ({ number: 2147483000 + at + index, title: `${[...long("A task closed.")].slice(0, 199).join("")}…`, url: null })),
      changed: 2147483647,
      reports: (story.stories[0]?.reports ?? []).map((entry) => report(entry as ReportView)),
      commits: 2147483647,
      decisions: 99999,
      in_brief: long("The last milestone says this."),
    })),
    idle: projects.slice(3),
    unread: [{ project: projects[0] ?? "x", reason: long("the moviola could not read the facts") }],
    about: daily.brief.waiting_on_owner.map((task) => ({
      number: task.number,
      url: `https://github.com/example/tracker/issues/${task.number}`,
      goal: long("What the spec wants."),
      report: report(story.about[0]?.report as ReportView),
    })),
  };
}

export function dailyOf(brief: BriefView | null, data: string, params: URLSearchParams, error: string, desk: Desk): DailySource {
  window.harnessClosed = [];
  if (data === "loading") {
    return { read: () => new Promise<DailyView>(() => {}), close: () => new Promise<ClosedView>(() => {}) };
  }
  if (data === "error" || brief === null) {
    // The app's command rejects with the core's error, as text.
    return { read: () => Promise.reject(error), close: () => Promise.reject(error) };
  }
  const { many, ...base } = story as unknown as Story & { many: IssueLinkView[] };
  let daily: DailyView = {
    ...base,
    about: base.about.map((entry) => ({ ...entry, url: `https://github.com/example/tracker/issues/${entry.number}` })),
    brief,
    home: !params.has("home"),
  };
  if (params.get("home") === "first") {
    daily = { ...daily, since: [], last_note: null };
  }
  const closed = params.get("closed");
  if (closed !== null) {
    daily = { ...daily, stories: daily.stories.map((each, index) => (index === 0 ? { ...each, closed: many.slice(0, Number(closed)) } : each)) };
  }
  if (data === "empty") {
    daily = { ...daily, stories: [], idle: [], unread: [], about: [] };
  } else if (data === "worst") {
    daily = worst(daily);
  }
  let open: DailyView | null = null;
  return {
    read: async () => {
      if (!params.has("disk")) return daily;
      open ??= { ...daily, opened: new Date(Date.now()).toISOString().replace(/\.\d+Z$/, "Z"), brief: desk.read(brief) };
      return { ...open, brief: { ...open.brief, done_today: desk.read(brief).done_today } };
    },
    close: async (deferred, discussed) => {
      window.harnessClosed?.push({ deferred, discussed });
      if (params.get("close") === "fail") {
        throw `the note ${daily.note} is there already: these dailies are closed`;
      }
      // As the core answers (crates/regia-runtime/src/daily.rs, `closing`): a decision that reached the tracker, then
      // the chat, then the deferral, then a decision that reached nothing, which stays in the queue.
      const numbers = queue(open?.brief ?? brief).map((task) => task.number);
      open = null;
      const asked = new Set((window.harnessDecided ?? []).map((request) => request.task_ref).filter((number) => numbers.includes(number)));
      const reached = !["declined", "changed", "failed"].includes(params.get("decide") ?? "");
      const decided = reached ? asked : new Set<number>();
      const said = (number: number): string =>
        decided.has(number)
          ? "answered"
          : discussed.includes(number)
            ? "to discuss"
            : deferred.includes(number)
              ? "deferred"
              : asked.has(number)
                ? "not applied"
                : "not reached";
      const alone = params.get("sync") === "no_remote";
      const text = [`# ${daily.note}`, "", ...numbers.map((number) => `- #${number} ${said(number)}`)].join("\n");
      return {
        note: daily.note,
        text,
        sync: alone ? "no_remote" : "pushed",
        sha: alone ? null : "0123456789abcdef0123456789abcdef01234567",
        reason: null,
        applied: decided.size,
        left: numbers.length - decided.size,
      };
    },
  };
}

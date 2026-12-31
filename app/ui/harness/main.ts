// The harness's page: one view of the app on one fixture, chosen by the address, for the proofs of prove/
// (README.md). #/<view>?data=<state>&lang=<it|en|xx>. Once the view is drawn, <html data-settled> holds the
// address, and the proofs wait for it. The app's sections are the whole shell on that fixture: moving between
// them with the same fixture leaves the shell mounted, as the app does, and the shell says when it has drawn.
// Test only: none of this is in the app's bundle.
import "../src/tokens.css";
import "../src/app.css";

import { mount, tick, unmount } from "svelte";

import { invoke } from "@tauri-apps/api/core";

import tauri from "../../src-tauri/tauri.conf.json";
import type {
  BriefView,
  ConsoleFeedView,
  ControllerAction,
  ControllerStateView,
  Document,
  JournalView,
  MachineSectionsView,
  Settings,
  SettingsChange,
  Unchecked,
  UncheckedCause,
  UncheckedPlace,
} from "../src/lib/bindings";
import type { ConsoleSource } from "../src/lib/console";
import DocumentView from "../src/lib/content/Document.svelte";
import { type Catalog, catalog } from "../src/lib/i18n";
import type { OpenLink } from "../src/lib/links.svelte";
import { DENSITIES, DIRECTIONS, draw } from "../src/lib/look";
import type { ListMode } from "../src/lib/moviola/listbox";
import type { MoviolaSource, ProjectSummary, Snapshot, Timeline } from "../src/lib/moviola/types";
import { benchList, type ListBench } from "./bench";
import { dailyOf } from "./daily";
import { decisionsOf, type Desk } from "./decisions";
import { type DemoFactory, movedTo, sampleDemo } from "../src/lib/demo/sources";
import { sessionsOf } from "./session";
import { SECTIONS } from "../src/lib/route";
import { Updates } from "../src/lib/updates.svelte";
import { appRenderer, type Check, type CorpusCase, loadFonts, type Renderer, v07 } from "../src/lib/v07";
import App from "../src/App.svelte";
import briefs from "./brief.json";
import consoles from "./console.json";
import Control from "./Control.svelte";
import corpusFile from "./corpus.json";
import documentsFile from "./documents.json";
import moviolaFile from "./moviola.json";
import storiesFile from "./stories.json";
import { pseudo } from "./pseudo";
import Speaking from "./Speaking.svelte";
import Stopped from "./Stopped.svelte";
import { signedTimeline, syntheticTimeline } from "./synthetic";
import { leversOf } from "./levers";
import { setupOf } from "./setup";

declare global {
  interface Window {
    /** What the V07 view found, for prove/v07.js. */
    harnessChecks?: Check[];
    /** Every change the shell asked to save, in order, for the proofs of the settings. */
    harnessSaved?: SettingsChange[];
    /** What the bench of the list of moments measured (#490), for prove/bench.mjs --list. */
    benchList?: ListBench;
    /** Every action the console asked of the controller, in order, for prove/console.js. */
    harnessActed?: ControllerAction[];
    /** Every session let go (#992), in order, for prove/console.js. */
    harnessLetGo?: string[];
    /** With `machine=hold`, answers the brief's second phase that waits (#450), for prove/brief.js. */
    harnessRelease?: () => void;
    /** Changes the language of `#/speaking`'s memo, for prove/queue.js. */
    harnessSpeak?: (language: string) => void;
    /** Every command of the app something asked for, through Tauri's own `invoke`: the harness has no core, so the
     * guided demo's proof (#845) can count them. */
    harnessInvoked?: string[];
    /** Every address the page asked to open in the browser, in order (#820), for prove/links.js: nothing opens here. */
    harnessOpened?: string[];
    /** Every call to the harness's own sources, `source.method`: the guided demo must call none of them (#845). */
    harnessOuter?: string[];
  }
}

// Tauri's `invoke` hands each command to this object: here it only writes the command down and refuses it, as a
// webview with no core would. The app's sources never reach it in the harness, which gives them fixtures.
window.harnessInvoked = [];
(window as unknown as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
  invoke: (command: string) => {
    window.harnessInvoked?.push(command);
    return Promise.reject(new Error(`the harness has no core: ${command}`));
  },
};

window.harnessOpened = [];
/** The browser of paper: it keeps the address, and answers what `link=` asks: `failed`, `refused`, `declined`, `lost` for a
 * core that does not answer, or `held`, which never does; it opens otherwise. */
function openLinkOf(params: URLSearchParams): OpenLink {
  return async (url) => {
    window.harnessOpened?.push(url);
    switch (params.get("link")) {
      case "failed":
        return { kind: "failed", reason: "no browser on this machine" };
      case "refused":
        return { kind: "refused", reason: "scheme" };
      case "declined":
        return { kind: "declined" };
      case "lost":
        throw new Error("the core did not answer");
      case "held":
        return new Promise(() => {});
      default:
        return { kind: "opened" };
    }
  };
}

window.harnessOuter = [];
/** `source` with each of its methods counted in `window.harnessOuter` before it answers. */
function counted<T extends object>(name: string, source: T): T {
  return new Proxy(source, {
    get(target, key, receiver) {
      const value: unknown = Reflect.get(target, key, receiver);
      if (typeof value !== "function") return value;
      return (...args: unknown[]) => {
        window.harnessOuter?.push(`${name}.${String(key)}`);
        return (value as (...given: unknown[]) => unknown).apply(target, args);
      };
    },
  });
}

/** A function of the harness's own, counted as `counted` counts a source's methods. */
function countedCall<A extends unknown[], R>(name: string, call: (...args: A) => R): (...args: A) => R {
  return (...args: A) => {
    window.harnessOuter?.push(name);
    return call(...args);
  };
}

/**
 * The guided demo's sources for the address (#845): the product's own, or, with `demo=leak`, the negative control of
 * prove/demo.js, whose decision also asks the core for `decide_gate` once, as a source that called a command would.
 */
function demoOf(params: URLSearchParams): DemoFactory {
  if (params.get("demo") !== "leak") return sampleDemo;
  return (language) => {
    const sources = sampleDemo(language);
    const decide = sources.decisionSource.decide;
    return {
      ...sources,
      decisionSource: {
        ...sources.decisionSource,
        decide: (request) => {
          void invoke("decide_gate", { request }).catch(() => {});
          return decide(request);
        },
      },
    };
  };
}

/**
 * The settings of the address (`dir`, `density`), as the app's index.html arrives drawn in them, and a save that
 * keeps what it was asked. `save=fail` refuses every save, as a system without a configuration folder would.
 */
function settingsOf(params: URLSearchParams): { settings: Settings; save: (change: SettingsChange) => Promise<Settings> } {
  const direction = DIRECTIONS.find((name) => name === params.get("dir")) ?? "montaggio";
  const density = DENSITIES.find((name) => name === params.get("density")) ?? "compact";
  let settings: Settings = {
    direction,
    density,
    language: null,
    open_at_login: params.get("login") === "on",
    host_tabs: params.get("tabs") === "close" ? "close" : "keep_open",
  };
  draw(settings);
  window.harnessSaved = [];
  const save = (change: SettingsChange) => {
    window.harnessSaved?.push(change);
    if (params.get("save") === "fail") {
      return Promise.reject("this system has no configuration folder");
    }
    settings = { ...settings, ...change };
    return Promise.resolve(settings);
  };
  return { settings, save };
}

interface Source {
  name: string;
  markdown: string;
}

// The core wrote these trees, and app/src-tauri/src/ipc.rs keeps both files current: JSON widens their kinds
// to strings, so they are typed here, once.
const corpus = corpusFile as unknown as (CorpusCase & Source)[];
const documents = documentsFile as unknown as (Source & { document: Document })[];

// Written by hand in the shape of ipc.rs's BriefView: JSON widens its enums to strings, so they are typed here, once.
const fixtures = briefs as unknown as Record<"demo" | "worst" | "empty" | "one", BriefView> & {
  /** What a check could not look at (#932), an entry a cause, for `unchecked=`. */
  unchecked: Record<UncheckedCause, Unchecked>;
  /** Where git did not read for a reason the core knows (#954), for `why=`. */
  whys: UncheckedPlace[];
  error: string;
};
const BRIEFS: Record<string, BriefView> = { demo: fixtures.demo, worst: fixtures.worst, empty: fixtures.empty, one: fixtures.one };

/** 1,284 tasks, the UX prototype's longest queue: the demo's tasks over and over, numbered anew. */
function huge(): BriefView {
  const { waiting_on_owner, ready, in_progress } = fixtures.demo;
  const tasks = (from: BriefView["ready"], first: number, count: number) =>
    Array.from({ length: count }, (_, index) => ({ ...from[index % from.length]!, number: first + index }));
  return {
    ...fixtures.demo,
    waiting_on_owner: tasks(waiting_on_owner, 10_000, 412),
    session: [],
    ready: tasks(ready, 20_000, 640),
    in_progress: tasks(in_progress, 30_000, 232),
  };
}

function fixtureOf(data: string): BriefView {
  const view = data === "huge" ? huge() : BRIEFS[data];
  if (!view) {
    throw new Error(`no brief fixture named ${data}`);
  }
  return view;
}

/**
 * The app's updates on a fixture (#834): `update=ready` has a release waiting, so the notice shows in the corner and
 * Settings offers the restart; `update=failed` is an install that failed. None otherwise, as in a smoke build.
 */
function updatesOf(params: URLSearchParams): Updates | null {
  const kind = params.get("update");
  if (kind !== "ready" && kind !== "failed") {
    return null;
  }
  const updates = new Updates({
    version: "0.0.6",
    check: () => Promise.resolve(kind === "ready" ? { kind: "ready", version: "0.0.7" } : { kind: "up_to_date" }),
    install: () => Promise.reject(new Error("the harness installs nothing")),
  });
  if (kind === "failed") {
    updates.installFailed = true;
  }
  return updates;
}

/**
 * The brief's answer for the address. A negative control of prove/brief.js changes what the view is given, as a
 * view with the mistake would show it: `sort=number`, each list sorted by number. What the owner did before a read is in
 * it, by `desk` (#968); `slow=<ms>` makes each read take that long, and give what was there when it began.
 */
function brief(data: string, params: URLSearchParams, desk: Desk): () => Promise<BriefView> {
  if (data === "loading") {
    return () => new Promise<BriefView>(() => {});
  }
  if (data === "error") {
    // The app's command rejects with the core's error, as text.
    return () => Promise.reject(fixtures.error);
  }
  // The fixture is looked up when the brief asks for it: the console's own states (paused, blocked…) have no brief,
  // and the console never asks. Its sections of this machine come in the second phase, as `get_brief` leaves them
  // empty (#450).
  const first = () => {
    let view = fixtureOf(data);
    if (params.get("sort") === "number") {
      const sorted = (tasks: BriefView["ready"]) => [...tasks].sort((a, b) => a.number - b.number);
      view = { ...view, waiting_on_owner: sorted(view.waiting_on_owner), session: sorted(view.session), ready: sorted(view.ready), in_progress: sorted(view.in_progress) };
    }
    const read = { ...desk.read(view), dossier: [], outside_tracker: {} };
    const slow = Number(params.get("slow") ?? 0);
    return slow === 0 ? Promise.resolve(read) : new Promise<BriefView>((resolve) => setTimeout(() => resolve(read), slow));
  };
  // phases=one: the negative control of prove/brief.js, a view that draws nothing until the second phase answers, and
  // nothing at all if it fails, as the brief did in one read.
  if (params.get("phases") === "one") {
    const second = machine(data, params);
    return async () => {
      const [view, sections] = await Promise.all([first(), second()]);
      return { ...view, ...sections };
    };
  }
  return first;
}

/** The answers that wait, with `machine=hold`: `window.harnessRelease` gives each its fixture's sections. */
let held: (() => void)[] = [];

/**
 * The brief's second phase for the address (#450), which the dailies ask too (#965): the fixture's dossiers and
 * commitments outside the tracker, at once; `branches=<n>` adds to the first project of the dossiers' warnings that many
 * branches not pushed, a warning each (#966); `machine=hold` waits until the proof calls `window.harnessRelease()`; `machine=error` is the command's
 * rejection. `unchecked=<cause>,…` adds what a check could not look at (#932), by its cause, `all` for each of them;
 * `why=<why>,…` gives git's entry the places of the reasons the core knows (#954) in place of its own, `all` every one of
 * them and its own; `details=open` opens what the source said. `offtracker=none` leaves the block with no finding.
 * `again=<kind>` is what a Retry gets (#952), once the proof calls
 * `window.harnessRelease()`: `clean`, every check run; `same`, the same answer; `error`, the command's rejection.
 */
function machine(data: string, params: URLSearchParams): () => Promise<MachineSectionsView> {
  const kind = params.get("machine");
  if (data === "loading" || data === "error") {
    // The queue never reads: nobody asks.
    return () => new Promise<MachineSectionsView>(() => {});
  }
  const again = params.get("again");
  if (kind === "error" && again === null) {
    return () => Promise.reject(fixtures.error);
  }
  const sections = (): MachineSectionsView => {
    const view = fixtureOf(data);
    const asked = params.get("unchecked")?.split(",") ?? [];
    const whys = params.get("why")?.split(",") ?? [];
    const known = fixtures.whys.filter(({ why }) => whys.includes("all") || (why !== null && whys.includes(why)));
    const unchecked = Object.values(fixtures.unchecked)
      .filter(({ cause }) => asked.includes(cause) || asked.includes("all"))
      .map((entry) => (entry.cause === "git" && known.length > 0 ? { ...entry, places: whys.includes("all") ? [...known, ...entry.places] : known } : entry));
    const branches = view.dossier.slice(0, 1).flatMap((first) =>
      Array.from({ length: Number(params.get("branches") ?? 0) }, (_, at) => ({ ...first, problem: "branch_not_pushed" as const, branch: `side-${at + 1}`, ahead: null })),
    );
    return { dossier: [...view.dossier, ...branches], outside_tracker: params.get("offtracker") === "none" ? {} : view.outside_tracker, unchecked };
  };
  if (kind === "hold" || again !== null) {
    // A new mount's: what an earlier one left waiting is nobody's now.
    held = [];
    window.harnessRelease = () => {
      const waiting = held;
      held = [];
      for (const answer of waiting) answer();
    };
    if (again !== null) {
      let asks = 0;
      const later = (): Promise<MachineSectionsView> =>
        new Promise((resolve, reject) =>
          held.push(() => (again === "error" ? reject(fixtures.error) : resolve(again === "clean" ? { ...sections(), unchecked: [] } : sections()))),
        );
      return () => (asks++ > 0 ? later() : kind === "error" ? Promise.reject(fixtures.error) : Promise.resolve(sections()));
    }
    return () => new Promise<MachineSectionsView>((resolve) => held.push(() => resolve(sections())));
  }
  return () => Promise.resolve(sections());
}

// The moviola's fixtures, recorded by prove/moviola-record.mjs: fixtures/moviola's portfolio and timelines as the
// core gives them, and the case of the dossier's test_moviola_viewer.py. JSON widens their kinds to strings.
const moviolaFixtures = moviolaFile as unknown as {
  portfolio: ProjectSummary[];
  cases: { name: string; timeline: Timeline; snapshots: Record<string, Snapshot | null> }[];
};

/**
 * The moviola's answers for the address: `demo` is the portfolio and its timelines (gamma has no moviola, so its
 * timeline is empty, as the core's is), `empty` no project, `loading` an answer that never comes, `error` the
 * command's rejection. An unknown project is refused as the app's command refuses it; a sidecar is the core's
 * answer, `null` for a milestone with none. `notes=fail` refuses the sidecars alone, `notes=wait` never answers.
 */
// The story as text of fixtures/moviola's dossiers, alpha and beta, in both catalogs: the core's `moviola export`,
// written and checked by crates/regia-conformance/tests/moviola_export.rs (`the_harness_s_stories_are_the_core_s`).
const stories = storiesFile as Record<string, Record<string, string>>;

function moviolaOf(data: string, params: URLSearchParams): MoviolaSource {
  const timelines = new Map(moviolaFixtures.cases.map((c) => [c.name, c.timeline]));
  const snapshots = new Map(moviolaFixtures.cases.map((c) => [c.name, c.snapshots]));
  const alpha = timelines.get("alpha");
  if (alpha) {
    timelines.set("gamma", { ...alpha, project: "gamma", milestones: [], directions: [], aggregates: [] });
  }
  // #/moviola/dense: x10's synthetic story (harness/synthetic.ts), by address only, for the level of detail (#489).
  timelines.set("dense", syntheticTimeline(10));
  // #/moviola/signed: the same with signs beside its moments, for their legend (#619).
  timelines.set("signed", signedTimeline());
  const pending = () => new Promise<never>(() => {});
  if (data === "loading") {
    return { projects: pending, timeline: pending, snapshot: pending, story: pending };
  }
  if (data === "error") {
    const refused = () => Promise.reject(fixtures.error);
    return { projects: refused, timeline: refused, snapshot: refused, story: refused };
  }
  // The story in the address's language, the pseudo-locale's in English: the core's text is not the webview's catalog.
  const storyLanguage = params.get("lang") === "it" ? "it" : "en";
  const notes = params.get("notes");
  return {
    projects: () => Promise.resolve(data === "empty" ? [] : moviolaFixtures.portfolio),
    timeline: (project) => {
      // #/moviola/x100: x100's synthetic story, 2,700 moments, by address only and made only when asked for, for the
      // list of moments (#490).
      const found = project === "x100" ? syntheticTimeline(100) : timelines.get(project);
      return found ? Promise.resolve(found) : Promise.reject(`unknown project: ${project}`);
    },
    snapshot: (project, milestone) => {
      if (notes === "wait") return pending();
      if (notes === "fail") return Promise.reject(fixtures.error);
      return Promise.resolve(snapshots.get(project)?.[milestone] ?? null);
    },
    // frame has no dossier among the fixtures: its story is its own texts from others, the milestones' titles and the
    // directions' titles and reasons, one a line, so the limits proof still sees markup in a text in this view. Any
    // other project with no dossier is refused, as the core refuses a folder it cannot read.
    story: (project) => {
      const text = stories[project]?.[storyLanguage];
      if (text !== undefined) return Promise.resolve(text);
      const frame = project === "frame" ? timelines.get(project) : undefined;
      if (frame) {
        const texts = [...frame.milestones.map((m) => m.title), ...frame.directions.flatMap((d) => [d.title, d.reason ?? ""])];
        return Promise.resolve(`${texts.join("\n")}\n`);
      }
      return Promise.reject(`no story among the fixtures: ${project}`);
    },
  };
}

// Written by hand in the shape of ipc.rs's ConsoleFeedView, synthetic: JSON widens its enums to strings.
const consoleFixtures = consoles as unknown as Record<string, ConsoleFeedView>;

/**
 * The console's answers for the address. The warnings are the brief's fixture's own, so the console and the brief
 * show the same warnings, with the same causes (#476/V11): `demo` and `worst` take theirs. An action changes the
 * state as the core would after the system's window: `confirm=yes` says yes, else no, as a smoke run. On a fixture whose
 * run finishes (`stopping`), a start waits for it, for ever here, and a stop or a pause calls it off (#958): the journal
 * has the start only then. A pause that finds one run waiting calls that off and leaves the controller as it was (#960),
 * and the journal says so (#961). With `ends=1` the run under way ends at the second read after the start: what waited
 * begins with no press. `delay=<ms>` makes each read and each action take that long. The older rounds asked for are the
 * last. `again=yes` on `error` has only the first read refused; `again=lost` on the others, only the second.
 * A session to resume by hand is let go in the fixture, too (#992): `letgo=1` starts with the first one let go already, as
 * an app opened again before the controller's next round, and `letgo=refused` is a core that refuses. `controller=<state>`
 * is the controller's state in place of the fixture's. `letgo=applied` is a round that takes the session out of the list by
 * the second read after the gesture, and `stopped=two` adds a second session to the console's list.
 * The negative control `cause=other` gives the console warnings of another cause than the brief's.
 */
function consoleOf(data: string, params: URLSearchParams): ConsoleSource {
  if (data === "loading") {
    const pending = () => new Promise<never>(() => {});
    return { feed: pending, act: pending, status: pending, release: pending };
  }
  const again = params.get("again");
  if (data === "error" && again !== "yes") {
    const refused = () => Promise.reject(fixtures.error);
    return { feed: refused, act: refused, status: refused, release: refused };
  }
  const delay = Math.max(0, Number(params.get("delay") ?? 0) || 0);
  const later = () => (delay === 0 ? Promise.resolve() : new Promise<void>((resolve) => setTimeout(resolve, delay)));
  const found = consoleFixtures[data] ?? consoleFixtures["demo"];
  if (!found) {
    throw new Error(`no console fixture named ${data}`);
  }
  const given = BRIEFS[data]?.controller ?? null;
  const another = { project: "atlas", session: "7b1e0c52-9d3a-4c86-8f20-1a5be7c3d944", resumes: null, how: null, reason: "the same limit stopped it twice" };
  const brief = given && params.get("stopped") === "two" ? { ...given, to_resume: [...given.to_resume, another] } : given;
  const warnings =
    brief && params.get("cause") === "other"
      ? { ...brief, to_open: brief.to_open.map((open) => ({ ...open, reason: "another cause" })), to_resume: brief.to_resume.map((stop) => ({ ...stop, reason: "another cause" })) }
      : brief;
  // refused=1 adds the starts the check refused (invented paths): one that a caller turned into an absence, the remote
  // of git, and the host of the chats, whose work went on with claude -p.
  const refused: ConsoleFeedView["refused"] =
    params.get("refused") === "1"
      ? [
          { program: "git", change: "new", at: "2026-12-23T08:15:00Z", path: "D:\\tools\\git\\cmd\\git.exe", from: null },
          { program: "orca", change: "moved", at: "2026-12-23T09:40:00Z", path: "D:\\tools\\orca\\orca.exe", from: "E:\\old\\orca\\orca.exe" },
        ]
      : [];
  // agent=changed: the settings name another agent since the controller started (#954).
  const status = params.get("agent") === "changed" ? { ...found.status, next_agent: { service: "codex", model: "gpt-5-codex", effort: "medium" } } : found.status;
  const stopped = brief?.to_resume ?? [];
  const already = params.get("letgo") === "1" && stopped[0]?.session ? { released: [stopped[0].session] } : {};
  const state = params.get("controller") as ControllerStateView | null;
  let feed: ConsoleFeedView = { ...found, status: { ...status, ...(state ? { state } : {}), ...already }, warnings, refused };
  window.harnessLetGo = [];
  const release = async (session: string) => {
    window.harnessLetGo?.push(session);
    await later();
    if (params.get("letgo") === "refused") {
      throw "the disk is full";
    }
    const detail = [stopped.find((one) => one.session === session)?.project, session].filter(Boolean).join(" · ");
    const entry: JournalView = { t: new Date().toISOString(), action: "release_session", outcome: "done", detail, consent: false };
    feed = { ...feed, status: { ...feed.status, released: [...(feed.status.released ?? []), session] }, journal: [...feed.journal, entry] };
    return feed.status;
  };
  const yes = params.get("confirm") === "yes";
  window.harnessActed = [];
  const NEXT: Record<ControllerAction, ControllerStateView | null> = { start: "on", resume: "on", pause: "paused", stop: "off", round: null };
  let coming: JournalView | null = null;
  let waited = 0;
  let reads = 0;
  let rested = 0;
  const act = async (action: ControllerAction) => {
    window.harnessActed?.push(action);
    await later();
    const asked = action === "start" || action === "resume" || action === "round";
    const done = !asked || yes;
    const kept = action === "pause" && feed.status.waiting === "round" ? feed.status.state : null;
    const to = done ? (kept ?? NEXT[action]) : null;
    const entry: JournalView = { t: new Date().toISOString(), action: kept ? "cancel_round" : action, outcome: done ? "done" : "not_confirmed", detail: null, consent: done && asked && feed.status.consent_at === null };
    const waits = done && asked && feed.status.stopping;
    const calledOff: JournalView[] = !asked && coming ? [{ ...coming, t: entry.t, outcome: "cancelled" }] : [];
    coming = waits ? entry : asked ? coming : null;
    waited = 0;
    const moved = to ? movedTo(feed.status, to) : { ...feed.status, waiting: waits ? ("round" as const) : feed.status.waiting };
    const status = { ...moved, blocked_by: null, error: null, consent_at: entry.consent ? entry.t : feed.status.consent_at };
    feed = { ...feed, status, journal: [...feed.journal, ...calledOff, ...(waits ? [] : [entry])] };
    return status;
  };
  const read = async (rounds: number | null) => {
    reads += 1;
    const refuses = (data === "error" && reads === 1) || (again === "lost" && reads === 2);
    await later();
    if (refuses) {
      throw fixtures.error;
    }
    if (params.get("ends") === "1" && coming) {
      waited += 1;
      if (waited > 1) {
        feed = { ...feed, status: { ...feed.status, stopping: false, round: feed.status.waiting === "round", waiting: null }, journal: [...feed.journal, coming] };
        coming = null;
      }
    }
    const left = feed.status.released;
    if (params.get("letgo") === "applied" && left && feed.warnings && ++rested > 1) {
      feed = { ...feed, warnings: { ...feed.warnings, to_resume: feed.warnings.to_resume.filter((one) => !left.includes(one.session ?? "")) } };
    }
    return { ...feed, more: feed.more && rounds === null };
  };
  return { feed: read, act, status: () => later().then(() => feed.status), release };
}

function documentOf(data: string): Document {
  if (data === "huge") {
    // A document past the core's cap of 256 KiB arrives cut, and flagged.
    const demo = documentOf("demo");
    return { blocks: Array.from({ length: 120 }, () => demo.blocks).flat(), truncated: true };
  }
  const found = documents.find((fixture) => fixture.name === data);
  if (!found) {
    throw new Error(`no document fixture named ${data}`);
  }
  return found.document;
}

/**
 * The negative control of the V07 proof: the content's markup taken as HTML, the mistake the app's renderer
 * exists to rule out. It leaves out the meta refresh, which would take the page away before the proof reads it.
 */
const unsafe: Renderer = (target, test) => {
  if (test.name !== "a meta refresh") {
    target.innerHTML = corpus.find((fixture) => fixture.name === test.name)?.markdown ?? ""; // V08: the V07 proof's negative control, in the harness only
  }
  return () => target.replaceChildren();
};

const root = document.getElementById("root") as HTMLElement;
let mounted: ReturnType<typeof mount>[] = [];
/** The fixture the mounted shell was given, while one is mounted. */
let shellOf: string | null = null;

function strings(language: string): Catalog {
  return language === "xx" ? pseudo(catalog("en", tauri.productName)) : catalog(language, tauri.productName);
}

/** The address the shell has drawn, read when it says so: after its own navigation, the address is a new one. */
function settle(): void {
  if (new URLSearchParams(location.hash.split("?")[1]).get("details") === "open") {
    for (const detail of document.querySelectorAll("details")) detail.open = true;
  }
  document.documentElement.dataset["settled"] = location.hash;
}

/** Each mount's number: a shell that is going away may still say it has drawn, and only the last one counts. */
let mounts = 0;

/** An address's view, its query and its fixture: what the harness mounts for it. */
function parts(route: string) {
  const [path = "", query = ""] = route.replace(/^#\/?/, "").split("?");
  const params = new URLSearchParams(query);
  const fixture = ["data", "lang", "dir", "density", "save", "help", "quota", "sort", "theme", "notes", "list", "text", "confirm", "cause", "login", "update", "memo", "decide", "machine", "phases", "unchecked", "why", "details", "agent", "offtracker", "again", "host", "busy", "principal", "ideafail", "tabs", "inbox", "lines", "levers", "dailies", "programs", "dailiesfile", "github", "refused", "case", "delay", "configured", "tour", "demo", "tourfocus", "ends", "then", "disk", "slow", "endless", "proposal", "reads", "letgo", "controller", "stopped", "task", "link", "closed", "branches"].map((name) => params.get(name)).join("&");
  return { view: path.split("/")[0] ?? "", query, params, fixture };
}

async function show(): Promise<void> {
  const route = location.hash;
  const { view, query, params, fixture } = parts(route);
  const data = params.get("data") ?? "demo";
  const language = params.get("lang") ?? "en";
  const shell = (SECTIONS as readonly string[]).includes(view);
  // The shell's own links and keys write a bare address: the fixture stays the mounted one.
  // A session's page names only where it came from (`?from=`, #439/D24): the shell keeps its fixture, as for a bare one.
  const bare = query === "" || [...params.keys()].every((key) => key === "from");
  if (shell && shellOf !== null && (bare || shellOf === fixture)) {
    return;
  }

  // Only this mount, and only while the address is still of its fixture (or bare, after the shell's own move),
  // may say it has drawn: a shell on its way out hears the next address too.
  const mine = ++mounts;
  const drawn = () => {
    const now = parts(location.hash);
    if (mine === mounts && (now.query === "" || now.fixture === fixture)) {
      settle();
    }
  };
  delete document.documentElement.dataset["settled"];
  delete window.harnessChecks;
  await Promise.all(mounted.map((component) => unmount(component)));
  mounted = [];
  shellOf = null;
  root.replaceChildren();
  const catalogOf = strings(language);
  document.documentElement.lang = catalogOf.language;
  const onopenlink = () => {};

  if (shell) {
    shellOf = fixture;
    // In the pseudo-locale every language's catalog is wrapped, so the other one's name is a message too.
    const catalogFor = (other: string) => (language === "xx" ? pseudo(strings(other)) : strings(other));
    // help=1 opens the help as ? does, once the screen is drawn, for the proofs that read it.
    let helped = params.get("help") !== "1";
    // text=open opens the moviola's story as text (#490) once the stage is drawn, as a click on its summary does, for
    // the catalog's and the limits' proofs.
    let told = params.get("text") !== "open";
    // close=1 closes the dailies once they are drawn, as a click on their button does, for the proofs of their end.
    let closed = params.get("close") !== "1";
    const onsettled = async () => {
      const closer = document.querySelector<HTMLButtonElement>("button[data-close]");
      if (!closed && closer) {
        closed = true;
        closer.click();
        for (let tries = 0; tries < 100 && !document.querySelector("[data-closed]"); tries++) {
          await new Promise((resolve) => setTimeout(resolve, 10));
        }
        await tick();
      }
      if (!helped) {
        helped = true;
        dispatchEvent(new KeyboardEvent("keydown", { key: "?" }));
        await tick();
      }
      const story = document.querySelector<HTMLDetailsElement>("details.story-text");
      if (!told && story) {
        told = true;
        const toggled = new Promise((resolve) => story.addEventListener("toggle", resolve, { once: true }));
        story.open = true;
        await toggled;
        await tick();
        // The story comes from the source: settled once it is shown, or refused.
        for (let tries = 0; tries < 100 && story.dataset.state === "loading"; tries++) {
          await new Promise((resolve) => setTimeout(resolve, 10));
        }
        await tick();
      }
      drawn();
    };
    // quota=<used> shows the sidebar's quota on a fixture (#439/D29), with the product's threshold; the levers'
    // fixture gives it otherwise (levers=on).
    const used = params.get("quota");
    const quota = used === null ? null : { service: "claude", used: Number(used), threshold: 75 };
    // The memo's commands on the brief's fixture (#477); memo=late is the negative control of the memo's first screen:
    // its fields before its options.
    const desk = decisionsOf(data === "huge" || BRIEFS[data] ? fixtureOf(data) : null, params);
    const memoFieldsFirst = params.get("memo") === "late";
    // The dailies' commands on the same fixture (#479): their queue is the brief's.
    const dailySource = dailyOf(data === "huge" || BRIEFS[data] ? fixtureOf(data) : null, data, params, String(fixtures.error), desk);
    // theme=fixed: the negative control of the moviola's redraw on a new direction (prove/moviola-canvas.js).
    const observeTheme = params.get("theme") !== "fixed";
    // list=capped|none: the negative controls of the list of moments (#490, prove/access.js): the renderer spike's
    // list, stopped at 200 items, and no list at all, as before.
    const listed = params.get("list");
    const listMode: ListMode = listed === "capped" || listed === "none" ? listed : "window";
    // Every source of the harness is counted (window.harnessOuter): the guided demo's proof checks that the demo calls
    // none of them, as it calls no command of the app (#845).
    const saved = settingsOf(params);
    const levers = leversOf(params);
    const props = {
      strings: catalogOf,
      catalogFor,
      product: tauri.productName,
      load: countedCall("load", brief(data, params, desk)),
      loadMachine: countedCall("loadMachine", machine(data, params)),
      decisionSource: counted("decisionSource", desk.source),
      dailySource: counted("dailySource", dailySource),
      memoFieldsFirst,
      // endless=1: the negative control of prove/queue.js, decisions that hold for as long as the app is on.
      endless: params.get("endless") === "1",
      settings: saved.settings,
      save: countedCall("save", saved.save),
      quota,
      levers: levers ? counted("levers", levers) : levers,
      updates: updatesOf(params),
      moviola: counted("moviola", moviolaOf(data, params)),
      consoleSource: counted("consoleSource", consoleOf(data, params)),
      sessionSource: counted("sessionSource", sessionsOf(params)),
      setupSource: counted("setupSource", setupOf(params)),
      openLink: countedCall("openLink", openLinkOf(params)),
      ghUrl: "https://cli.github.com/",
      // The guided demo (#845): `tour=<step>` opens it at that step from the start, on the address given, for the
      // catalog's and the limits' views; `demo=leak` and `tourfocus=off` are its proof's negative controls.
      demo: demoOf(params),
      tour: params.get("tour"),
      tourFocus: params.get("tourfocus") !== "off",
      // configured=no: a first start, with no tracker's configuration yet.
      configured: params.get("configured") !== "no",
      host: params.get("host") === "1",
      observeTheme,
      listMode,
      onsettled,
    };
    mounted.push(mount(App, { target: root, props }));
    // A screen whose answer never comes has drawn its waiting state.
    if ((view === "brief" || view === "daily" || view === "moviola" || view === "console") && data === "loading") {
      await tick();
      drawn();
    }
    // A brief whose second phase waits has drawn once its queue is in, or after two seconds without it (#450), and so have
    // the dailies, once their story is (#965).
    if ((view === "brief" || view === "daily") && params.get("machine") === "hold") {
      const queued = () => (document.querySelector<HTMLElement>(`[data-${view}]`)?.dataset[view] ?? "loading") !== "loading";
      for (let waited = 0; !queued() && waited < 2000; waited += 20) {
        await new Promise((resolve) => setTimeout(resolve, 20));
      }
      await tick();
      drawn();
    }
    return;
  }
  switch (view) {
    case "document":
      mounted.push(
        mount(DocumentView, { target: root, props: { document: documentOf(data), origin: "agent", strings: catalogOf, onopenlink } }),
      );
      break;
    case "corpus":
      for (const test of corpus) {
        const target = document.createElement("div");
        root.append(target);
        mounted.push(mount(DocumentView, { target, props: { document: test.document, origin: "unknown", strings: catalogOf, onopenlink } }));
      }
      break;
    case "control":
      mounted.push(mount(Control, { target: root, props: { strings: catalogOf } }));
      break;
    case "stopped":
      mounted.push(mount(Stopped, { target: root, props: { brief: fixtureOf(data) } }));
      break;
    case "speaking":
      // #/speaking?data=demo&lang=it: one memo, whose language the proof changes under it with `window.harnessSpeak` (#968);
      // `task=<number>` is another task's (#972).
      mounted.push(mount(Speaking, { target: root, props: { strings: catalogOf, catalogFor: strings, source: decisionsOf(fixtureOf(data), params).source, number: Number(params.get("task") ?? 101), onready: drawn } }));
      return;
    case "bench":
      // #/bench?scale=1&list=1: the cost of the moviola's list of moments on a synthetic timeline (#490,
      // harness/bench.ts). The time per frame is the product's bench's, crates/regia-moviola-bench (#683).
      if (params.get("list") !== "1") {
        throw new Error("#/bench measures the list of moments, with list=1: the time per frame is crates/regia-moviola-bench's `npm run bench`");
      }
      settingsOf(params);
      window.benchList = await benchList(root, Number(params.get("scale") ?? "1"), catalogOf);
      break;
    case "v07":
      window.harnessChecks = await v07(corpus, params.get("renderer") === "unsafe" ? unsafe : appRenderer(catalogOf));
      break;
  }
  await tick();
  drawn();
}

// One address at a time: a new one waits until the last is drawn, so two mounts never interleave.
let showing: Promise<void> = Promise.resolve();
const next = () => {
  showing = showing.then(show, show);
};
addEventListener("hashchange", next);
// Every face first, as the app has them once its shell is drawn: the V07 proof counts what loads while it renders.
showing = loadFonts().then(show);

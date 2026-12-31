// The guided demo's sources (#845): the sources the app's screens are always given, read from the sample project
// (sample.ts) and never from the core. Nothing here calls a command of the app: an action changes only this
// opening's memory (a decision is «written», the controller pauses, an idea is left), or is refused as not
// available in the demo: copying for a chat, closing the dailies, which writes a note in the person's folder, a session,
// which starts an agent, and a link, which opens the browser. Each opening starts from the sample anew, the same for
// everyone.
import type { BriefView, ConsoleFeedView, ControllerAction, ControllerStateView, ControllerStatusView, IdeaView, JournalView, MachineSectionsView } from "../bindings";
import type { ConsoleSource } from "../console";
import type { DailySource } from "../daily.svelte";
import type { DecisionSource } from "../decisions.svelte";
import type { OpenLink } from "../links.svelte";
import type { MoviolaSource } from "../moviola/types";
import type { SessionSource } from "../session";
import { FIRST_IDEA, instant, PROJECT, type Sample, sampleLanguage, sampleOf } from "./sample";
import { Unavailable } from "./unavailable";

/** The sidebar's quota in the demo: the sample's, never the person's own. */
export interface DemoQuota {
  service: string;
  used: number;
  threshold: number | null;
}

/** What the demo gives the app's screens in place of the core's commands: the same sources, and the sidebar's quota. */
export interface DemoSources {
  load: () => Promise<BriefView>;
  loadMachine: () => Promise<MachineSectionsView>;
  decisionSource: DecisionSource;
  dailySource: DailySource;
  moviola: MoviolaSource;
  consoleSource: ConsoleSource;
  sessionSource: SessionSource;
  openLink: OpenLink;
  quota: DemoQuota;
}

/** Makes one opening's sources, whose texts follow `language`, the catalog's, at each read. */
export type DemoFactory = (language: () => string) => DemoSources;

/** What the controller's actions leave, as the core's state would after the system's yes: the demo asks nothing. */
const NEXT: Record<ControllerAction, ControllerStateView | null> = { start: "on", resume: "on", pause: "paused", stop: "off", round: null };

/** The status once an action moved the controller to `state`, as the core gives it (#954): a start takes the agent the
 * settings name, and with none at work that one is the next start's. While a run from before a stop finishes, its agent
 * is still at work and a start waits for it (#958). The harness's console moves with it too. */
export function movedTo(status: ControllerStatusView, state: ControllerStateView): ControllerStatusView {
  const chosen = status.next_agent ?? status.agent;
  if (status.stopping) {
    return { ...status, state, waiting: state === "on" ? "controller" : null, next_agent: chosen };
  }
  return { ...status, state, ...(state === "on" ? { agent: chosen, next_agent: null } : { agent: null, next_agent: chosen }) };
}

/** The sample project's sources, for one opening of the demo. */
export const sampleDemo: DemoFactory = (language) => {
  const opened = Date.now();
  let cached: Sample | null = null;
  const sample = (): Sample => {
    const wanted = sampleLanguage(language());
    if (cached === null || cached.language !== wanted) {
      cached = sampleOf(wanted, opened);
    }
    return cached;
  };
  /** The console's state once an action changed it: the controller's state and the person's actions. */
  let feed: ConsoleFeedView | null = null;
  let nextIdea = FIRST_IDEA;
  const ideas = new Map<string, IdeaView>();

  const decisionSource: DecisionSource = {
    task: async (number) => {
      const found = sample().details.get(number);
      if (!found) {
        throw `#${number}`;
      }
      return found;
    },
    decide: async (request) => {
      return {
        at: instant(Date.now()),
        number: request.task_ref,
        title: sample().title(request.task_ref),
        decision: request.decision,
        option: request.option,
        outcome: "written",
        status: request.decision === "discard" ? "discarded" : "approved",
        comment_url: null,
        reason: null,
      };
    },
    // The context pack goes to the system's clipboard through the core, which the demo never calls.
    copy: () => Promise.reject(new Unavailable()),
  };

  const dailySource: DailySource = {
    read: async () => sample().daily,
    // Closing writes the dailies' note in the person's own folder and commits it: never in the demo.
    close: () => Promise.reject(new Unavailable()),
  };

  const moviola: MoviolaSource = {
    projects: async () => sample().portfolio,
    timeline: async (project) => {
      if (project !== PROJECT) {
        throw `unknown project: ${project}`;
      }
      return sample().timeline;
    },
    snapshot: async (_project, milestone) => sample().snapshots.get(milestone) ?? null,
    story: async (project) => {
      if (project !== PROJECT) {
        throw `unknown project: ${project}`;
      }
      return sample().story;
    },
  };

  const consoleSource: ConsoleSource = {
    feed: async () => feed ?? sample().feed,
    act: async (action) => {
      const current = feed ?? sample().feed;
      const entry: JournalView = { t: instant(Date.now()), action, outcome: "done", detail: null, consent: false };
      const to = NEXT[action];
      const status = { ...(to ? movedTo(current.status, to) : current.status), blocked_by: null, error: null };
      feed = { ...current, status, journal: [...current.journal, entry] };
      return status;
    },
    status: async () => (feed ?? sample().feed).status,
    release: async (session) => {
      const current = feed ?? sample().feed;
      const entry: JournalView = { t: instant(Date.now()), action: "release_session", outcome: "done", detail: session, consent: false };
      const status = { ...current.status, released: [...(current.status.released ?? []), session] };
      feed = { ...current, status, journal: [...current.journal, entry] };
      return status;
    },
  };

  const sessionSource: SessionSource = {
    projects: async () => sample().portfolio,
    // The idea goes to the sample's Inbox, in memory: the same words again are the same idea, as the core says.
    leave: async (project, text) => {
      const key = `${project}\n${text.trim()}`;
      const known = ideas.get(key);
      if (known) {
        return { ...known, again: true };
      }
      const idea: IdeaView = {
        number: nextIdea++,
        title: text.trim().split("\n")[0]?.trim() ?? "",
        url: null,
        again: false,
        warning: null,
        session: null,
        session_error: null,
      };
      ideas.set(key, idea);
      return idea;
    },
    // A session starts an agent: never in the demo, whose screen for it says so (App.svelte).
    view: () => Promise.reject(new Unavailable()),
    open: () => Promise.reject(new Unavailable()),
    page: () => Promise.reject(new Unavailable()),
    stop: () => Promise.reject(new Unavailable()),
    list: async () => [],
    // The draft of an idea typed in the demo stays in the demo: the person's own draft is left as it is.
    drafts: null,
  };

  return {
    load: async () => sample().brief,
    loadMachine: async () => ({ dossier: [], outside_tracker: {}, unchecked: [] }),
    decisionSource,
    dailySource,
    moviola,
    consoleSource,
    sessionSource,
    // The sample's links have no address; one that had would open nothing here (#820).
    openLink: () => Promise.reject(new Unavailable()),
    quota: { service: "claude", used: 34, threshold: 75 },
  };
};

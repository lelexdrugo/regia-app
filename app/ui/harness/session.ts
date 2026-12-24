// The harness's ideas and sessions (#478): synthetic answers in the shape of session.rs, no tracker, no agent. The
// address chooses the case: `host=1` has the host app, `busy=<n>` a task a worker is at work on, `principal=codex` a
// principal changed after a session started (#439/D17), `ideafail=1` a refused idea. Every idea and opening asked is
// kept, in order, for the proofs.
import type { IdeaView, SessionMode, SessionPage, SessionRecordView, SessionView } from "../src/lib/bindings";
import type { ProjectSummary } from "../src/lib/moviola/types";
import type { SessionSource } from "../src/lib/session";

declare global {
  interface Window {
    /** What the harness's session source was asked, in order: `leave <project> <discuss>`, `open <n> <mode>`, `stop`. */
    harnessSessions?: string[];
  }
}

const project = (id: string): ProjectSummary => ({ id, title: null, milestones: 0, directions: 0, health: null, last: null, from: null, to: null });

const FIRST: SessionPage["entries"] = [
  { kind: "note", text: "init", truncated: false },
  { kind: "prompt", text: "Load the skill and work on #12. Read the spec and the latest memo first.", truncated: false },
  { kind: "agent", text: "I read the spec and the memo.", truncated: false },
  { kind: "tool", text: "Bash: git status", truncated: false },
];

/** A log of `lines` entries, read 200 at a time from `cursor`, as the core pages it; the last one is the result. */
function page(lines: number, cursor: number): SessionPage {
  const all = Array.from({ length: lines }, (_, index) =>
    index < FIRST.length
      ? FIRST[index]!
      : { kind: index === lines - 1 ? "result" : "agent", text: index === lines - 1 ? "Done." : `step ${index}`, truncated: false },
  );
  const next = Math.min(cursor + 200, all.length);
  return { entries: all.slice(cursor, next), next, more: next < all.length, state: "running" };
}

export function sessionsOf(params: URLSearchParams): SessionSource {
  window.harnessSessions = [];
  const asked = (what: string) => window.harnessSessions?.push(what);
  const records: SessionRecordView[] = [];
  const busy = Number(params.get("busy") ?? "0");
  const inbox = Number(params.get("inbox") ?? "0");
  const lines = Number(params.get("lines") ?? "4");
  const record = (number: number, mode: SessionMode, service = "claude"): SessionRecordView => ({
    reference: `${number}-20261102T080000-${records.length + 1}`,
    number,
    title: `synthetic task ${number}`,
    mode,
    service,
    started: "2026-11-02T08:00:00Z",
    state: mode === "headless" ? "running" : "opened",
    reason: null,
    transcript: mode === "headless",
    command: null,
  });
  if (params.get("principal") === "codex") {
    records.push(record(12, "headless", "claude"));
  }
  return {
    projects: () => Promise.resolve([project("alpha"), project("beta")]),
    leave: (id, text, discuss): Promise<IdeaView> => {
      asked(`leave ${id} ${discuss}`);
      if (params.get("ideafail") === "1") {
        return Promise.reject("the tracker refused the issue");
      }
      const session = discuss ? record(9, params.get("host") === "1" ? "host" : "terminal") : null;
      if (session) {
        records.push(session);
      }
      return Promise.resolve({
        number: 9,
        title: text.split("\n")[0] ?? "",
        url: "https://tracker.invalid/issues/9",
        again: false,
        warning: null,
        session,
        session_error: null,
      });
    },
    view: (number): Promise<SessionView> =>
      Promise.resolve({
        number,
        title: `synthetic task ${number}`,
        project: "alpha",
        status: number === busy ? "in_progress" : number === inbox ? "inbox" : "approved",
        url: `https://tracker.invalid/issues/${number}`,
        prompt: `Load the skill and work on #${number}. Read the spec and the latest memo first.`,
        host: params.get("host") === "1",
        principal: params.get("principal") ?? "claude",
        folder: true,
        busy: number === busy,
        deepen: number === inbox,
        refused: params.get("refused") === "1" ? "Orca did not take it" : null,
        record: records.filter((one) => one.number === number).at(-1) ?? null,
      }),
    open: (number, mode) => {
      asked(`open ${number} ${mode}`);
      const opened = record(number, mode);
      records.push(opened);
      return Promise.resolve(opened);
    },
    page: (_reference, _source, cursor) => Promise.resolve(page(lines, cursor)),
    stop: (reference) => {
      asked(`stop ${reference}`);
      const found = records.find((one) => one.reference === reference);
      if (!found) {
        return Promise.reject("the app does not hold this session's process");
      }
      found.state = "stopped";
      return Promise.resolve({ ...found });
    },
    list: () => Promise.resolve([...records].reverse()),
  };
}

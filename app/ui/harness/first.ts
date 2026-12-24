// The first project's fixtures (#846), synthetic, in the shapes of app/src-tauri/src/session/first.rs. `first=` picks
// what the core finds: `new` (the default: a tracker with no project), `there` (the desk is on the tracker, its folder
// is not here), `exists` (a project is there), `nodesk`, `unusable` (a desk's id no project can have), `error` (the
// tracker does not answer), `worst` (long names and an unbreakable path). `stop=project|folder|idea` stops the first
// start there, and the next goes on; `desk=<id>` names the desk project and its folder; `warn=1` makes it with a warning; `picked=none` closes the folder's window. The
// system's window says no unless `confirm=yes`, and `host=1` has the host app, as elsewhere in the harness. `delay=<ms>`
// makes each step take that long. `first=eager` is the proof's control: it makes the project on the look.
import type { FirstProjectAnswer, FirstProjectStep, FirstProjectView } from "../src/lib/bindings";

declare global {
  interface Window {
    /** Each step the first project asked of the core, for the proofs. */
    harnessFirst?: FirstProjectStep[];
    /** What the fixture's core wrote, in order: `project`, `folder`, `idea`. */
    harnessFirstWrites?: string[];
  }
}

const WORST_PATH = "C:\\Users\\anna\\a-folder-with-a-name-that-goes-on-and-on\\another_one_without_any_place_to_break_the_line_at_all\\desk-2";

export function firstOf(params: URLSearchParams): (step: FirstProjectStep) => Promise<FirstProjectAnswer> {
  const kind = params.get("first") ?? "new";
  const yes = params.get("confirm") === "yes";
  const delay = Math.max(0, Number(params.get("delay") ?? 0) || 0);
  let stop = params.get("stop");
  const worst = kind === "worst";
  const desk = params.get("desk") ?? "desk";
  const view: FirstProjectView = {
    standing: kind === "exists" ? "exists" : kind === "nodesk" ? "no_desk" : kind === "unusable" ? "desk_unusable" : "ready",
    desk: kind === "nodesk" ? null : kind === "unusable" ? "Desk_1" : worst ? "the-longest-name-a-desk-project-can-have-1" : desk,
    tracker: worst ? "an-organization-with-a-very-long-name/a-tracker-with-a-very-long-name-too" : "example/tracker",
    project: kind === "there" ? 20 : null,
    folder: worst ? WORST_PATH : `C:\\Users\\anna\\regia\\${desk}`,
    folder_ready: false,
    host: params.get("host") === "1",
  };
  window.harnessFirst = [];
  window.harnessFirstWrites = [];
  const wrote = (what: string) => window.harnessFirstWrites?.push(what);
  const answer = (outcome: FirstProjectAnswer["outcome"], more: Partial<FirstProjectAnswer> = {}): FirstProjectAnswer => ({ outcome, view: { ...view }, reason: null, warnings: [], idea: null, ...more });
  const run = (step: FirstProjectStep): FirstProjectAnswer => {
    if (step.kind === "look") {
      if (kind === "error") throw new Error("gh did not finish within 20 s");
      if (kind === "eager") wrote("project");
      return answer("shown");
    }
    if (step.kind === "choose_folder") {
      if (params.get("picked") !== "none") view.folder = "D:\\Work\\desk";
      return answer("shown");
    }
    if (!yes) return answer("declined");
    const stops = (at: string): boolean => stop === at && ((stop = null), true);
    const reason = worst ? `${WORST_PATH}: ${"a reason that goes on and on, ".repeat(6)}` : "the tracker refused the write";
    if (stops("project")) return answer("stopped", { reason });
    if (view.project === null) wrote("project");
    view.project ??= 20;
    if (stops("folder")) return answer("stopped", { reason });
    if (!view.folder_ready) wrote("folder");
    view.folder_ready = true;
    if (stops("idea")) return answer("stopped", { reason });
    wrote("idea");
    const title = (step.name.trim() || step.work.trim()).split("\n")[0] ?? "";
    const warnings = params.get("warn") === "1" ? ["the field was not written (the tracker refused the write); the label stays"] : [];
    return answer("done", { warnings, idea: { number: 9, title, url: null, again: false, warning: null, session: null, session_error: null } });
  };
  return (step) => {
    window.harnessFirst?.push(step);
    const wait = delay === 0 ? Promise.resolve() : new Promise<void>((resolve) => setTimeout(resolve, delay));
    return wait.then(() => run(step));
  };
}

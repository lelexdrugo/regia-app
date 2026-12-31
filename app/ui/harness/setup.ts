// The guided setup's fixtures (#483), synthetic, in the shapes of app/src-tauri/src/setup.rs. `case=` picks the
// machine: `clean` (the default: the tools and gh signed in, nothing on GitHub, the skill to install), `signedout` (gh
// not signed in until «Check again»), `nogh`, `noscope` (the token without `project`), `existing` (the tracker has
// everything, only this computer's configuration to write), `login` (gh signed in as another account than the
// tracker's owner), `unusable` (the installed skill names a desk no project can have), `other` (the configured tracker is another Project), `different` (this computer's configuration
// names another tracker), `unconfirmed` (gh not confirmed), `desk` (no installed copy gives the desk project), `error`
// (the read fails), `worst` (long names and reasons everywhere). The system's window says no unless `confirm=yes`, as
// the console's fixture does. `delay=<ms>` makes each read and each step take that long, so a proof can look at the
// screen while the core is still at work. The plan's items, with their v1 ids and the names and
// details the core words in English, are in setup.json.
import type { ProbesAnswer, SetupAnswer, SetupItemView, SetupMissing, SetupPlaceView, SetupStep, SetupStepName, SetupStepView, SetupView } from "../src/lib/bindings";
import type { SetupSource } from "../src/lib/setup";
import { firstOf } from "./first";
import file from "./setup.json";

declare global {
  interface Window {
    /** Each step the setup asked the core to run, for the proofs. */
    harnessSetupRuns?: SetupStep[];
    /** Each read of the setup, with the desk project it gave, for the proofs. */
    harnessSetupReads?: (string | null)[];
  }
}

const ITEMS = file as unknown as {
  tracker: { repo: string; project_title: string };
  gh: Record<"in" | "out" | "scope" | "worst", SetupItemView>;
  missing: SetupItemView[];
  present: SetupItemView[];
  unrenderable: SetupItemView;
  manual: SetupItemView;
  places: Record<"home" | "agents" | "config" | "anchor", string>;
  worst: Record<"repo" | "title" | "path" | "why" | "unbreakable", string>;
};

/** What the fixture's machine holds right now. */
interface Machine {
  signedIn: boolean;
  applied: boolean;
  probes: ProbesAnswer | null;
}

function step(id: SetupStepName, missing: SetupMissing[], done = missing.length === 0): SetupStepView {
  return { id, done, missing };
}

function unchecked(id: SetupStepName, after: SetupStepName): SetupStepView {
  return step(id, [{ kind: "unchecked", step: after }]);
}

function services(machine: Machine): SetupStepView {
  return step("services", machine.probes === null ? [{ kind: "probes" }] : []);
}

function finish(steps: SetupStepView[]): SetupStepView {
  const open = steps.find((s) => !s.done);
  const missing: SetupMissing[] = open ? [{ kind: "unchecked", step: open.id }] : [];
  return step("finish", [...missing, { kind: "item", item: ITEMS.manual }], open === undefined);
}

function viewOf(kind: string, machine: Machine, desk: string | null): SetupView {
  const worst = kind === "worst";
  // With another login, the plan is the configured tracker's, an organization's here.
  const tracker = worst ? { repo: ITEMS.worst.repo, project_title: ITEMS.worst.title } : kind === "login" ? { ...ITEMS.tracker, repo: "example-org/tracker" } : ITEMS.tracker;
  const base: SetupView = {
    steps: [],
    login: null,
    tracker: null,
    items: [],
    writes: [],
    places: [],
    can_apply: false,
    probes: machine.probes,
    desk,
    needs_desk: false,
    desk_unusable: kind === "unusable" && desk === null ? "Desk_1" : null,
    board_url: machine.applied ? `https://github.com/users/example/projects/${worst ? "7?".padEnd(260, "wide") : "7"}` : null,
  };
  const welcome = step("welcome", []);
  if (kind === "nogh" || kind === "unconfirmed") {
    const tools = step("tools", kind === "nogh" ? [{ kind: "program", program: "gh", why: "gh not found: install it, or set REGIA_GH to its absolute path" }] : [{ kind: "unconfirmed", change: "new" }]);
    const steps = [welcome, tools, unchecked("github", "tools"), unchecked("tracker", "tools"), services(machine)];
    return { ...base, steps: [...steps, finish(steps)] };
  }
  const gh = worst ? ITEMS.gh.worst : kind === "noscope" ? ITEMS.gh.scope : machine.signedIn ? ITEMS.gh.in : ITEMS.gh.out;
  const login = gh.outcome === "present" || kind === "noscope" ? (worst ? "an-unusually-long-login-name-for-a-github-account-that-goes-on-and-on" : "example") : null;
  const githubMissing: SetupMissing[] = gh.outcome === "present" ? [] : [{ kind: "item", item: gh }];
  if (kind === "login") {
    githubMissing.push({ kind: "login", login: "example", owner: "example-org" });
  }
  const github = step("github", githubMissing);
  const complete = machine.applied || kind === "existing" || kind === "other" || kind === "different" || kind === "login";
  let rows = complete ? ITEMS.present : ITEMS.missing;
  if (kind === "desk" && desk === null) {
    rows = rows.map((row) => (row.scope === "local" ? ITEMS.unrenderable : row));
  }
  if (worst) {
    rows = rows.map((row, index) => (index === 0 ? { ...row, detail: `${ITEMS.worst.why} ${ITEMS.worst.unbreakable}` } : row));
  }
  const items = [gh, ...rows, ITEMS.manual];
  const writes = complete ? [] : rows.filter((row) => row.scope === "tracker" && row.action === "create").map((row) => row.item);
  const places: SetupPlaceView[] = [];
  if (writes.length > 0) {
    places.push({ kind: "tracker", repo: tracker.repo, writes: writes.length });
  }
  if (!complete && !(kind === "desk" && desk === null)) {
    places.push({ kind: "folder", path: ITEMS.places.home }, { kind: "folder", path: ITEMS.places.agents });
  }
  const localDone = machine.applied || kind === "other" || kind === "different" || kind === "login";
  if (!localDone) {
    places.push({ kind: "file", path: worst ? ITEMS.worst.path : ITEMS.places.config }, { kind: "file", path: ITEMS.places.anchor });
  }
  const trackerMissing: SetupMissing[] = [];
  if (!github.done) {
    trackerMissing.push({ kind: "unchecked", step: "github" });
  } else {
    // As the engine says it when a complete Project sits under the default title: another tracker, and another
    // configuration with it.
    if (kind === "other") trackerMissing.push({ kind: "other_tracker", configured: "PVT_configured" }, { kind: "local_different", path: ITEMS.places.config });
    if (kind === "different") trackerMissing.push({ kind: "local_different", path: ITEMS.places.config });
    trackerMissing.push(...items.filter((item) => (item.scope === "tracker" || item.scope === "local") && item.outcome !== "present").map((item): SetupMissing => ({ kind: "item", item })));
    if (!localDone) trackerMissing.push({ kind: "local_to_write" });
  }
  const blocked = !github.done || kind === "other" || kind === "different" || kind === "login" || (kind === "desk" && desk === null);
  const trackerStep = step("tracker", trackerMissing);
  const steps = [welcome, step("tools", []), github, trackerStep, services(machine)];
  return {
    ...base,
    steps: [...steps, finish(steps)],
    login,
    tracker,
    items,
    writes: github.done ? writes : [],
    places: blocked || !github.done ? [] : places,
    can_apply: !blocked,
    needs_desk: kind === "desk" && desk === null,
  };
}

export function setupOf(params: URLSearchParams): SetupSource {
  const kind = params.get("case") ?? "clean";
  const yes = params.get("confirm") === "yes";
  const delay = Math.max(0, Number(params.get("delay") ?? 0) || 0);
  const later = <T>(value: () => T): Promise<T> =>
    delay === 0 ? Promise.resolve().then(value) : new Promise<void>((resolve) => setTimeout(resolve, delay)).then(value);
  const machine: Machine = { signedIn: kind !== "signedout", applied: false, probes: null };
  let desk: string | null = null;
  window.harnessSetupRuns = [];
  window.harnessSetupReads = [];
  let reads = 0;
  // At the end from the start, for the way out of the last step (`done=yes`).
  if (params.get("done") === "yes") {
    machine.applied = true;
    machine.probes = "refused";
  }
  return {
    first: firstOf(params),
    status: (given) => {
      window.harnessSetupReads?.push(given);
      reads += 1;
      if (kind === "error") {
        return later(() => {
          throw new Error("gh did not finish within 20 s");
        });
      }
      // «Check again» after signing in: the second read finds gh signed in.
      if (kind === "signedout" && reads > 1) {
        machine.signedIn = true;
      }
      desk = given;
      return later(() => viewOf(kind, machine, desk));
    },
    run: (which) => {
      window.harnessSetupRuns?.push(which);
      const before = viewOf(kind, machine, desk);
      const answer = (outcome: SetupAnswer["outcome"]): Promise<SetupAnswer> => later(() => ({ outcome, reason: null, view: viewOf(kind, machine, desk) }));
      if (which === "apply_plan") {
        if (!before.can_apply) return answer("blocked");
        if (before.places.length === 0) return answer("nothing");
        if (!yes) return answer("declined");
        machine.applied = true;
        return answer("done");
      }
      const wanted: ProbesAnswer = which === "grant_probes" ? "granted" : "refused";
      if (machine.probes === wanted) return answer("nothing");
      if (!yes) return answer("declined");
      machine.probes = wanted;
      return answer("done");
    },
  };
}

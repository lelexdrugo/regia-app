// Where the app is: the address after #, and nothing else. The sidebar, the keyboard and a reload agree on it,
// and a query after ? is left to whoever wrote it (the harness's fixtures).

export const SECTIONS = ["brief", "daily", "moviola", "console", "settings", "idea", "session", "setup"] as const;
export type Section = (typeof SECTIONS)[number];

/** Where the session screen was opened from (#439/D24): its back link returns there. A closed set. */
export const FROMS = ["brief", "daily", "console", "idea"] as const;
export type From = (typeof FROMS)[number];

/** The areas of the settings this version has: the general one first, where `#/settings` opens; then the agents'
 * services, the projects' levers, the budget's, the dailies' chat, the programs and GitHub, read only. */
export const SETTINGS_AREAS = ["general", "services", "projects", "budget", "dailies", "programs", "github"] as const;
export type SettingsArea = (typeof SETTINGS_AREAS)[number];

/** The steps of the guided setup (#483), in their order, as the prototype names them in its addresses. */
export const SETUP_STEPS = ["welcome", "tools", "github", "tracker", "services", "finish"] as const;
export type SetupStepId = (typeof SETUP_STEPS)[number];

/** What the setup's room shows: a step, or the first project (#846), the way out of the last step that is no step of
 * its own. */
export type SetupPage = SetupStepId | "first";
const SETUP_PAGES: readonly SetupPage[] = [...SETUP_STEPS, "first"];

/** «Leave an idea» as the first project hands over to it: there is a project already, and the box is on. */
export const IDEA_FROM_SETUP = "#/idea?from=setup";

export interface Route {
  section: Section;
  /** Only for the guided setup: the step shown, or the first project. */
  step: SetupPage | null;
  /** Only for the settings: the area shown. */
  area: SettingsArea | null;
  /** Only for the moviola: the project whose lanes are shown, or none for the portfolio. */
  project: string | null;
  /** Only for a project's moviola: the moment open at first, or none. */
  moment: string | null;
  /** Only for a project's moviola: the search the address asks for (`?q=`), or none. */
  query: string | null;
  /** Only for a project's moviola (#598): the filters' mode (`?filters=`), the kinds hidden (`?hide=`, by the
   * core's names) and the lane chosen in the overview (`?lane=`), as the address asks; the screen checks them. */
  filters: string | null;
  hide: string | null;
  lane: string | null;
  /** For the brief (#477), the dailies (#479) and a session (#478): the task, by its number. */
  task: number | null;
  /** Only for a session (#478): where it was opened from (`?from=`), or none. */
  from: From | null;
  /** Only for an idea: the first project handed over to it (#846). */
  handed: boolean;
}

/** A project's id, or a milestone's, as the app's commands accept one (app/src-tauri/src/moviola.rs); anything else
 * is none. */
const PROJECT = /^[A-Za-z0-9._-]{1,64}$/;

/** An issue number, as `get_task` accepts one: from 1, nine digits at most. */
const TASK = /^[1-9][0-9]{0,8}$/;

function known<T extends string>(list: readonly T[], value: string | undefined): value is T {
  return value !== undefined && (list as readonly string[]).includes(value);
}

/** `#/brief/101` is the memo of task 101 in the brief, `#/daily/101` the same question in the dailies, `#/settings/general?x=1` the settings' general area, `#/moviola/alpha` the lanes of the project alpha,
 * `#/moviola/alpha/<id>` the same with that moment open, `#/moviola/alpha?q=probe` with a search. An address the
 * app does not know is the brief. */
export function parse(hash: string): Route {
  const [path = "", search = ""] = hash.replace(/^#\/?/, "").split("?");
  const [first, second, third] = path.split("/");
  const section: Section = known(SECTIONS, first) ? first : "brief";
  const area = section === "settings" ? (known(SETTINGS_AREAS, second) ? second : SETTINGS_AREAS[0]) : null;
  const step = section === "setup" ? (known(SETUP_PAGES, second) ? second : SETUP_STEPS[0]) : null;
  const project = section === "moviola" && second !== undefined && PROJECT.test(second) ? second : null;
  const moment = project !== null && third !== undefined && PROJECT.test(third) ? third : null;
  const params = new URLSearchParams(search);
  const only = (name: string): string | null => (project !== null ? (params.get(name)?.slice(0, 200) ?? null) : null);
  const lane = only("lane");
  const task = (section === "brief" || section === "daily" || section === "session") && second !== undefined && TASK.test(second) ? Number(second) : null;
  const from = section === "session" && known(FROMS, params.get("from") ?? undefined) ? (params.get("from") as From) : null;
  const handed = section === "idea" && params.get("from") === "setup";
  return { section, step, area, project, moment, query: only("q"), filters: only("filters"), hide: only("hide"), lane: lane !== null && PROJECT.test(lane) ? lane : null, task, from, handed };
}

export function href(section: Section): string {
  return `#/${section}`;
}

/** The memo of task `number`, in the brief. */
export function taskHref(number: number): string {
  return `#/brief/${number}`;
}

/** The question of task `number`, in the dailies: the same memo, reached from their queue. */
export function dailyHref(number: number): string {
  return `#/daily/${number}`;
}

/** The session screen of task `number`, opened from `from`: its back link returns there. */
export function sessionHref(number: number, from: From | null = null): string {
  return from === null ? `#/session/${number}` : `#/session/${number}?from=${from}`;
}

/** Where the session screen's back link goes: where it came from, or the task's memo. */
export function backHref(from: From | null, number: number): string {
  switch (from) {
    case "brief":
      return href("brief");
    case "daily":
      return dailyHref(number);
    case "console":
      return href("console");
    case "idea":
      return href("idea");
    default:
      return taskHref(number);
  }
}

/** A step of the guided setup, or the first project. */
export function setupHref(step: SetupPage): string {
  return `#/setup/${step}`;
}

export function projectHref(project: string): string {
  return `#/moviola/${project}`;
}

export function same(a: Route, b: Route): boolean {
  return (
    a.section === b.section &&
    a.step === b.step &&
    a.area === b.area &&
    a.project === b.project &&
    a.moment === b.moment &&
    a.query === b.query &&
    a.filters === b.filters &&
    a.hide === b.hide &&
    a.lane === b.lane &&
    a.task === b.task &&
    a.from === b.from &&
    a.handed === b.handed
  );
}

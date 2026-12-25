// The moviola's words: the catalog's ids for the core's kinds, health and lane states, the one format of a moment
// (the catalog's date-day-time, #439/D30: the same on every screen), and the order of the portfolio. Pure, over a
// Catalog, so the proofs run it in Node.
import type { Catalog } from "../i18n";
import type { Sign } from "./card";
import type { Lane, Model } from "./model";
import type { DirectionStatus, Health, MilestoneKind, ProjectSummary } from "./types";

/** The core's kinds by their names in the catalog, which kept the UX prototype's. */
export const KIND_ID: Record<MilestoneKind, string> = {
  milestone: "type-milestone",
  decision: "type-decision",
  gate: "type-gate",
  exception: "type-exception",
  exploration: "type-exploration",
  rejoin: "type-return",
  abandonment: "type-abandoned",
};

export const HEALTH_ID: Record<Health, string> = {
  healthy: "health-healthy",
  at_risk: "health-at-risk",
  waiting_on_owner: "health-waiting",
};

export const LANE_ID: Record<DirectionStatus, string> = {
  active: "moviola-lane-active",
  abandoned: "moviola-lane-abandoned",
  rejoined: "moviola-lane-rejoined",
};

/** A moment as every screen writes it, in this machine's time zone. */
export function timecode(strings: Catalog, t: number): string {
  return strings.message("date-day-time", { when: new Date(t) });
}

export function day(strings: Catalog, t: number): string {
  return strings.message("date-day", { when: new Date(t) });
}

/** A day of this machine's calendar, for the axis: the first milestone of each day carries its label. */
export function dayKey(t: number): string {
  const date = new Date(t);
  return `${date.getFullYear()}-${date.getMonth()}-${date.getDate()}`;
}

/** A lane's name: the main lane is a word of the catalog, the others their direction's id, as the prototype. */
export function laneName(strings: Catalog, model: Model, lane: Lane): string {
  return lane.id === model.timeline.main_direction ? strings.message("moviola-lane-main") : lane.id;
}

/** A direction as the card, the frame and the list of directions name it: its title, or its id when no record gives one.
 * `laneName` is the short name its row has on the stage. */
export function directionName(strings: Catalog, model: Model, lane: Lane): string {
  return lane.id === model.timeline.main_direction ? strings.message("moviola-direction-main-title") : (lane.title ?? lane.id);
}

/** What a sign beside a moment means, in the help's words (#618, `significatoBadge`). Defects with nobody saying how many
 * were closed say so: that is not zero. */
export function signWords(strings: Catalog, sign: Sign): string {
  if (sign.kind === "passed") return strings.message("moviola-sign-passed");
  if (sign.kind === "unfinished") return strings.message("moviola-sign-unfinished");
  const { found, closed } = sign;
  return closed === null ? strings.message("moviola-sign-found", { found }) : strings.message("moviola-sign-closed", { found, closed });
}

/** A sign's meaning in the legend under the stage (#619): the same as `signWords`, short enough for one line. */
export function legendWords(strings: Catalog, sign: Sign): string {
  if (sign.kind === "passed") return strings.message("moviola-legend-passed");
  if (sign.kind === "unfinished") return strings.message("moviola-legend-unfinished");
  const { found, closed } = sign;
  return closed === null ? strings.message("moviola-legend-found", { found }) : strings.message("moviola-legend-closed", { found, closed });
}

/** A direction's state, or that nobody declared it: a lane only its moments name has no record to say it (#618). */
export function stateWords(strings: Catalog, status: DirectionStatus | null): string {
  return strings.message(status === null ? "moviola-direction-undeclared" : LANE_ID[status]);
}

/** The state of a lane, the same on the stage, in the filters, in the directions and on the card (#618): the main line is
 * always active, a lane with no record says that nobody declared its state. */
export function laneState(strings: Catalog, model: Model, lane: Lane): string {
  return stateWords(strings, stateDeclared(model, lane) ? lane.status : null);
}

/** Whether something says the state of a lane: its record, or that it is the main line. */
export function stateDeclared(model: Model, lane: Lane): boolean {
  return lane.recorded || lane.id === model.timeline.main_direction;
}

/** The prototype's L0 (`disegnaL0`): the projects with a story first, then the rest, each group in the core's order. */
export function portfolioOrder(projects: readonly ProjectSummary[]): ProjectSummary[] {
  return [...projects].sort((a, b) => Number(a.milestones === 0) - Number(b.milestones === 0));
}

/** The registry's title without the prefix `[id] ` some carry, or the id when there is none. */
export function projectName(project: ProjectSummary): string {
  return (project.title || project.id).replace(/^\[[^\]]+\]\s*/, "");
}

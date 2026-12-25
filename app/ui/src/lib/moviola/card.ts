// The card of the moment under the pointer (#618): what the prototype's viewer shows on hover (the dossier's
// tools/moviola/static/moviola.js: `contenutoScheda`, `significatoBadge`, `posizionaScheda`), over the core's timeline.
// What it says of a moment, as values the screens turn into the catalog's words (text.ts), and where it goes. Pure, and
// types are all this file imports, so the proofs' Node runs it as it is (prove/card.js, against the prototype's cards).
import type { Model } from "./model";
import type { DirectionStatus, Health, MilestoneKind } from "./types";

/** What a sign beside a moment's mark says: a check passed, one did not conclude, or the defects found and how many of
 * them were closed, `null` when nobody declared it: that is never zero. */
export type Sign = { sign: string } & ({ kind: "passed" } | { kind: "unfinished" } | { kind: "defects"; found: number; closed: number | null });

export type Card = {
  kind: MilestoneKind;
  t: number;
  title: string;
  /** The main line, or the direction's title from its record. A lane only its moments name has no record: its id, and
   * a state nobody declared. */
  direction: { main: boolean; name: string; status: DirectionStatus | null };
  health: Health | null;
  signs: Sign[];
};

/** `significatoBadge`: what one of the model's badges means. */
export function signOf(badge: string): Sign {
  if (badge === "✓") return { sign: badge, kind: "passed" };
  if (badge === "?") return { sign: badge, kind: "unfinished" };
  const [closed, found] = badge.split("/");
  return { sign: badge, kind: "defects", found: Number(found), closed: closed === "?" ? null : Number(closed) };
}

/** The forms a sign takes, in the legend's order: the defects first, which no sign says by itself. */
const FORMS: readonly ((sign: Sign) => boolean)[] = [
  (sign) => sign.kind === "defects" && sign.closed !== null,
  (sign) => sign.kind === "defects" && sign.closed === null,
  (sign) => sign.kind === "passed",
  (sign) => sign.kind === "unfinished",
];

/** What the legend under the stage explains (#619): each form the story's signs take, by the first sign that has it. */
export function legendOf(model: Model): Sign[] {
  const signs = [...new Set(model.nodes.flatMap((node) => node.badges))].map(signOf);
  return FORMS.map((is) => signs.find(is)).filter((sign) => sign !== undefined);
}

/** `contenutoScheda`: the card of the moment at `index`. */
export function cardOf(model: Model, index: number): Card {
  const node = model.nodes[index] as Model["nodes"][number];
  const lane = model.lanes[node.lane] as Model["lanes"][number];
  const main = lane.id === model.timeline.main_direction;
  return {
    kind: node.milestone.kind,
    t: node.t,
    title: node.milestone.title,
    direction: { main, name: lane.title ?? lane.id, status: main || lane.recorded ? lane.status : null },
    health: node.milestone.health ?? null,
    signs: node.badges.map(signOf),
  };
}

/** A rectangle, in the window's pixels. */
export type Box = { left: number; top: number; right: number; bottom: number };
export type Size = { w: number; h: number };

/** Between the card and the moment's marks, and between the card and the edges of its room, as the prototype's. */
export const CARD_GAP = 14;
export const CARD_EDGE = 8;

/**
 * `posizionaScheda`: the card's top left corner, inside its room and off the moment: on its right, or on its left, or
 * under it, or above it, the first that has space. The room is the app's part of the window: all of it, or what the
 * guided demo's bar leaves. `around` holds what to keep off, the widest first: all the marks of the moment, then its
 * glyph alone, for a zoom where the marks leave no space. With none even then, which takes a window under the smallest
 * the app has, the corner farthest from the moment.
 */
export function placeCard(around: readonly Box[], card: Size, room: Box): { x: number; y: number } {
  const [x0, y0, x1, y1] = [room.left + CARD_EDGE, room.top + CARD_EDGE, room.right - CARD_EDGE - card.w, room.bottom - CARD_EDGE - card.h];
  const between = (v: number, low: number, high: number): number => Math.round(Math.max(low, Math.min(high, v)));
  for (const box of around) {
    const y = between((box.top + box.bottom - card.h) / 2, y0, y1);
    const right = Math.ceil(box.right + CARD_GAP);
    if (right <= x1) return { x: right, y };
    const left = Math.floor(box.left - CARD_GAP - card.w);
    if (left >= x0) return { x: left, y };
    const x = between(box.left, x0, x1);
    const below = Math.ceil(box.bottom + CARD_GAP);
    if (below <= y1) return { x, y: below };
    const above = Math.floor(box.top - CARD_GAP - card.h);
    if (above >= y0) return { x, y: above };
  }
  const box = around[around.length - 1] ?? room;
  const far = (low: number, high: number, from: number, to: number): number => (low + high < from + to ? to : from);
  return { x: between(far(box.left, box.right, x0, x1 + card.w), x0, x1), y: between(far(box.top, box.bottom, y0, y1 + card.h), y0, y1) };
}

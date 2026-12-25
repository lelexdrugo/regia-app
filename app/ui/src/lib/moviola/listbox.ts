// The list of moments in the page (#490): a window of the list (moments.ts) as the canvas's own children, which a
// browser keeps out of the picture and gives to the accessibility tree, the canvas being a listbox. The canvas keeps
// the focus and names the moment chosen with aria-activedescendant, so a screen reader reads it as the arrows choose
// it and the focus ring stays on the stage. Each option says its place in the whole list (aria-posinset and
// aria-setsize), not in the window; at the zoom of groups each group of the stage is a group of options, named once
// with its moments, its lane, its span, its kinds and its health (#489/V9). The window is rebuilt only when the moment
// chosen, the list or the words change, never at a frame. Words come from the catalog (`listText`, here and not in
// text.ts, which the proofs' Node runs and which imports nothing but types); titles and directions' ids are text from
// others, and sit in data-raw.
import type { Catalog } from "../i18n";
import { cardOf } from "./card";
import type { ListGroup, Order } from "./moments";
import { windowAt } from "./moments";
import type { Model } from "./model";
import { KINDS } from "./scene";
import { HEALTH_ID, KIND_ID, signWords, stateWords, timecode } from "./text";

/** The words of an entry, said one after the other: a word of the catalog, or text from others (`raw`). */
export type Words = { text: string; raw?: boolean }[];

export type ListText = {
  /** A moment's words, by its model index: kind, title, instant, lane, how the project was doing when not well, and what the
   * pointer's card adds to them (#618): off the main line its direction's name and state, and what its signs mean. */
  moment: (index: number) => Words;
  /** A group's words, the group `position` of `total` groups of several moments. */
  group: (group: ListGroup, position: number, total: number) => Words;
};

/**
 * How the list is in the page: `window`, the product's; `capped`, the renderer spike's, its first 200 entries only,
 * and `none`, no list at all, as before #490: the harness's negative controls (prove/access.js).
 */
export type ListMode = "window" | "capped" | "none";

/** The spike's cap: its hidden list stopped at this many items (src/a11y.js of commit 84871ea). */
export const SPIKE_CAP = 200;

export class MomentList {
  private readonly host: HTMLElement;
  private readonly model: Model;
  private readonly mode: ListMode;
  private text: ListText;
  private order: Order | null = null;
  private drawn = "";
  /** Windows rebuilt so far, for the proofs and the bench. */
  builds = 0;

  constructor(host: HTMLElement, model: Model, text: ListText, mode: ListMode = "window") {
    this.host = host;
    this.model = model;
    this.text = text;
    this.mode = mode;
  }

  /** The id of a moment's option, by its model index. */
  static id(index: number): string {
    return `moviola-moment-${index}`;
  }

  /** Other words (another language): the window is written again at the next render. */
  setText(text: ListText): void {
    this.text = text;
    this.drawn = "";
  }

  /**
   * The window around the moment chosen (a model index, -1 for none; then around the entry `anchor`). Returns the id
   * of the option of the moment chosen, or "" when the window has none. Nothing is written when nothing changed.
   */
  render(order: Order, chosen: number, anchor: number): string {
    if (this.mode === "none") return "";
    const at = chosen >= 0 ? (order.place[chosen] as number) : -1;
    const total = order.index.length;
    const [from, to] = this.mode === "capped" ? [0, Math.min(SPIKE_CAP, total)] : windowAt(order, at >= 0 ? at : Math.max(0, anchor));
    const key = `${from} ${to} ${chosen}`;
    const active = at >= from && at < to ? MomentList.id(chosen) : "";
    if (order === this.order && key === this.drawn) return active;
    this.order = order;
    this.drawn = key;
    this.builds += 1;
    const out = document.createDocumentFragment();
    let box: Node = out;
    let current = -1;
    for (let e = from; e < to; e++) {
      const index = order.index[e] as number;
      const g = order.groupOf ? (order.groupOf[e] as number) : -1;
      // A group of one is the moment alone, in the stage as in the list.
      const found = g >= 0 && order.groups ? (order.groups[g] as ListGroup) : null;
      const group = found && found.count > 1 ? found : null;
      if (!group) box = out;
      if (group && g !== current) {
        current = g;
        const element = document.createElement("div");
        const label = document.createElement("div");
        label.id = `moviola-group-${group.group}`;
        label.setAttribute("aria-hidden", "true");
        write(label, this.text.group(group, group.ordinal, order.several));
        element.setAttribute("role", "group");
        element.setAttribute("aria-labelledby", label.id);
        element.dataset["group"] = String(group.group);
        element.append(label);
        out.append(element);
        box = element;
      }
      const option = document.createElement("div");
      option.id = MomentList.id(index);
      option.setAttribute("role", "option");
      option.setAttribute("aria-selected", index === chosen ? "true" : "false");
      option.setAttribute("aria-posinset", String(group ? e - group.first + 1 : e + 1));
      option.setAttribute("aria-setsize", String(group ? group.count : total));
      option.dataset["id"] = this.model.nodes[index]?.milestone.id ?? "";
      write(option, this.text.moment(index));
      box.appendChild(option);
    }
    this.host.replaceChildren(out);
    return active;
  }
}

/** The words of an entry into `element`, one span each, text from others in data-raw. The comma ends the word's own
 * span and a space comes between spans: Chrome joins the children of a canvas, which have no layout, with a space, and
 * a comma on its own read « , » in its tree. */
function write(element: HTMLElement, words: Words): void {
  words.forEach((word, i) => {
    if (i > 0) element.append(" ");
    const span = document.createElement("span");
    span.textContent = i < words.length - 1 ? `${word.text},` : word.text;
    if (word.raw) span.setAttribute("data-raw", "");
    element.append(span);
  });
}

/** The words of the list: a moment's kind, title, instant, lane, the project's status when it
 * is not healthy, its direction's name and state off the main line, and what its signs mean (#618); a group's place among the groups of several, its moments, lane, span, kinds and health (#489/V9).
 * Titles and directions' ids are text from others. */
export function listText(strings: Catalog, model: Model): ListText {
  const laneWords = (index: number): Words[number] => {
    const lane = model.lanes[index];
    return !lane || lane.id === model.timeline.main_direction ? { text: strings.message("moviola-lane-main") } : { text: lane.id, raw: true };
  };
  // An arrow rebuilds the window, so what it says is formatted once: a direction's words for each lane and a sign's for
  // each form (#618), which are few, and a moment's all together the first time it is in the window.
  const directions = new Map<number, string>();
  const meanings = new Map<string, string>();
  const healths = new Map<string, string>();
  const known = new Map<number, Words>();
  const once = <K>(kept: Map<K, string>, key: K, make: () => string): string => {
    const text = kept.get(key) ?? make();
    kept.set(key, text);
    return text;
  };
  return {
    moment: (index) => {
      const before = known.get(index);
      if (before) return before;
      const node = model.nodes[index] as Model["nodes"][number];
      const m = node.milestone;
      const said: Words = [{ text: strings.message(KIND_ID[m.kind]) }, { text: m.title, raw: true }, { text: timecode(strings, node.t) }, laneWords(node.lane)];
      if (m.health !== "healthy") said.push({ text: once(healths, m.health, () => strings.message("moviola-list-health", { health: strings.message(HEALTH_ID[m.health]) })) });
      const { direction, signs } = cardOf(model, index);
      const more = signs.map((sign) => once(meanings, sign.sign, () => signWords(strings, sign)));
      if (!direction.main) {
        more.unshift(once(directions, node.lane, () => strings.message("moviola-list-direction", { name: direction.name, state: stateWords(strings, direction.status) })));
      }
      // One span for them all: each one more is a cost to every window.
      if (more.length > 0) said.push({ text: more.join(", ") });
      known.set(index, said);
      return said;
    },
    group: (group, position, total) => {
      const span = group.from === group.to ? timecode(strings, group.from) : strings.message("moviola-list-span", { from: timecode(strings, group.from), to: timecode(strings, group.to) });
      const said: Words = [
        { text: strings.message("moviola-list-group", { position, total }) },
        { text: strings.message("moviola-list-moments", { n: group.count }) },
        laneWords(group.lane),
        { text: span },
      ];
      KINDS.forEach((kind, k) => {
        const n = group.kinds[k] ?? 0;
        if (n > 0) said.push({ text: strings.message("moviola-list-kind", { kind: strings.message(KIND_ID[kind]), n }) });
      });
      if (group.atRisk > 0) said.push({ text: strings.message("moviola-list-at-risk", { n: group.atRisk }) });
      if (group.waiting > 0) said.push({ text: strings.message("moviola-list-waiting", { n: group.waiting }) });
      return said;
    },
  };
}

// The list of moments in Chrome (#490): what a screen reader reaches on the moviola's stage, by the keys a person
// presses, on x100's synthetic story (`#/moviola/x100`, 2,700 moments, the renderer spike's x100). The canvas is a
// listbox; the moment chosen is its active descendant, an option of a window of the list in the page.
//
// At the zoom of detail, by keys pressed as a keyboard sends them: Home, then → until the list ends. At every key the
// active descendant is an option inside the canvas, chosen, of the moment the story has next in time, with its title
// and its place in all 2,700; every moment is reached once, and the page never holds more than the window's options.
// Chrome's own accessibility tree is read at four of them: the first, one past the spike's 200, the middle, the last.
// PageDown and PageUp go ten moments. At the zoom of groups, the whole stage (lod.ts): the same walk again, every
// moment once, each group of the stage one stretch of the list, the groups in their order on the stage, each group of
// several named once, «Group k of n, m moments, lane»; its first 60 entries by keys as a keyboard sends them, all of it
// by keydown events from the page, a microtask apart: there a headless Chrome without GPU takes a tenth of a second for
// each frame of the whole stage, and the walk would take minutes. PageDown and PageUp go a group, End is the list's
// last entry. The live lines keep quiet while the stage holds the focus and speak from the transport; a hidden line
// says when the level of detail changes. The story as text, on alpha: nothing of it in the page while it is closed;
// opened, every moment once in time order, then each direction with its moments.
//
// The pointer's card (#618) is out of the tree, so what it says is said here: on the story of its fixture, moment by
// moment and in both languages, the option in Chrome's tree and the status line under the stage have the type, the
// title, the instant, the direction with its state, the health and what each sign means. The option leaves out two
// things as #490 left out health, the state every moment is in unless it says otherwise: a healthy moment, and a main
// line that is always active. The control: the words the list and the line had before.
//
// The negative controls (harness/main.ts, `list=`): no list, as before #490, must fail at the first moment, and the
// renderer spike's list, which stopped at 200 items, exactly at the 201st. The arrows chose every moment before #490
// too (#439/D38): what fails without the list is what a screen reader is told.
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { messages, speaker } from "./messages.js";
import { focus, focused, named, tree } from "./roles.js";
import { open } from "./views.js";

/** What Chrome's tree says at the steps of the guide for a walk with a real screen reader (screen-readers.md, #954), on the
 * pages it names. */
async function heardOnTheWalk(page, harness) {
  const heard = [];
  const names = async () => heard.push(...(await tree(page)).map((node) => node.name));
  const chosen = async () => {
    const { text, pos, size, label } = await read(page);
    heard.push(`${text}, ${pos} of ${size}`, label ?? "");
  };
  await fresh(page, harness, "#/moviola/alpha?data=demo&lang=en");
  await names();
  heard.push(...(await page.evaluate(`[...document.querySelectorAll("li.lane-card")].map((card) => {
    const read = card.cloneNode(true);
    for (const hidden of read.querySelectorAll("[aria-hidden=true]")) hidden.remove();
    return read.textContent;
  })`)));
  await page.evaluate(`${CANVAS}.focus()`);
  await key(page, "Home");
  await chosen();
  await fresh(page, harness, "#/moviola/alpha?data=demo&lang=en&text=open");
  heard.push(...(await page.evaluate(`document.querySelector(".story-text pre")?.textContent ?? ""`)).split("\n"));
  await fresh(page, harness, ROUTE);
  await page.evaluate(`${CANVAS}.focus()`);
  await key(page, "Home");
  await chosen();
  const level = () => page.evaluate(`document.getElementById("moviola-level").textContent`);
  for (let times = 0; times < 40 && (await level()) === ""; times++) await page.press("-");
  heard.push(await level());
  // The guide's group of several is the first at the widest zoom.
  for (let times = 0; times < 40; times++) await page.press("-");
  await key(page, "Home");
  await key(page, "ArrowRight");
  await chosen();
  await page.press("0");
  await page.waitFor(`document.getElementById("moviola-level").dataset.said !== ${JSON.stringify(heard.at(-3))}`, 5_000).catch(() => {});
  heard.push(await level());
  return heard.map((text) => text.replace(/\s+/g, " ").replace(/ ,/g, ",").trim());
}

/** The sentences of `quotes` that nothing of `heard` says: «…» stands for what the guide leaves out, and a number for any
 * other, as the groups follow the window's width. */
function unheard(quotes, heard) {
  const pattern = (quote) => new RegExp(quote.split("…").map((part) => part.trim().replace(/[.*+?^${}()|[\]\\]/g, "\\$&").replace(/\d+/g, "\\d+")).join(".*"));
  return quotes.filter((quote) => !heard.some((text) => pattern(quote).test(text)));
}

const ROUTE = "#/moviola/x100?data=demo&lang=en";
const CANVAS = `document.querySelector(".stage canvas")`;
const WINDOW = 31;
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const KEYS = {
  Home: ["Home", 36],
  End: ["End", 35],
  PageUp: ["PageUp", 33],
  PageDown: ["PageDown", 34],
  ArrowRight: ["ArrowRight", 39],
  Tab: ["Tab", 9],
};

/** A key as a keyboard sends it, to whatever holds the focus. */
async function key(page, name) {
  const [code, keyCode] = KEYS[name];
  await page.send("Input.dispatchKeyEvent", { type: "rawKeyDown", key: name, code, windowsVirtualKeyCode: keyCode });
  await page.send("Input.dispatchKeyEvent", { type: "keyUp", key: name, code, windowsVirtualKeyCode: keyCode });
}

/** What the list says now, read in the page: the active descendant and what it is. */
const READ = `() => {
  const canvas = ${CANVAS};
  const id = canvas.getAttribute("aria-activedescendant");
  const option = id ? document.getElementById(id) : null;
  const group = option && option.parentElement && option.parentElement.getAttribute("role") === "group" ? option.parentElement : null;
  const label = group ? document.getElementById(group.getAttribute("aria-labelledby"))?.textContent ?? "" : null;
  return {
    found: option !== null,
    inside: option !== null && canvas.contains(option),
    role: option?.getAttribute("role") ?? null,
    selected: option?.getAttribute("aria-selected") ?? null,
    moment: option?.dataset.id ?? null,
    text: option?.textContent ?? "",
    pos: Number(option?.getAttribute("aria-posinset") ?? 0),
    size: Number(option?.getAttribute("aria-setsize") ?? 0),
    group: group ? Number(group.dataset.group) : null,
    label,
    options: canvas.querySelectorAll("[role=option]").length,
    chosen: document.getElementById("moviola-status")?.dataset.selected ?? null,
  };
}`;
const read = (page) => page.evaluate(`(${READ})()`);

/** What is wrong with a step at the zoom of detail, against the story in time order: an empty string when nothing. */
function atDetail(expected) {
  return (state, e) => {
    const want = expected[e];
    if (!state.found) return "no active descendant in the page";
    if (!state.inside || state.role !== "option" || state.selected !== "true") return `not a chosen option of the canvas (${state.role}, ${state.selected})`;
    if (state.moment !== want.id || state.chosen !== want.id) return `the option of ${state.moment}, the stage's ${state.chosen}, for ${want.id}`;
    if (!state.text.includes(want.title)) return `its words lack the title: ${state.text.slice(0, 80)}`;
    if (state.pos !== e + 1 || state.size !== expected.length) return `place ${state.pos} of ${state.size}`;
    return "";
  };
}

/** Home, then → by keys until `count` entries or a wrong one: the states, and the first wrong entry. */
async function walk(page, wrong, count, sample = async () => {}) {
  await page.evaluate(`${CANVAS}.focus()`);
  await key(page, "Home");
  const states = [];
  for (let e = 0; e < count; e++) {
    if (e > 0) await key(page, "ArrowRight");
    const state = await read(page);
    const why = wrong(state, e);
    if (why) return { reached: e, failure: `entry ${e + 1}: ${why}`, states };
    states.push(state);
    await sample(e, state);
  }
  return { reached: count, failure: null, states };
}

/** The same walk by keydown events from the page, a microtask apart so the screen's words follow and no frame is
 * drawn; then → once more, which must hold at the end. */
async function walkInPage(page, wrong, count) {
  const states = await page.evaluate(`(async () => {
    const read = ${READ};
    const canvas = ${CANVAS};
    canvas.focus();
    const press = (key) => canvas.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
    const out = [];
    for (let e = 0; e <= ${count}; e++) {
      press(e === 0 ? "Home" : "ArrowRight");
      await Promise.resolve();
      await Promise.resolve();
      out.push(read());
    }
    return out;
  })()`);
  for (let e = 0; e < count; e++) {
    const why = wrong(states[e], e);
    if (why) return { reached: e, failure: `entry ${e + 1}: ${why}`, states: states.slice(0, e) };
  }
  const held = states[count]?.moment === states[count - 1]?.moment;
  return { reached: count, failure: held ? null : `→ after the last went on to ${states[count]?.moment}`, states: states.slice(0, count) };
}

/** The moment chosen as Chrome's accessibility tree has it: the focused listbox, its active descendant, its parent. */
async function inTree(page) {
  const { nodes } = await page.send("Accessibility.getFullAXTree");
  const value = (node, name) => node?.properties?.find((entry) => entry.name === name)?.value;
  const box = nodes.find((node) => node.role?.value === "listbox" && value(node, "focused")?.value === true);
  const ref = value(box, "activedescendant")?.relatedNodes?.[0]?.backendDOMNodeId;
  const option = nodes.find((node) => ref !== undefined && node.backendDOMNodeId === ref);
  const parent = option ? nodes.find((node) => node.nodeId === option.parentId) : undefined;
  return {
    listbox: box?.name?.value ?? null,
    role: option?.role?.value ?? null,
    name: option?.name?.value ?? "",
    selected: value(option, "selected")?.value === true,
    parent: parent ? `${parent.role?.value} ${JSON.stringify(parent.name?.value ?? "")}` : null,
  };
}

/** What the pointer's card says of each moment (#618), looked for in the option of the list and in the status line. */
async function likeTheCard(page, harness, ui, m) {
  const t = await import("../src/lib/moviola/text.ts");
  const { name, timeline, cards } = JSON.parse(readFileSync(join(ui, "harness/moviola.json"), "utf8")).cases.find((c) => c.name === "library");
  const model = m.prepare(timeline, 0);
  const missing = [];
  let before = 0;
  let sample = "";
  for (const language of ["it", "en"]) {
    const say = speaker(ui, language);
    await fresh(page, harness, `#/moviola/${name}?data=demo&lang=${language}`);
    await page.evaluate(`${CANVAS}.focus()`);
    for (const [i, card] of cards.entries()) {
      await key(page, i === 0 ? "Home" : "ArrowRight");
      const lane = model.lanes[model.nodes[i].lane];
      const main = lane.id === timeline.main_direction;
      const state = say(main || lane.recorded ? t.LANE_ID[card.direction.status] : "moviola-direction-undeclared");
      const when = await page.evaluate(`document.querySelector("output.timecode").textContent`);
      const signs = card.signs.map((sign) => (sign.kind === "passed" ? say("moviola-sign-passed") : sign.kind === "unfinished" ? say("moviola-sign-unfinished")
        : sign.closed === null ? say("moviola-sign-found", { found: sign.found }) : say("moviola-sign-closed", { found: sign.found, closed: sign.closed })));
      const both = [say(t.KIND_ID[card.kind]), card.title, when, ...signs];
      const project = say("moviola-list-health", { health: say(t.HEALTH_ID[card.health]) });
      const direction = main ? [say("moviola-direction-main-title"), state] : [lane.title ?? lane.id, state];
      const wanted = {
        option: [...both, ...(main ? [say("moviola-lane-main")] : direction), ...(card.health === "healthy" ? [] : [project])],
        status: [...both, ...direction, project],
      };
      const option = (await inTree(page)).name;
      const status = await page.evaluate(`document.getElementById("moviola-status").innerText.replace(/\\s+/g, " ")`);
      for (const [where, text] of Object.entries({ option, status })) {
        const lost = wanted[where].filter((words) => !text.includes(words.replace(/\s+/g, " ")) && !text.includes(words));
        if (lost.length) missing.push(`${language} ${i + 1}, ${where}: ${lost.map((words) => `«${words}»`).join(" ")} in «${text.slice(0, 160)}»`);
      }
      // As before #618: the line without its hidden part.
      const shown = await page.evaluate(`(() => { const p = document.getElementById("moviola-status").cloneNode(true); p.querySelector(".sr")?.remove(); return p.textContent; })()`);
      if (wanted.status.some((words) => !shown.includes(words))) before += 1;
      if (language === "en" && card.signs.length === 3) sample = option;
    }
  }
  return { missing, sample, caught: before === 2 * cards.length, of: 2 * cards.length };
}

/** A fresh load of `route`, its stage drawn. */
let loads = 0;
/** What a screen reader goes through on the page, in the order it reads it, which is not the order Chrome lists the tree's
 * nodes in: its texts and its buttons. */
async function inReadingOrder(page) {
  const { nodes } = await page.send("Accessibility.getFullAXTree");
  const byId = new Map(nodes.map((node) => [node.nodeId, node]));
  const read = [];
  const go = (node) => {
    const role = node?.role?.value;
    if (node && !node.ignored && (role === "StaticText" || role === "button")) read.push({ role, name: (node.name?.value ?? "").trim() });
    if (role !== "button") for (const child of node?.childIds ?? []) go(byId.get(child));
  };
  go(nodes.find((node) => node.parentId === undefined));
  return read;
}

/** #958: on the console of `data`, `waits` is read, then the buttons that call it off, `buttons`, with no other of the
 * controller's and no word of a stop. What is wrong with it, or nothing. */
async function waitsRead(page, harness, data, language, say, waits, buttons) {
  await open(page, harness, `#/console?data=${data}&lang=${language}`);
  const read = await inReadingOrder(page);
  const said = read.findLastIndex((node) => node.role === "StaticText" && node.name === waits);
  const ofTheController = ["console-start", "console-resume", "console-round", "console-round-cancel", "console-pause", "console-stop"].map((id) => say(id));
  const offered = read.flatMap((node, index) => (node.role === "button" && ofTheController.includes(node.name) ? [`${node.name}${index > said ? "" : " before it"}`] : []));
  const wrong = [
    ...(said < 0 ? ["it is not read"] : []),
    ...(JSON.stringify(offered) === JSON.stringify(buttons.map((id) => say(id))) ? [] : [`buttons ${JSON.stringify(offered)}`]),
    ...(read.some((node) => node.name === say("console-stopping")) ? ["a stop is read"] : []),
  ];
  return wrong.join("; ");
}

/** #960: one run that waits called off with the keyboard alone, from the console's heading: Tab's first stop is its button,
 * with a ring, and `key` presses it. Then nothing waits, the controller is as it was, and Tab goes on in its block, not from
 * the top of the page.
 * What is wrong with it, or nothing. */
async function calledOffByKeys(page, harness, data, key, language, say) {
  await open(page, harness, `#/console?data=${data}&lang=${language}`);
  const state = `document.querySelector("[data-console] .qgroup-head [data-state]").dataset.state`;
  const before = await page.evaluate(state);
  await page.evaluate(`document.querySelector("[data-console] h1").focus()`);
  await page.press("Tab");
  const button = await focused(page);
  const ring = await page.evaluate(`(() => { const style = getComputedStyle(document.activeElement); return style.outlineStyle !== "none" && parseFloat(style.outlineWidth) >= 1; })()`);
  await page.press(key);
  const waits = `document.querySelector("[data-console]").innerText.includes(${JSON.stringify(say("console-round-waiting"))})`;
  const calledOff = await page.waitFor(`!${waits}`, 3_000).then(() => true, () => false);
  const after = await page.evaluate(state);
  await page.press("Tab");
  const block = await page.evaluate(`document.activeElement.closest("section")?.getAttribute("aria-labelledby") ?? null`);
  const wrong = [
    ...(button?.role === "button" && button.name === say("console-round-cancel") ? [] : [`Tab reaches ${named(button)}`]),
    ...(ring ? [] : ["no ring"]),
    ...(calledOff ? [] : ["it still waits"]),
    ...(after === before ? [] : [`${before}, then ${after}`]),
    ...(block === "console-controller" ? [] : [`Tab goes on in ${block}`]),
  ];
  return wrong.join("; ");
}

async function fresh(page, harness, route) {
  loads += 1;
  await page.goto(`${harness}?load=access${loads}${route}`);
  await page.waitFor(`document.documentElement.dataset.settled === ${JSON.stringify(route)}`, 30_000);
  await page.waitFor(`Number(${CANVAS}?.dataset.frames) > 0`, 10_000);
}

export const access = {
  browser: true,
  async run({ ui, page, harness }) {
    const errors = page.consoleErrors.length;
    const started = Date.now();
    await page.send("Accessibility.enable");
    const m = await import("../src/lib/moviola/model.ts");
    const s = await import("../src/lib/moviola/scene.ts");
    const l = await import("../src/lib/moviola/lod.ts");
    const { syntheticTimeline } = await import("../harness/synthetic.ts");
    const en = messages(ui, "en");
    const model = m.prepare(syntheticTimeline(100), 0);
    const expected = model.nodes.map((node) => ({ id: node.milestone.id, title: node.milestone.title }));
    const total = expected.length;
    const results = [];
    const check = (name, ok, detail = "") => results.push([name, ok, detail]);
    await page.resize(1440, 900);

    // The zoom of detail: every moment by the arrows, in time order, each one told.
    await fresh(page, harness, ROUTE);
    const samples = [];
    const at = new Set([0, 250, total >> 1, total - 1]);
    const detail = await walk(page, atDetail(expected), total, async (e) => {
      if (at.has(e)) samples.push([e, await inTree(page)]);
    });
    await key(page, "ArrowRight");
    const heldAtEnd = (await read(page)).moment === expected[total - 1].id;
    const reached = new Set(detail.states.map((state) => state.moment));
    const most = Math.max(0, ...detail.states.map((state) => state.options));
    check(`the zoom of detail: Home, then → by keys reaches each of the ${total} moments in time order, each the canvas's chosen option with its title and place; the end holds`,
      detail.failure === null && reached.size === total && heldAtEnd, detail.failure ?? `${detail.reached} entries, ${reached.size} moments`);
    check(`the page holds a window of the list, at most ${WINDOW} options, never the whole story`, most > 0 && most <= WINDOW, `at most ${most} options`);
    const toldRight = samples.filter(([e, node]) => node.role === "option" && node.selected && node.name.includes(expected[e].title) && node.listbox === en["moviola-stage"]);
    check("Chrome's tree: the focused listbox names the moment chosen, at the first, past the 200th, the middle and the last",
      samples.length === 4 && toldRight.length === 4, samples.map(([e, node]) => `${e + 1}: ${node.role} «${node.name.slice(0, 70)}»`).join("; "));

    // PageUp and PageDown at the zoom of detail: ten moments.
    await key(page, "Home");
    await key(page, "PageDown");
    const ten = await read(page);
    await key(page, "PageDown");
    await key(page, "PageUp");
    const back = await read(page);
    check("PageDown and PageUp go ten moments", ten.moment === expected[10].id && back.moment === expected[10].id, `${ten.pos}, ${back.pos}`);

    // The live lines: quiet while the stage holds the focus, speaking from the transport.
    const live = () => page.evaluate(`[document.getElementById("moviola-status").getAttribute("aria-live"), document.querySelector(".at-date")?.getAttribute("aria-live") ?? null]`);
    const onStage = await live();
    await key(page, "Tab");
    const away = await page.evaluate(`document.activeElement?.getAttribute("aria-label") ?? ""`);
    const fromTransport = await live();
    await page.evaluate(`document.activeElement.click()`);
    await sleep(50);
    const told = await page.evaluate(`document.getElementById("moviola-status").dataset.selected`);
    check("the status line and the panel at the playhead keep quiet on the stage, and speak from the transport",
      JSON.stringify(onStage) === '["off","off"]' && JSON.stringify(fromTransport) === '["polite","polite"]' && told === expected[9].id,
      `on the stage ${onStage}; from «${away}» ${fromTransport}, which chose ${told}`);

    // The zoom of groups: the wheel takes the stage to the whole of itself.
    await page.evaluate(`${CANVAS}.focus()`);
    const [left, top, width, height] = await page.evaluate(`(() => { const r = ${CANVAS}.getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; })()`);
    await page.send("Input.dispatchMouseEvent", { type: "mouseWheel", x: left + width / 2, y: top + height / 3, deltaX: 0, deltaY: 6000, buttons: 0 });
    await page.waitFor(`${CANVAS}.dataset.groups !== ""`, 5_000).catch(() => {});
    await page.waitFor(`document.getElementById("moviola-level")?.dataset.said !== ""`, 5_000).catch(() => {});
    const level = await page.evaluate(`document.getElementById("moviola-level").dataset.said`);
    const [w, h] = (await page.evaluate(`${CANVAS}.dataset.view`)).split(" ").map(Number);
    const z = Number((await page.evaluate(`${CANVAS}.dataset.camera`)).split(" ")[2]);
    const lay = m.layout(model, w, h, null);
    const scene = s.buildScene(model, lay);
    const sceneOf = new Map();
    scene.node.forEach((index, k) => sceneOf.set(index, k));
    const groups = l.groupsAt(scene, model, l.groupZoom(z));
    const several = [];
    for (let g = 0; g < groups.n; g++) if (l.size(groups, g) > 1) several.push(g);
    const ordinal = new Map(several.map((g, i) => [g, i + 1]));
    const groupOf = (id) => groups.of[sceneOf.get(model.byId.get(id)?.index)];
    const laneOf = (g) => (model.lanes[groups.lane[g]].id === model.timeline.main_direction ? en["moviola-lane-main"] : model.lanes[groups.lane[g]].id);
    check("past the zoom of groups, the hidden line says so", level === en["moviola-list-level-groups"], `«${level}» at zoom ${z}`);

    // A step at the zoom of groups, against lod.ts's groups: one stretch each, in their order, named, placed.
    const atGroups = () => {
      let last = -1;
      const done = new Set();
      const first = new Map();
      return (state, e) => {
        if (!state.found) return "no active descendant in the page";
        if (!state.inside || state.role !== "option" || state.selected !== "true" || state.chosen !== state.moment) return `not the canvas's chosen option (${state.role}, ${state.selected}, ${state.chosen})`;
        const g = groupOf(state.moment);
        if (g === undefined) return `${state.moment} in no group`;
        if (g !== last) {
          if (g < last || done.has(g)) return `group ${g} after group ${last}: not the stage's order, or one group in two stretches`;
          if (last >= 0) done.add(last);
          last = g;
          first.set(g, e);
        }
        const n = l.size(groups, g);
        if (n === 1) {
          if (state.group !== null) return "a group of one in a group of options";
          if (state.pos !== e + 1 || state.size !== total) return `a moment alone at place ${state.pos} of ${state.size}`;
        } else {
          if (state.group !== g) return `in the group of options ${state.group}, on the stage ${g}`;
          const said = `Group ${ordinal.get(g)} of ${several.length}, ${n} moments, ${laneOf(g)}, `;
          if (!state.label.startsWith(said)) return `the group named «${state.label.slice(0, 70)}» for «${said}»`;
          const place = e - first.get(g) + 1;
          if (state.pos !== place || state.size !== n) return `place ${state.pos} of ${state.size} in its group, for ${place} of ${n}`;
        }
        if (!state.text.includes(model.byId.get(state.moment).milestone.title)) return "its words lack the title";
        return "";
      };
    };
    let groupSample = null;
    const byKeys = await walk(page, atGroups(), 60, async (e, state) => {
      if (!groupSample && state.group !== null && state.pos === 2) groupSample = await inTree(page);
    });
    check("the zoom of groups by keys: Home, then → through the first 60 entries, group by group, each group of several named once",
      byKeys.failure === null && byKeys.states.some((state) => state.group !== null), byKeys.failure ?? `${byKeys.states.filter((state) => state.group !== null).length} of 60 in a group of several`);
    check("Chrome's tree: an option of a group of several sits in a group named by its place, its moments and its lane",
      groupSample !== null && groupSample.role === "option" && groupSample.selected && /^group "Group \d+ of \d+, \d+ moments, [^,]+, /.test(groupSample.parent ?? ""),
      groupSample ? `${groupSample.parent} › ${groupSample.role} «${groupSample.name.slice(0, 50)}»` : "no option in a group of several");
    const grouped = await walkInPage(page, atGroups(), total);
    const covered = new Set(grouped.states.map((state) => state.moment));
    check(`the zoom of groups (${groups.n} groups, ${several.length} of several), the whole walk: each moment once, group by group in the stage's order, each group named with its moments; the end holds`,
      grouped.failure === null && covered.size === total && several.length > 0, grouped.failure ?? `${covered.size} moments`);

    // PageDown and PageUp go a group; End is the list's last entry.
    await page.evaluate(`${CANVAS}.focus()`);
    await key(page, "Home");
    await key(page, "PageDown");
    const next = await read(page);
    await key(page, "ArrowRight");
    await key(page, "PageUp");
    const start = await read(page);
    const firstOfNext = grouped.states.find((state) => groupOf(state.moment) !== groupOf(grouped.states[0].moment));
    await key(page, "End");
    const end = await read(page);
    check("at the zoom of groups PageDown goes to the next group, PageUp back to its start, End to the list's last entry",
      next.moment === firstOfNext?.moment && start.moment === firstOfNext?.moment && end.moment === grouped.states.at(-1)?.moment,
      `${next.moment} for ${firstOfNext?.moment}; ${start.moment}; End ${end.moment} for ${grouped.states.at(-1)?.moment}`);

    // Back to the zoom of detail: the hidden line says so.
    await page.press("0");
    await page.waitFor(`${CANVAS}.dataset.groups === ""`, 5_000).catch(() => {});
    await sleep(50);
    const backIn = await page.evaluate(`document.getElementById("moviola-level").dataset.said`);
    check("back at the zoom of detail, the hidden line says so", backIn === en["moviola-list-level-detail"], `«${backIn}»`);

    // The story as text, on alpha: closed, nothing of it asked; open, the core's document of the same project
    // (harness/stories.json, which crates/regia-conformance/tests/moviola_export.rs keeps equal to the core's export),
    // byte for byte in the page, its decisions and references included, and shown with its line ends and spaces. The
    // negative control: the same text as a paragraph shows it, its spaces collapsed, must differ.
    const stories = JSON.parse(readFileSync(join(ui, "harness/stories.json"), "utf8"));
    const wanted = stories.alpha.en;
    await fresh(page, harness, "#/moviola/alpha?data=demo&lang=en");
    const closed = await page.evaluate(`[document.querySelector("details.story-text")?.open, document.querySelector(".story-text pre") === null]`);
    await fresh(page, harness, "#/moviola/alpha?data=demo&lang=en&text=open");
    const shown = await page.evaluate(`(() => {
      const pre = document.querySelector(".story-text pre.story-document");
      if (!pre) return null;
      const seen = pre.innerText;
      pre.style.whiteSpace = "normal";
      const flat = pre.innerText;
      pre.style.whiteSpace = "";
      return { text: pre.textContent, seen, flat };
    })()`);
    const trail = (text) => text.replace(/\n$/, "");
    check("the story as text: closed, nothing asked; open, the core's document of the project byte for byte, decisions and references included, shown with its line ends",
      closed[0] === false && closed[1] === true && shown !== null && shown.text === wanted && trail(shown.seen) === trail(wanted)
        && wanted.includes("- **Decisions of that period** (pointers, not copied):") && wanted.includes("- **Reports:**"),
      `closed ${JSON.stringify(closed)}; ${shown === null ? "no document" : `${shown.text.length} of ${wanted.length} characters, shown ${trail(shown.seen) === trail(wanted) ? "as it is" : "otherwise"}`}`);
    const caughtStory = shown !== null && trail(shown.flat) !== trail(wanted);

    // What the pointer's card says, said by the list and by the status line (#618).
    const card = await likeTheCard(page, harness, ui, m);
    check(`the list's option and the status line say what the pointer's card does, on ${card.of} moments in two languages`, card.missing.length === 0,
      card.missing.length ? card.missing.slice(0, 3).join("; ") : `«${card.sample}»`);

    // What the guide of the walk quotes (#954), and a sentence it had until then, which the app no longer says.
    const guide = readFileSync(join(ui, "screen-readers.md"), "utf8").split("## The walk")[1].split("\n## ")[0];
    const quotes = [...guide.matchAll(/«([^»]*[^»…][^»]*)»/g)].map((match) => match[1]);
    const walked = Date.now();
    const heard = await heardOnTheWalk(page, harness);
    const unsaid = unheard(quotes, heard);
    check(`every sentence the guide of the walk quotes is said, ${quotes.length} of them`, quotes.length > 10 && unsaid.length === 0, `${unsaid.join(" | ")} ${((Date.now() - walked) / 1000).toFixed(1)} s`.trim());
    const caughtGuide = unheard(["The project's lanes: drag to move them, scroll to zoom, the arrow keys go from moment to moment"], heard).length === 1;

    // The brief and the console (#954). What to do about a check that did not run is read; what the source said is in a
    // disclosure with its name, closed, and not in the tree until Enter opens it. The console reads the agent at work, then
    // the one chosen since, then what to do, in this order.
    await open(page, harness, "#/brief?data=one&unchecked=git&why=not_a_repo&lang=en");
    const theDetail = (node) => node.role === "DisclosureTriangle" && node.name === en["brief-unchecked-details"];
    const closedTree = await tree(page);
    const holds = (nodes, text) => nodes.some((node) => node.name.includes(text));
    const gitSaid = closedTree.find(theDetail);
    if (gitSaid) {
      await focus(page, gitSaid);
      await page.press("Enter");
    }
    const openTree = await tree(page);
    check("the brief: what to do is read, and what git said is in a closed disclosure that Enter opens",
      holds(closedTree, speaker(ui, "en")("brief-unchecked-git-not-a-repo", { n: 2 })) && gitSaid?.expanded === false && !holds(closedTree, "fatal:") && openTree.find(theDetail)?.expanded === true && holds(openTree, "fatal:"),
      `${gitSaid?.name}: ${gitSaid?.expanded}, then ${openTree.find(theDetail)?.expanded}`);
    await open(page, harness, "#/console?data=demo&agent=changed&lang=en");
    const spokenLines = (await tree(page)).filter((node) => node.role === "StaticText").map((node) => node.name.trim());
    const linesAt = [en["console-agent"], "claude · opus · high", en["console-agent-chosen"], "codex · gpt-5-codex · medium", en["console-agent-apply"]].map((text) => spokenLines.indexOf(text));
    check("the console: the agent at work, the one chosen since and what to do are read in this order", linesAt.every((place, index) => place >= 0 && (index === 0 || place > linesAt[index - 1])), JSON.stringify(linesAt));
    // #958: what waits for the run under way is read before the buttons that call it off, and no word of a stop with it.
    for (const language of ["en", "it"]) {
      const say = speaker(ui, language);
      for (const [data, waits, buttons] of [
        ["waiting", say("console-state", { state: "waiting" }), ["console-pause", "console-stop"]],
        ["waiting-round", say("console-round-waiting"), ["console-round-cancel"]],
        ["waiting-round-paused", say("console-round-waiting"), ["console-round-cancel", "console-stop"]],
      ]) {
        const wrong = await waitsRead(page, harness, data, language, say, waits, buttons);
        check(`the console, ${data}, ${language}: what waits is read, then what calls it off`, wrong === "", wrong);
      }
      // #960: from off and from paused, with each of the keys that press a button.
      for (const [data, key] of [["waiting-round", "Enter"], ["waiting-round-paused", " "]]) {
        const wrong = await calledOffByKeys(page, harness, data, key, language, say);
        check(`the console, ${data}, ${language}: the run asked for is called off by keys, and the controller is as it was`, wrong === "", wrong);
      }
    }
    const says = speaker(ui, "en");
    const stops = await waitsRead(page, harness, "paused", "en", says, says("console-state", { state: "waiting" }), ["console-pause", "console-stop"]);
    const caughtStop = stops !== "";
    const pauses = await calledOffByKeys(page, harness, "waiting", "Enter", "en", says);
    const caughtPause = pauses !== "";

    // The negative controls: no list at all, and the spike's list of 200.
    await fresh(page, harness, `${ROUTE}&list=none`);
    const none = await walk(page, atDetail(expected), total);
    await fresh(page, harness, `${ROUTE}&list=capped`);
    const capped = await walk(page, atDetail(expected), total);
    const caughtNone = none.reached === 0;
    const caughtCapped = capped.reached === 200;

    for (const [name, ok, detail] of results) console.log(`${ok ? "ok " : "NO "} ${name}${detail ? `  → ${detail}` : ""}`);
    console.log(`negative control, no list (as before #490): ${caughtNone ? "caught" : "NOT CAUGHT"} (${none.failure ?? "no failure"})`);
    console.log(`negative control, the spike's list of 200: ${caughtCapped ? "caught" : "NOT CAUGHT"} (${capped.failure ?? "no failure"})`);
    console.log(`negative control, the story's text with its spaces collapsed: ${caughtStory ? "caught" : "NOT CAUGHT"}`);
    console.log(`negative control, the status line as it was before the card: ${card.caught ? "caught" : "NOT CAUGHT"}`);
    console.log(`negative control, a sentence the guide quoted and the app no longer says: ${caughtGuide ? "caught" : "NOT CAUGHT"}`);
    console.log(`negative control, a run that finishes before a pause, read as one a start waits for: ${caughtStop ? "caught" : "NOT CAUGHT"} (${stops})`);
    console.log(`negative control, a pause of the controller read as one run called off: ${caughtPause ? "caught" : "NOT CAUGHT"} (${pauses})`);
    console.log(`time: ${((Date.now() - started) / 1000).toFixed(1)} s`);
    const newErrors = page.consoleErrors.slice(errors);
    console.log(`errors in the console: ${newErrors.length}`);
    for (const error of [...new Set(newErrors)].slice(0, 10)) console.log(`  ${error}`);
    return results.every(([, ok]) => ok) && caughtNone && caughtCapped && caughtStory && card.caught && caughtGuide && caughtStop && caughtPause && newErrors.length === 0;
  },
};

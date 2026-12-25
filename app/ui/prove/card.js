// The card of the moment under the pointer (#618), for the moviola's proof (prove/moviola.js).
//
// First in Node: on every moment of every case of harness/moviola.json the product's card (`cardOf`) says, field by
// field, what the prototype's does (`contenutoScheda`, recorded by prove/moviola-record.mjs), and each form a sign can
// take means what `significatoBadge` says. Two deviations, stated: of a lane no record names the prototype writes the
// main line's title and the state «active»; the product gives the lane's id and says nobody declared its state; and the
// defects found with nobody saying how many were closed are the prototype's D3 and the product's ?/3, in the form of 3/4
// (#619, `inOurSigns`). The legend under the stage has each form the story's signs take, once, the defects first. Then
// where the card goes (`placeCard`), swept over the window: always inside it and off the moment. The controls: each
// field in turn taken off the card, and a card always put on the right.
//
// Then in Chrome, with a real pointer. Every moment of every case in both languages: the card in the page has the
// prototype's fields in the catalog's words, and the mark has ink. It is out of the accessibility tree, of the pointer's
// way and of the page's flow, with no movement; in the pseudo-locale it has no word from outside the catalog. Near each
// edge and corner of the stage, at three sizes of the window, on x10's story: inside the window and off the marks. It
// goes on a press and through a drag, when the view moves, at a zoom by the wheel or the keys, off the stage, on the
// tape, when the page scrolls and when the filters take the moment away; it comes back at the next move over a moment.
// Under the guided demo's bar it is beside its moment too. Zoomed out, a group of several moments has none. «Click to open it» holds, under the playhead too. Last the frames:
// one when the pointer comes over a moment, one when it leaves, none for a move within it. The legend's words too, on
// every story in both languages. The controls: the same checks of the words with the card's health and the legend's
// first sign taken out of the page.
import { speaker } from "./messages.js";

const CANVAS = `document.querySelector(".stage canvas")`;
const CARD = `document.querySelector(".moment-card")`;
const SIZES = [[1440, 900], [1024, 700], [720, 450]];
/** The legend under the stage: each sign with what it says, none when the page has no legend in sight. */
const LEGEND = `[...document.querySelectorAll(".stage-legend:not(.away) > span")].map((item) => [...item.children].map((part) => part.textContent.trim()))`;

/** The recording with the one sign the product writes its own way (#619): the prototype's `D3` as `?/3`. */
export function inOurSigns(fixture) {
  const ours = (sign) => sign.replace(/^D(\d+)$/, "?/$1");
  for (const { expected, cards } of fixture.cases) {
    for (const node of expected.nodes) node.badges = node.badges.map(ours);
    for (const card of cards) for (const sign of card.signs) sign.sign = ours(sign.sign);
  }
  for (const sign of fixture.signs) sign.sign = ours(sign.sign);
  return fixture;
}

/** The form a sign takes, as the legend orders them. */
const formOf = (sign) => (sign.kind === "defects" ? (sign.closed === null ? 1 : 0) : sign.kind === "passed" ? 2 : 3);

/** What the legend of a story must have: the first sign of each form, from the recording of its cards. */
function legendWanted(cards) {
  const first = [];
  for (const sign of cards.flatMap((card) => card.signs)) first[formOf(sign)] ??= sign;
  return first.filter(Boolean);
}

/** An instant as the prototype writes it, in its time zone. */
function prototypeTime(t) {
  const parts = Object.fromEntries(
    new Intl.DateTimeFormat("it-IT", { timeZone: "Europe/Rome", hourCycle: "h23", day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" })
      .formatToParts(new Date(t)).map((p) => [p.type, p.value]));
  return `${parts.day}·${parts.month} ${parts.hour}:${parts.minute}`;
}

/** What the product must say for a card of the prototype: the same, but for a lane with no record. */
function wanted(recorded, lane, main) {
  const named = lane.id === main || lane.recorded;
  return { ...recorded, direction: named ? recorded.direction : { name: lane.id, status: null } };
}

/** The fields of a card, in the recording's shape. The main line's name is the prototype's word for it. */
function fields(card, id, mainTitle) {
  return { id, mark: true, kind: card.kind, when: prototypeTime(card.t), title: card.title,
    direction: { name: card.direction.main ? mainTitle : card.direction.name, status: card.direction.status }, health: card.health, signs: card.signs, click: true };
}

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const sorted = (sign) => Object.fromEntries(Object.entries(sign).sort(([a], [b]) => a.localeCompare(b)));
/** The names of the fields two cards do not agree on. */
const apart = (want, got) => Object.keys(want).filter((key) =>
  !same(key === "signs" ? want.signs.map(sorted) : want[key], key === "signs" ? (got.signs ?? []).map(sorted) : got[key]));

export async function cardInNode(m, fixture) {
  const c = await import("../src/lib/moviola/card.ts");
  const checks = [];
  const check = (name, ok, detail = "") => checks.push([name, ok, detail]);
  const mainTitle = fixture.cases.find((x) => x.name === "viewer").cards[0].direction.name;
  const wrong = [];
  const missed = new Set(["mark", "kind", "when", "title", "direction", "health", "signs", "click"]);
  let compared = 0;
  let unnamed = 0;
  for (const { name, timeline, cards } of fixture.cases) {
    const model = m.prepare(timeline, 0);
    if (cards.length !== model.nodes.length) wrong.push(`${name}: ${cards.length} cards for ${model.nodes.length} moments`);
    cards.forEach((recorded, i) => {
      const lane = model.lanes[model.nodes[i].lane];
      const want = wanted(recorded, lane, timeline.main_direction);
      if (want.direction !== recorded.direction) unnamed += 1;
      const got = fields(c.cardOf(model, i), model.nodes[i].milestone.id, mainTitle);
      const differ = apart(want, got);
      if (differ.length) wrong.push(`${name}/${recorded.id}: ${differ.map((key) => `${key} ${JSON.stringify(want[key])} ≠ ${JSON.stringify(got[key])}`).join(", ")}`);
      compared += 1;
      // The control: each field in turn off the card, on a moment where the prototype has something to say in it.
      for (const key of [...missed]) {
        if (key === "signs" && want.signs.length === 0) continue;
        const less = { ...got };
        delete less[key];
        if (apart(want, less).includes(key)) missed.delete(key);
      }
    });
  }
  check(`the card of each of the ${compared} moments says what the prototype's does, field by field; of the ${unnamed} on a lane no record names, the lane's id and no state`,
    wrong.length === 0 && unnamed > 0, wrong.slice(0, 3).join("; "));
  // JSON writes a number that is not one as null, the word for «nobody declared it»: told apart here.
  const misread = (s, read) => !same(sorted(s), sorted(read)) || Object.values(read).some(Number.isNaN);
  const signs = fixture.signs.filter((s) => misread(s, c.signOf(s.sign)));
  check(`each of the ${fixture.signs.length} forms of a sign means what the prototype says`, signs.length === 0, signs.map((s) => s.sign).join(", "));
  const literal = (sign) => (([closed, found]) => ({ sign, kind: "defects", found: Number(found), closed: Number(closed) }))(sign.split("/"));
  const undeclared = fixture.signs.filter((s) => s.kind === "defects" && s.closed === null);
  check("negative control, a ? before the defects read as a number, is caught", undeclared.length > 0 && undeclared.every((s) => misread(s, literal(s.sign))));
  const legends = fixture.cases.filter(({ timeline, cards }) => !same(c.legendOf(m.prepare(timeline, 0)).map(sorted), legendWanted(cards).map(sorted)));
  check("the legend has each form the story's signs take, once, the defects first", legends.length === 0, legends.map(({ name }) => name).join(", "));
  const model = m.prepare(fixture.cases.find((x) => x.name === "viewer").timeline, 0);
  model.nodes[0].milestone.health = null;
  check("a health nobody declared stays undeclared", c.cardOf(model, 0).health === null);

  // Where it goes: the moment anywhere in the window, at three zooms, with no sign and with three and a tall pile of rings.
  const clear = (place, card, box) => place.x + card.w <= box.left || place.x >= box.right || place.y + card.h <= box.top || place.y >= box.bottom;
  const inside = (place, card, w, h) => place.x >= c.CARD_EDGE && place.y >= c.CARD_EDGE && place.x + card.w <= w - c.CARD_EDGE && place.y + card.h <= h - c.CARD_EDGE;
  const alwaysRight = (around, card) => ({ x: around[0].right + c.CARD_GAP, y: around[0].top });
  const sweep = (place) => {
    const bad = { outside: 0, over: 0, marks: 0 };
    let places = 0;
    for (const [w, h] of SIZES) {
      for (const card of [{ w: 220, h: 120 }, { w: 320, h: 230 }]) {
        for (const z of [1, 2, 4]) {
          for (const [up, right] of [[14, 14], [40, 80]]) {
            for (let x = 0; x <= w; x += 12) {
              for (let y = 0; y <= h; y += 12) {
                const glyph = { left: x - 14 * z, top: y - 14 * z, right: x + 14 * z, bottom: y + 14 * z };
                const marks = { ...glyph, top: y - up * z, bottom: y + up * z, right: x + right * z };
                const at = place([marks, glyph], card, { left: 0, top: 0, right: w, bottom: h });
                places += 1;
                if (!inside(at, card, w, h)) bad.outside += 1;
                // Off the glyph at any zoom in the windows the app has, and at the zoom of 1 in the one under them; off
                // every mark at the zoom of 1, but for the largest card in the smallest window, where it has no side.
                if ((h >= 700 || z === 1) && !clear(at, card, glyph)) bad.over += 1;
                if (z === 1 && (h >= 700 || card.h < 200) && !clear(at, card, marks)) bad.marks += 1;
              }
            }
          }
        }
      }
    }
    return { ...bad, places };
  };
  const swept = sweep(c.placeCard);
  check(`in ${swept.places} places of the moment in three windows the card is inside the window and off the moment`, swept.outside + swept.over + swept.marks === 0, JSON.stringify(swept));
  const naive = sweep(alwaysRight);
  for (const [name, ok, detail] of checks) console.log(`${ok ? "ok " : "NO "} ${name}${detail ? `  → ${detail}` : ""}`);
  console.log(`negative control, each field in turn taken off the card: ${missed.size === 0 ? "caught" : `NOT CAUGHT ${[...missed].join(", ")}`}`);
  console.log(`negative control, a card always on the right: ${naive.outside > 0 ? "caught" : "NOT CAUGHT"} (${naive.outside} of ${naive.places} outside the window)`);
  return checks.every(([, ok]) => ok) && missed.size === 0 && naive.outside > 0;
}

/** The card in the page, by its fields, or null. */
const READ = `(() => {
  const card = ${CARD};
  if (!card) return null;
  const text = (element) => element.textContent.replace(/\\s+/g, " ").trim();
  const field = (name) => { const found = card.querySelector('[data-field="' + name + '"]'); return found ? text(found) : null; };
  const mark = card.querySelector('[data-field="mark"]');
  const ink = mark && mark.width ? mark.getContext("2d").getImageData(0, 0, mark.width, mark.height).data.filter((v, i) => i % 4 === 3 && v > 128).length : 0;
  const box = card.getBoundingClientRect();
  return { id: card.dataset.card, ink, kind: field("kind"), when: field("when"), title: field("title"), direction: field("direction"), health: field("health"),
    signs: [...card.querySelectorAll('[data-field="sign"]')].map((dd) => [text(dd.previousElementSibling), text(dd)]), click: field("click"),
    box: { left: box.left, top: box.top, right: box.right, bottom: box.bottom } };
})()`;

export async function cardInChrome({ ui, page, harness, m, fixture }) {
  const s = await import("../src/lib/moviola/scene.ts");
  const t = await import("../src/lib/moviola/text.ts");
  const l = await import("../src/lib/moviola/lod.ts");
  const { syntheticTimeline } = await import("../harness/synthetic.ts");
  const errors = page.consoleErrors.length;
  const checks = [];
  const check = (name, ok, detail = "") => checks.push([name, ok, detail]);
  const send = (type, x, y, extra = {}) => page.send("Input.dispatchMouseEvent", { type, x, y, button: "none", buttons: 0, ...extra });
  const press = (type, x, y) => send(type, x, y, { button: "left", buttons: type === "mouseReleased" ? 0 : 1, clickCount: 1 });
  const read = () => page.evaluate(READ);
  /** The card once the page has had its turn: the pointer's event, the card in the DOM, a frame. */
  const settled = async () => (await page.evaluate(`new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(true))))`), read());
  const over = async (x, y) => (await send("mouseMoved", x, y), settled());
  let loads = 0;
  const fresh = async (route) => {
    loads += 1;
    await page.goto(`${harness}?load=card${loads}${route}`);
    await page.waitFor(`document.documentElement.dataset.settled === ${JSON.stringify(route)}`, 30_000);
    await page.waitFor(`Number(${CANVAS}?.dataset.frames) > 0 && ${CANVAS}.width === Math.round(${CANVAS}.clientWidth * devicePixelRatio)`, 10_000);
    await settled();
  };
  /** Where the canvas is in the window, its stage above the tape, and its camera. */
  const stand = async () => {
    const [left, top, view, camera] = await page.evaluate(`(() => { const c = ${CANVAS}; const r = c.getBoundingClientRect(); return [r.left, r.top, c.dataset.view, c.dataset.camera]; })()`);
    const [w, h] = view.split(" ").map(Number);
    const [cx, cy, z] = camera.split(" ").map(Number);
    return { left, top, view: { w, h }, cam: { cx, cy, z } };
  };
  /** A story on the stage at its size now: each moment's place in the window. */
  const story = async (timeline) => {
    const model = m.prepare(timeline, 0);
    const at = await stand();
    const lay = m.layout(model, at.view.w, at.view.h, null);
    const place = (i, now) => [now.left + s.toScreenX(now.cam, now.view, lay.x[i]), now.top + s.toScreenY(now.cam, now.view, lay.y[i])];
    return { model, lay, place, at };
  };

  // Every moment of every case, in both languages, in a window tall enough for thirty rings on one moment.
  await page.resize(1440, 1300);
  const wrong = [];
  let seen = 0;
  let control = null;
  let legendCaught = false;
  for (const language of ["it", "en"]) {
    const say = speaker(ui, language);
    for (const { name, timeline, cards, snapshots } of fixture.cases) {
      await fresh(`#/moviola/${name}?data=demo&lang=${language}`);
      const { model, place, at } = await story(timeline);
      const legend = legendWanted(cards).map((sign) => [sign.sign, sign.kind === "passed" ? say("moviola-legend-passed") : sign.kind === "unfinished" ? say("moviola-legend-unfinished")
        : sign.closed === null ? say("moviola-legend-found", { found: sign.found }) : say("moviola-legend-closed", { found: sign.found, closed: sign.closed })]);
      // The decisions still open at the end of the story: the last moment's notes say them, or say there are none; a moment
      // with no notes says neither.
      const notes = snapshots[model.nodes.at(-1).milestone.id] ?? null;
      const open = notes?.open_decisions ?? [];
      const decisions = !notes ? say("moviola-notes-none") : open.length === 0 ? say("moviola-at-decisions-none") : say("moviola-at-decisions-count", { n: open.length, first: open[0] });
      await page.waitFor(`document.querySelector(".at-date").dataset.decisions !== "loading"`, 5_000).catch(() => {});
      const told = await page.evaluate(`[...document.querySelectorAll(".at-kv dd")].at(-1).textContent.trim()`);
      if (!same(told, decisions)) wrong.push(`${language} ${name}: the open decisions say ${JSON.stringify(told)} for ${JSON.stringify(decisions)}`);
      const explained = await page.evaluate(LEGEND);
      if (!same(explained, legend)) wrong.push(`${language} ${name}: the legend says ${JSON.stringify(explained)} for ${JSON.stringify(legend)}`);
      if (legend.length === 4 && language === "en") {
        await page.evaluate(`document.querySelector(".stage-legend > span").remove(), true`);
        legendCaught = !same(await page.evaluate(LEGEND), legend);
      }
      // The page's own Intl, which the catalog's date is formatted with.
      const whens = await page.evaluate(`${JSON.stringify(model.nodes.map((n) => n.t))}.map((t) => new Intl.DateTimeFormat(${JSON.stringify(language)}, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }).format(new Date(t)))`);
      for (const [i, recorded] of cards.entries()) {
        const lane = model.lanes[model.nodes[i].lane];
        const main = lane.id === timeline.main_direction;
        const want = wanted(recorded, lane, timeline.main_direction);
        const words = {
          id: want.id, kind: say(t.KIND_ID[want.kind]), when: whens[i].replace(/\s+/g, " "), title: want.title,
          direction: `${main ? say("moviola-direction-main-title") : want.direction.name} · ${say(want.direction.status ? t.LANE_ID[want.direction.status] : "moviola-direction-undeclared")}`,
          health: want.health ? `${say(t.HEALTH_ID[want.health])} ${say("moviola-at-then")}` : say("moviola-not-declared"),
          signs: want.signs.map((sign) => [sign.sign, sign.kind === "passed" ? say("moviola-sign-passed") : sign.kind === "unfinished" ? say("moviola-sign-unfinished")
            : sign.closed === null ? say("moviola-sign-found", { found: sign.found }) : say("moviola-sign-closed", { found: sign.found, closed: sign.closed })]),
          click: say("moviola-card-open"),
        };
        const got = await over(...place(i, at));
        const differ = got ? Object.keys(words).filter((key) => !same(words[key], got[key])) : ["no card"];
        // An exploration's dashes leave the fewest pixels.
        // The directions beside the stage say the same of its state.
        const beside = await page.evaluate(`document.querySelector('[data-lane="${lane.id}"] .lane-toggle .pill')?.textContent ?? null`);
        if (!words.direction.endsWith(` · ${beside}`)) wrong.push(`${language} ${name}/${i}: the directions say «${beside}», the card «${words.direction}»`);
        if (got && got.ink < 8) wrong.push(`${language} ${name}/${i}: a mark of ${got.ink} pixels`);
        if (differ.length) wrong.push(`${language} ${name}/${i}: ${differ.map((key) => `${key} ${JSON.stringify(words[key])} ≠ ${JSON.stringify(got?.[key])}`).join(", ")}`);
        seen += 1;
        if (!control && got) {
          await page.evaluate(`${CARD}.querySelector('[data-field="health"]').remove(), true`);
          const less = await read();
          control = Object.keys(words).filter((key) => !same(words[key], less[key]));
          // A new card for the next moment: this one stays without the row.
          await over(40, 400);
        }
      }
    }
  }
  const caught = same(control, ["health"]);
  check(`the card in the page, on each moment of every case in Italian and English (${seen}): the prototype's fields in the catalog's words, its mark drawn`, wrong.length === 0, wrong.slice(0, 3).join("; "));

  // An aid of the pointer's alone: out of the tree, of the pointer's way, of the flow, with no movement.
  await page.resize(1440, 900);
  const library = fixture.cases.find((x) => x.name === "library");
  await fresh("#/moviola/library?data=demo&lang=xx");
  let on = await story(library.timeline);
  const flow = `JSON.stringify([...document.querySelectorAll("#root *")].filter((e) => !e.closest(".moment-card")).map((e) => { const r = e.getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; }).concat([[document.scrollingElement.scrollHeight, document.scrollingElement.scrollWidth]]))`;
  const flowBefore = await page.evaluate(flow);
  const focusBefore = await page.evaluate(`document.activeElement === document.body || document.activeElement.tagName`);
  const last = library.cards.length - 1;
  const pseudo = await over(...on.place(last, on.at));
  const state = await page.evaluate(`(() => {
    const card = ${CARD};
    const style = getComputedStyle(card);
    const r = card.getBoundingClientRect();
    const under = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    const outside = [];
    const walker = document.createTreeWalker(card, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      if (/\\p{L}/u.test(node.textContent) && !node.parentElement.closest("[data-raw]") && !node.textContent.includes("⟦")) outside.push(node.textContent.trim());
    }
    return { hidden: card.getAttribute("aria-hidden"), reached: card.contains(under), focusable: card.querySelectorAll("button, a, input, [tabindex]").length,
      moves: [style.transitionDuration, style.animationName].join(" "), markup: card.querySelectorAll("b, script, svg, img").length, outside };
  })()`);
  check("the card is out of the accessibility tree, of the pointer's way and of the page's flow, takes no focus and does not move",
    state.hidden === "true" && !state.reached && state.focusable === 0 && state.moves === "0s none" && (await page.evaluate(flow)) === flowBefore
      && (await page.evaluate(`document.activeElement === document.body || document.activeElement.tagName`)) === focusBefore, JSON.stringify(state));
  check("in the pseudo-locale it has no word from outside the catalog", pseudo !== null && pseudo.signs.length === 3 && state.outside.length === 0, JSON.stringify(state.outside));
  const dropped = await over(...on.place(6, on.at));
  check("markup in a title stays text", dropped?.title === library.cards[6].title && (await page.evaluate(`${CARD}.querySelectorAll("b").length`)) === 0, dropped?.title);

  // When it goes, and that it comes back at the next move over a moment.
  await fresh("#/moviola/library?data=demo&lang=en");
  on = await story(library.timeline);
  const first = async () => on.place(1, await stand());
  const wheel = (deltaX, deltaY) => async (x, y) => send("mouseWheel", x, y, { deltaX, deltaY });
  const key = (name) => async () => page.press(name);
  const ways = [
    ["a drag, over another moment too", async (x, y) => {
      await press("mousePressed", x, y);
      const pressed = await settled();
      await press("mouseMoved", x - 60, y);
      const [ox, oy] = on.place(3, await stand());
      await press("mouseMoved", ox, oy);
      const dragged = await settled();
      await press("mouseReleased", ox, oy);
      return pressed === null && dragged === null;
    }],
    ["the wheel zooming in", wheel(0, -300)],
    ["the wheel moving the view", wheel(120, 0)],
    ["the wheel zooming out", wheel(0, 100)],
    ["the key 0", key("0")],
    ["the key +", key("+")],
    ["the key −", key("-")],
    ["the pointer on the tape", async (x) => { const now = await stand(); await send("mouseMoved", x, now.top + now.view.h + 20); }],
    ["the pointer off the stage", async () => send("mouseMoved", 40, 400)],
    ["the pointer on no moment", async (x, y) => send("mouseMoved", x + 60, y + 30)],
    ["the moment's kind hidden by the filters", async () => page.evaluate(`document.querySelector('[data-kind="decision"] input').click(), true`)],
  ];
  const kept = [];
  for (const [name, act] of ways) {
    const [x, y] = await first();
    const before = await over(x, y);
    const during = await act(x, y);
    const gone = (await settled()) === null && during !== false;
    if (name.includes("filters")) await page.evaluate(`document.getElementById("moviola-clear").click(), true`);
    await settled();
    const back = await over(...(await first()).map((v) => v + 1));
    if (before === null || !gone || back === null) kept.push(`${name}: ${before ? "shown" : "NOT SHOWN"}, ${gone ? "gone" : "STILL THERE"}, ${back ? "back" : "NOT BACK"}`);
  }
  check(`it goes with ${ways.map(([name]) => name).join(", ")}, and comes back at the next move`, kept.length === 0, kept.join("; "));

  // Zoomed out: none on a group of several moments, the moment's own on one alone.
  await fresh("#/moviola/dense?data=demo&lang=en");
  const dense = await story(syntheticTimeline(10));
  const scene = s.buildScene(dense.model, dense.lay);
  await send("mouseWheel", dense.at.left + 300, dense.at.top + 200, { deltaX: 0, deltaY: 6000 });
  await page.waitFor(`${CANVAS}.dataset.groups !== ""`, 5_000).catch(() => {});
  const far = await stand();
  const groups = l.groupsAt(scene, dense.model, l.groupZoom(far.cam.z));
  const spot = (alone) => {
    for (let g = 0; g < groups.n; g++) {
      const x = s.toScreenX(far.cam, far.view, (groups.x0[g] + groups.x1[g]) / 2);
      const y = s.toScreenY(far.cam, far.view, groups.y[g]);
      if ((l.size(groups, g) === 1) !== alone || x < 60 || x > far.view.w - 60 || y < 40 || y > far.view.h - 20) continue;
      if (Array.from({ length: groups.n }, (_, o) => o).some((o) => o !== g && Math.abs(groups.y[o] - groups.y[g]) < 1 && Math.abs(s.toScreenX(far.cam, far.view, groups.x0[o]) - x) < 14)) continue;
      return [far.left + x, far.top + y, dense.model.nodes[scene.node[groups.members[groups.start[g]]]].milestone.id];
    }
    return null;
  };
  const [several, one] = [spot(false), spot(true)];
  const onSeveral = several ? await over(several[0], several[1]) : "no such group";
  const ringed = await page.evaluate(`${CANVAS}.classList.contains("on-node")`);
  const onOne = one ? await over(one[0], one[1]) : null;
  check("zoomed out, a group of several moments has no card and a moment alone has its own", onSeveral === null && ringed && one !== null && onOne?.id === one[2],
    `${JSON.stringify(several)} ${onSeveral === null ? "none" : "a card"}; ${JSON.stringify(one)} ${onOne?.id ?? "none"}`);

  // Near each edge and corner of the stage, at three sizes of the window.
  const badly = [];
  let nearest = 0;
  for (const [w, h] of SIZES) {
    await page.resize(w, h);
    await fresh("#/moviola/dense?data=demo&lang=en");
    const here = await story(syntheticTimeline(10));
    for (const vertical of ["top", "middle", "bottom"]) {
      // The stage's own edge as near the window's as the page scrolls it.
      await page.evaluate(`${CANVAS}.scrollIntoView({ block: ${JSON.stringify({ top: "start", middle: "center", bottom: "end" }[vertical])} }), true`);
      let now = await stand();
      if (now.cam.z < 2) await send("mouseWheel", now.left + now.view.w / 2, now.top + now.view.h / 2, { deltaX: 0, deltaY: -600 });
      await settled();
      for (const side of ["left", "middle", "right"]) {
        if (vertical === "middle" && side === "middle") continue;
        now = await stand();
        const goal = [{ left: 16, middle: now.view.w / 2, right: now.view.w - 16 }[side], { top: 38, middle: now.view.h / 2, bottom: now.view.h - 16 }[vertical]];
        // The moment the shortest drag brings there, among those the stage's bounds let it reach.
        const reach = here.model.nodes.map((n) => {
          const cx = here.lay.x[n.index] - (goal[0] - now.view.w / 2) / now.cam.z;
          const cy = here.lay.y[n.index] - (goal[1] - now.view.h / 2) / now.cam.z;
          const [hw, hh] = [now.view.w / 2 / now.cam.z, now.view.h / 2 / now.cam.z];
          const free = cx >= hw && cx <= here.lay.width - hw && cy >= hh && cy <= here.lay.height - hh;
          return { index: n.index, dx: (now.cam.cx - cx) * now.cam.z, dy: (now.cam.cy - cy) * now.cam.z, free };
        }).filter((n) => n.free).sort((a, b) => Math.hypot(a.dx, a.dy) - Math.hypot(b.dx, b.dy))[0];
        if (!reach) { badly.push(`${w}x${h} ${vertical} ${side}: no moment can go there`); continue; }
        const [gx, gy] = [now.left + now.view.w / 2, now.top + now.view.h / 2];
        await press("mousePressed", gx, gy);
        await press("mouseMoved", gx + reach.dx / 2, gy + reach.dy / 2);
        await press("mouseMoved", gx + reach.dx, gy + reach.dy);
        await press("mouseReleased", gx + reach.dx, gy + reach.dy);
        await settled();
        now = await stand();
        const [x, y] = here.place(reach.index, now);
        const card = await over(x, y);
        // The moment's marks, from the model and the prototype's measures: the halo, the rings, the badges.
        const node = here.model.nodes[reach.index];
        const z = now.cam.z;
        const rings = node.rings.map((_, i) => m.ringOffset(i));
        const wide = node.badges.reduce((sum, b) => sum + 7 + b.length * 6.2 + 2, 8);
        const marks = { left: x - 13 * z, right: x + Math.max(13, node.badges.length ? wide : 0) * z,
          top: y - Math.max(13, node.badges.length ? 21 : 0, ...rings.map((r) => 4.4 - r)) * z, bottom: y + Math.max(13, ...rings.map((r) => r + 4.4)) * z };
        const at = `${w}x${h} ${vertical} ${side}, zoom ${z}`;
        nearest += 1;
        if (!card || card.id !== node.milestone.id) { badly.push(`${at}: ${card ? "another moment's card" : "no card"}`); continue; }
        const b = card.box;
        if (Math.hypot(x - now.left - goal[0], y - now.top - goal[1]) > 3) badly.push(`${at}: the moment is not there`);
        if (b.left < 0 || b.top < 0 || b.right > w || b.bottom > h) badly.push(`${at}: outside the window ${JSON.stringify(b)}`);
        if (b.left < marks.right && b.right > marks.left && b.top < marks.bottom && b.bottom > marks.top) badly.push(`${at}: over the marks ${JSON.stringify([b, marks])}`);
      }
    }
  }
  check(`near each edge and corner of the stage at ${SIZES.map((size) => size.join("x")).join(", ")}: inside the window, off the moment's marks`, badly.length === 0 && nearest === 24, badly.slice(0, 4).join("; "));

  // The page scrolling under it, at the size where it does.
  await fresh("#/moviola/library?data=demo&lang=en");
  await page.evaluate(`${CANVAS}.scrollIntoView({ block: "center" }), true`);
  await settled();
  on = await story(library.timeline);
  const still = await over(...on.place(1, await stand()));
  const moved = await page.evaluate(`(() => { for (let e = ${CANVAS}.parentElement; e; e = e.parentElement) if (e.scrollTop > 0) { e.scrollTop -= 40; return true; } return false; })()`);
  check("it goes when the page scrolls under it", still !== null && moved && (await settled()) === null, `${still ? "shown" : "NOT SHOWN"}, ${moved ? "scrolled" : "NOT SCROLLED"}`);

  // Under the guided demo's bar, whose shell holds what is fixed in it: the card beside the pointer, in the shell's box.
  // The sample's story is the demo's own: the pointer looks for a moment along the stage.
  await page.resize(1024, 700);
  await fresh("#/moviola/open-day?data=demo&tour=moviola&lang=en");
  await page.evaluate(`${CANVAS}.scrollIntoView({ block: "center" }), true`);
  await settled();
  const demo = await stand();
  let inDemo = null;
  for (let y = demo.top + 50; !inDemo && y < demo.top + demo.view.h; y += 16) {
    for (let x = demo.left + 160; !inDemo && x < demo.left + demo.view.w; x += 16) {
      await send("mouseMoved", x, y);
      if (await page.evaluate(`${CARD} !== null`)) inDemo = { x, y, ...(await settled()).box };
    }
  }
  const shell = await page.evaluate(`(() => { const r = document.querySelector(".shell").getBoundingClientRect(); return [r.top, r.bottom]; })()`);
  const beside = inDemo && Math.min(Math.abs(inDemo.left - inDemo.x), Math.abs(inDemo.right - inDemo.x));
  check("under the guided demo's bar, beside the pointer and in the app's part of the window", inDemo !== null && shell[0] > 20 && beside > 0 && beside < 130
    && Math.abs((inDemo.top + inDemo.bottom) / 2 - inDemo.y) < 30 && inDemo.top >= shell[0] && inDemo.bottom <= shell[1], `${JSON.stringify(inDemo)}, the shell from ${shell[0]} to ${shell[1]}`);

  // «Click to open it»: at the centre of the last moment, where the playhead stands when a story opens; and on the rim
  // of a glyph the zoom draws larger than the reach of the pointer.
  await page.resize(1440, 900);
  await fresh("#/moviola/library?data=demo&lang=en");
  on = await story(library.timeline);
  const status = () => page.evaluate(`document.getElementById("moviola-status").dataset.selected`);
  const [lx, ly] = on.place(last, on.at);
  const offered = await over(lx, ly);
  await press("mousePressed", lx, ly);
  await press("mouseReleased", lx, ly);
  await settled();
  const opened = await status();
  const after = await over(...on.place(last, await stand()).map((v) => v + 1));
  check("a click opens the moment under the playhead, as its card says; the card of a moment already open does not offer it",
    offered?.click !== null && opened === library.cards[last].id && after !== null && after.click === null, `opened «${opened}», then «${after?.click}»`);
  for (let i = 0; i < 4; i++) await send("mouseWheel", ...on.place(0, await stand()), { deltaX: 0, deltaY: -500 });
  await settled();
  const near = await stand();
  const [nx, ny] = on.place(0, near);
  const rim = await over(nx - 6 * near.cam.z, ny);
  check("zoomed in, the pointer on the rim of a glyph is on its moment", near.cam.z > 3 && rim?.id === library.cards[0].id, `zoom ${near.cam.z}, ${6 * near.cam.z} px from the centre: ${rim?.id ?? "no card"}`);

  // The frames of the stage while the pointer crosses every moment, one move a frame.
  await fresh("#/moviola/library?data=demo&lang=en");
  on = await story(library.timeline);
  const frames = () => page.evaluate(`Number(${CANVAS}.dataset.frames)`);
  await over(on.at.left + 60, on.at.top + on.at.view.h - 10);
  const crossed = { comes: 0, within: 0, leaves: 0, writes: 0 };
  for (let i = 0; i < library.cards.length; i++) {
    const [x, y] = on.place(i, on.at);
    const counts = [await frames()];
    await over(x - 6, y);
    counts.push(await frames());
    await page.evaluate(`(window.cardWrites = 0, window.cardSeen = new MutationObserver((list) => (window.cardWrites += list.length)), window.cardSeen.observe(${CARD}, { attributes: true, childList: true, characterData: true, subtree: true }), true)`);
    for (const dx of [-3, 0, 3, 6]) await over(x + dx, y + 1);
    crossed.writes += await page.evaluate(`(window.cardSeen.disconnect(), window.cardWrites)`);
    counts.push(await frames());
    await over(x + 30, y + 30);
    counts.push(await frames());
    crossed.comes += counts[1] - counts[0];
    crossed.within += counts[2] - counts[1];
    crossed.leaves += counts[3] - counts[2];
  }
  const n = library.cards.length;
  check(`crossing ${n} moments draws the stage once as the pointer comes over each and once as it leaves; a move within one draws nothing and writes nothing`,
    crossed.comes === n && crossed.leaves === n && crossed.within === 0 && crossed.writes === 0, JSON.stringify(crossed));

  for (const [name, ok, detail] of checks) console.log(`${ok ? "ok " : "NO "} ${name}${detail ? `  → ${detail}` : ""}`);
  console.log(`negative control, the card without its health: ${caught ? "caught" : "NOT CAUGHT"} (${JSON.stringify(control)})`);
  console.log(`negative control, the legend without its first sign: ${legendCaught ? "caught" : "NOT CAUGHT"}`);
  const newErrors = page.consoleErrors.slice(errors);
  console.log(`errors in the console: ${newErrors.length}`);
  for (const error of [...new Set(newErrors)].slice(0, 10)) console.log(`  ${error}`);
  return checks.every(([, ok]) => ok) && caught && legendCaught && newErrors.length === 0;
}

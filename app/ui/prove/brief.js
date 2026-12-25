// The brief (#476): what the queue shows of the core's brief, read on the page against harness/brief.json. The order
// is the fixture's, group by group, as no field sorts it; the due marks and the measures are the core's; each
// warning of the controller shows its own cause (#439/D16); a section this version does not read is not drawn (#824); every
// block says its state; `data-brief` marks the first brief on screen; Retry reads again; hostile text stays text.
// Two phases (#450): the queue shows while the sections of this machine are still out, and says so; a second phase
// that fails leaves the queue; when it comes, its blocks are below the queue, and the queue and the focus stay put.
// A measure is in plain words on the row (#949), and the rest of it reaches whoever asks: on hover, as the description
// of its button, and under the row with a press, from the keyboard too. The strip beside it draws the chain alone, a frame
// a task, the first apart (#932).
// What a check could not look at (#932): each cause in the catalog's words, in the block of what is off the tracker, with
// what the source said as text of others, no colour of an alarm and nothing to answer; nothing of it with every check run,
// where no block means nothing found. Its Retry (#952), one for the block and none where only the limits did not read:
// reached with Tab, it asks the core for the second phase alone; until the answer the queue, the block and the focus
// stay where they are; once the check ran the notice goes, and the focus with it to a heading; a check that still does
// not run leaves the button where it was, and says it was tried. Today's dailies held by the ones before show with the
// controller's warnings.
// The negative controls: the same fixture sorted by number, as a view that orders would show it; the prototype's
// stopped line with its one cause; a page that draws the blocks it does not read; the control
// page, which has no brief at all; a view that waits for the second phase to draw anything, and loses everything when
// it fails, as the brief in one read; a queue that moved and lost the focus; the command line's short words on the rows;
// a measure whose explanation is on hover only, as it was before #949; the strip that also counted what the answer
// unblocks; for what a check could not look at, the page without its lines, as a view that drops them, and a brief
// with one read as a brief in order; and for its Retry, the blocks taken away while they are read again, as the brief
// did before #952, and a check that still does not run taken for one that ran.
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { format, messages, speaker } from "./messages.js";
import { focused, named } from "./roles.js";
import { open, show } from "./views.js";

/** The page as the checks read it: each row with its list and place, each group, each warning, the marker. */
const READ = `(() => {
  const text = (node) => (node?.textContent ?? "").replace(/\\s+/g, " ").trim();
  const probe = document.body.appendChild(document.createElement("i"));
  probe.style.color = "var(--negative)";
  const negative = getComputedStyle(probe).color;
  probe.remove();
  const rows = [...document.querySelectorAll("li[data-section]")].map((row) => ({
    section: row.dataset.section,
    number: Number(row.dataset.number),
    rank: Number(row.dataset.rank),
    text: text(row),
    measure: row.querySelector(".qrow-measure") ? text(row.querySelector(".qrow-measure > .faint")) : null,
    why: row.querySelector(".qrow-measure")?.title ?? null,
    strip: [...row.querySelectorAll(".frames i")].map((frame) => frame.matches(".self")),
    beyond: text(row.querySelector(".frames .more")),
  }));
  const groups = [...document.querySelectorAll("section.qgroup")].map((group) => ({
    heading: text(group.querySelector("h2")),
    rows: [...group.querySelectorAll("li[data-section]")].map((row) => Number(row.dataset.number)),
    skeleton: group.querySelector(".skeleton") !== null,
    text: text(group),
  }));
  return {
    marker: document.querySelector("[data-brief]")?.dataset.brief ?? null,
    machine: document.querySelector("[data-machine]")?.dataset.machine ?? null,
    rows,
    groups,
    alerts: [...document.querySelectorAll(".alert")].map(text),
    held: [...document.querySelectorAll("[data-held]")].map((alert) => ({ name: alert.dataset.held, text: text(alert), links: [...alert.querySelectorAll("a")].map((link) => link.getAttribute("href")) })),
    unchecked: [...document.querySelectorAll("[data-unchecked]")].map((line) => ({
      cause: line.dataset.unchecked,
      said: text(line.querySelector("p")),
      where: [...line.querySelectorAll("[data-where]")].map((names) => [names.dataset.where, [...names.querySelectorAll("[data-raw]")].map(text)]),
      todo: [...line.querySelectorAll("[data-why]")].map((said) => [said.dataset.why, text(said)]),
      links: [...line.querySelectorAll("a")].map((link) => [text(link), link.getAttribute("href")]),
      plain: [...line.querySelectorAll("[data-raw]")].filter((node) => !node.closest("details, [data-where]")).map(text),
      details: [...line.querySelectorAll("details")].map((detail) => [text(detail.querySelector("summary")), detail.open, [...detail.querySelectorAll("p")].map((place) => [...place.querySelectorAll("[data-raw]")].map(text))]),
      block: text(line.closest("section.qgroup")?.querySelector("h2")),
      tag: text(line.closest("section.qgroup")?.querySelector(".qgroup-head .pill")),
      loud: line.closest("[role=alert], [role=status], dialog") !== null || line.querySelector(".alert-icon, .warning, button") !== null || [...line.querySelectorAll("*"), line].some((node) => getComputedStyle(node).color === negative),
    })),
    raw: [...document.querySelectorAll("[data-raw]")].map(text),
    status: text(document.querySelector("[role=status]")),
    alert: text(document.querySelector("[role=alert]")),
    retry: [...document.querySelectorAll("button")].map(text),
    retries: document.querySelectorAll("[data-retry]").length,
    pwned: window.__pwned ?? null,
    markup: document.querySelectorAll("#root img, #root script, #root svg, #root iframe").length,
    all: document.getElementById("root")?.innerText ?? "",
  };
})()`;

/** The heading of each block the core may not read, by its name in `not_ported`. */
function blockHeadings(ui, language) {
  const words = messages(ui, language);
  return { controller: words["brief-controller"], dossier: words["brief-dossiers"], outside_tracker: words["brief-forgotten"] };
}

/** The day of the app's due marks, as lib/brief.ts writes it. */
function day(value, language) {
  const [year, month, date] = value.split("-").map(Number);
  return new Intl.DateTimeFormat(language, { day: "numeric", month: "short", timeZone: "UTC" }).format(new Date(Date.UTC(year, month - 1, date, 12)));
}

function numbers(tasks) {
  return tasks.map((task) => task.number);
}

/** The core's lists, back from the rows' places, and each group in order: the fixture's, untouched. */
function order(page, brief) {
  const problems = [];
  for (const section of ["waiting_on_owner", "ready", "in_progress"]) {
    const placed = page.rows.filter((row) => row.section === section).sort((a, b) => a.rank - b.rank).map((row) => row.number);
    if (JSON.stringify(placed) !== JSON.stringify(numbers(brief[section]))) problems.push(`${section}: ${placed} for ${numbers(brief[section])}`);
  }
  const session = new Set(numbers(brief.session));
  const expected = [
    numbers(brief.waiting_on_owner).filter((number) => !session.has(number)),
    numbers(brief.session),
    numbers(brief.ready),
    numbers(brief.in_progress),
  ].filter((list) => list.length > 0);
  const shown = page.groups.map((group) => group.rows).filter((list) => list.length > 0);
  if (JSON.stringify(shown) !== JSON.stringify(expected)) problems.push(`groups ${JSON.stringify(shown)} for ${JSON.stringify(expected)}`);
  return problems;
}

/** What each row says of its measure, and the rest of it for whoever asks (#949): `[number, text, why]`. */
function measured(rows, wanted) {
  return wanted.flatMap(([number, text, why]) => [
    ...(rows[number]?.measure === text ? [] : [`#${number} says "${rows[number]?.measure}" for "${text}"`]),
    ...(rows[number]?.why === why ? [] : [`#${number} explains "${rows[number]?.why}" for "${why}"`]),
  ]);
}

/**
 * The rest of a row's measure without a mouse (#949): Tab from the task's title reaches the measure, a button named by
 * what the row says and described by the rest, with its ring; Enter shows the rest under the row, and takes it away.
 */
async function byKeys(page, number, text, why) {
  const row = `li[data-number="${number}"]`;
  const shown = () => page.evaluate(`document.querySelector('${row} .qrow-why')?.textContent ?? null`);
  await page.evaluate(`document.querySelector('${row} a.qrow-title')?.focus()`);
  await page.press("Tab");
  const stop = await focused(page);
  const ring = await page.evaluate(`(() => { const style = getComputedStyle(document.activeElement); return style.outlineStyle !== "none" && parseFloat(style.outlineWidth) >= 1; })()`);
  const before = await shown();
  await page.press("Enter");
  const open = { text: await shown(), expanded: (await focused(page))?.expanded };
  await page.press("Enter");
  const after = await shown();
  return [
    ...(stop?.role === "button" && stop.name === text ? [] : [`Tab from the title reaches ${named(stop)}`]),
    ...(stop?.description === why ? [] : [`described by "${stop?.description}"`]),
    ...(ring ? [] : ["no ring"]),
    ...(before === null && open.text === why && open.expanded === true && after === null ? [] : [`Enter shows "${open.text}", expanded ${open.expanded}, then "${after}"`]),
  ];
}

/** The strip of each task (#932): as many frames as its chain, eight at most and how many more, the first one alone apart;
 * none in a cycle and where nothing waits. */
function chains(rows, tasks) {
  return tasks.flatMap((task) => {
    const row = rows.find((entry) => entry.number === task.number);
    const drawn = task.cycle || (task.unblocks_total ?? task.unblocks ?? 0) === 0 ? 0 : task.chain;
    const wanted = Array.from({ length: Math.min(drawn, 8) }, (_, index) => index === 0);
    const beyond = drawn > 8 ? `+${drawn - 8}` : "";
    return JSON.stringify(row?.strip) === JSON.stringify(wanted) && row?.beyond === beyond ? [] : [`#${task.number}: ${JSON.stringify(row?.strip)}${row?.beyond} for a chain of ${task.chain}`];
  });
}

/** A language's one-line messages by id, and `say` for the ones with variables. */
const spokenBy = (ui, language) => ({ ...messages(ui, language), say: speaker(ui, language) });

/** What a check could not look at (#932): a line for each entry of `wanted` and no other, in the block of what is off the
 * tracker, its cause in the catalog's words, and nothing of an alarm. Under it, once for each reason the core gives (#954),
 * the projects it holds for and what to do; a reason the core does not know has its projects alone. What the source said is
 * in one closed detail, as text of others, but for the limits, whose sentence sends the reader to it. */
function notLooked(page, wanted, words, headings) {
  return [
    ...(JSON.stringify(page.unchecked.map((line) => line.cause)) === JSON.stringify(wanted.map((entry) => entry.cause)) ? [] : [`lines ${JSON.stringify(page.unchecked.map((line) => line.cause))} for ${JSON.stringify(wanted.map((entry) => entry.cause))}`]),
    ...wanted.flatMap((entry) => {
      const line = page.unchecked.find((found) => found.cause === entry.cause);
      const said = words[`brief-unchecked-${entry.cause.replaceAll("_", "-")}`];
      const whys = [...new Set(entry.places.map((place) => place.why))];
      const names = (why) => entry.places.filter((place) => place.why === why && place.project).map((place) => place.project);
      const told = entry.places.filter((place) => place.reason);
      const limits = entry.cause === "thresholds";
      return [
        ...(said && line?.said === said ? [] : [`${entry.cause}: "${line?.said}"`]),
        ...equal(line?.where, whys.filter((why) => names(why).length > 0).map((why) => [why ?? "", names(why)]), `${entry.cause}: the projects`),
        ...equal(line?.todo, whys.filter(Boolean).map((why) => [why, words.say(`brief-unchecked-git-${why.replaceAll("_", "-")}`, { n: names(why).length })]), `${entry.cause}: what to do`),
        ...equal(line?.links, whys.includes("program_unconfirmed") ? [[words["brief-unchecked-git-programs"], "#/settings/programs"]] : [], `${entry.cause}: where to do it`),
        ...equal(line?.plain, limits ? told.map((place) => place.reason) : [], `${entry.cause}: the source's words in sight`),
        ...equal(line?.details, limits || told.length === 0 ? [] : [[words["brief-unchecked-details"], false, told.map((place) => [place.project, place.reason].filter(Boolean))]], `${entry.cause}: the source's words, closed`),
        ...(line?.block === headings.outside_tracker ? [] : [`${entry.cause}: in the block «${line?.block}»`]),
        ...(line?.tag === (wanted.some(({ cause }) => cause !== "thresholds") ? words["brief-unchecked-tag"] : "") ? [] : [`${entry.cause}: the block's tag is «${line?.tag}»`]),
        ...(line?.loud === false ? [] : [`${entry.cause}: looks like an alarm`]),
      ];
    }),
    // One Retry for the block (#952), and none for the limits alone, which only the file's owner can correct.
    ...(page.retries === (wanted.some(({ cause }) => cause !== "thresholds") ? 1 : 0) ? [] : [`${page.retries} buttons to try again`]),
  ];
}

/** A brief whose checks all ran (#932) says nothing of them; with nothing found, there is no block at all. */
function allLooked(page, brief, headings) {
  const drawn = page.groups.some((group) => group.heading === headings.outside_tracker);
  return [
    ...page.unchecked.map((line) => `says of ${line.cause}`),
    ...(page.retries === 0 ? [] : ["offers to try again"]),
    ...(drawn === Object.keys(brief.outside_tracker).length > 0 ? [] : [`the block off the tracker is ${drawn ? "" : "not "}drawn`]),
  ];
}

/** Today's dailies held by the ones before (#932): each with its name, since when, what to do and where. */
function heldBack(page, brief, say, language) {
  const wanted = brief.controller?.held_by_previous ?? [];
  return [
    ...(page.held.length === wanted.length && wanted.length > 0 ? [] : [`${page.held.length} lines for ${wanted.length}`]),
    ...wanted.flatMap((held) => {
      const line = page.held.find((found) => found.name === held.name);
      const at = Date.parse(held.open_since);
      const when = Number.isNaN(at) ? "" : new Intl.DateTimeFormat(language, { dateStyle: "medium", timeStyle: "short" }).format(at);
      const parts = [say("brief-controller-held"), held.name, say("brief-controller-held-next", { dated: when ? "yes" : "no", when })].map((part) => part.replace(/\s+/g, " ").trim());
      return [
        ...parts.filter((part) => !line?.text.includes(part)).map((part) => `${held.name.slice(0, 30)} lacks "${part.slice(0, 60)}"`),
        ...(line?.links.includes("#/settings/dailies") ? [] : ["no way to the settings of the dailies"]),
      ];
    }),
  ];
}

/** Every warning of the controller shows the cause the fixture gives it, in its own line. */
function causes(page, brief) {
  const controller = brief.controller;
  const reasons = [controller?.budget?.reason, ...(controller?.to_open ?? []).map((x) => x.reason), ...(controller?.to_resume ?? []).map((x) => x.reason)];
  return reasons.filter(Boolean).filter((reason) => !page.alerts.some((alert) => alert.includes(reason))).map((reason) => `no line with its cause: ${reason.slice(0, 50)}`);
}

/** No block for a section the fixture names as not read: the app shows what it has, not what it lacks (#824). */
function unported(page, brief, headings) {
  const drawn = page.groups.map((group) => group.heading);
  return brief.not_ported.filter((section) => drawn.includes(headings[section])).map((section) => `${section}: drawn, but it is not read`);
}

/** Every task of the core's three lists has its row: the queue is on screen. */
function queued(page, brief) {
  const wanted = brief.waiting_on_owner.length + brief.ready.length + brief.in_progress.length;
  return page.rows.length === wanted ? [] : [`${page.rows.length} rows of ${wanted}`];
}

/** The second phase still out (#450): the queue drawn and marked, and the line that says what is being checked. */
function checking(page, brief, words, headings) {
  return [
    ...(page.marker === "ready" ? [] : [`marker ${page.marker}`]),
    ...(page.machine === "checking" ? [] : [`second phase ${page.machine}`]),
    ...queued(page, brief),
    ...(page.all.includes(words["brief-checking"]) ? [] : ["no line says what is being checked"]),
    ...[headings.dossier, headings.outside_tracker].filter((heading) => page.groups.some((group) => group.heading === heading)).map((heading) => `${heading}: drawn before its answer`),
  ];
}

/** The second phase failed (#450): the queue stays, and the failure is said with its reason as text, with Retry. */
function failedSecond(page, brief, words, reason) {
  return [
    ...(page.machine === "failed" ? [] : [`second phase ${page.machine}`]),
    ...queued(page, brief),
    ...(page.all.includes(words["brief-checking-failed"]) && page.raw.includes(reason) ? [] : ["the failure is not said with its reason"]),
    ...(page.retry.includes(words["error-retry"]) ? [] : ["no Retry"]),
  ];
}

/**
 * The second phase arrived (#450): its blocks are drawn, and the queue's rows and the focus are where they were. Each
 * side is the page as `MOMENT` reads it.
 */
function steady(before, after, headings) {
  const problems = [];
  if (before.rows.length === 0) problems.push("no queue before the second phase");
  if (before.focus === null) problems.push("no row held the focus before the second phase");
  if (after.focus !== before.focus) problems.push(`the focus moved from #${before.focus} to ${after.focus === null ? "nothing" : `#${after.focus}`}`);
  const moved = before.rows.filter((row, index) => after.rows[index]?.number !== row.number || Math.abs(after.rows[index].top - row.top) > 0.5);
  if (moved.length > 0) problems.push(`${moved.length} rows moved, the first #${moved[0].number}`);
  if (after.machine !== "ready") problems.push(`second phase ${after.machine}`);
  for (const heading of [headings.dossier, headings.outside_tracker]) {
    if (!after.headings.includes(heading)) problems.push(`${heading}: not drawn`);
  }
  return problems;
}

/** The queue's rows with where they stand, the row whose title holds the focus, the headings, the second phase. */
const MOMENT = `(() => ({
  rows: [...document.querySelectorAll("li[data-section]")].map((row) => ({ number: Number(row.dataset.number), top: row.getBoundingClientRect().top })),
  focus: document.activeElement?.closest("li[data-section]") ? Number(document.activeElement.closest("li[data-section]").dataset.number) : null,
  headings: [...document.querySelectorAll("section.qgroup h2")].map((heading) => heading.textContent.trim()),
  machine: document.querySelector("[data-machine]")?.dataset.machine ?? null,
}))()`;

/** Focuses the first waiting task's title, reads the page, answers the second phase, and reads the page once it is in. */
async function arrival(page) {
  await page.evaluate(`document.querySelector("li[data-section] a.qrow-title")?.focus()`);
  const before = await page.evaluate(MOMENT);
  const after = await page.evaluate(`new Promise((resolve) => {
    window.harnessRelease?.();
    const started = Date.now();
    const wait = () => {
      const marker = document.querySelector("[data-machine]")?.dataset.machine;
      if (marker !== "checking" || Date.now() - started > 2000) {
        requestAnimationFrame(() => resolve(${MOMENT}));
      } else {
        setTimeout(wait, 10);
      }
    };
    wait();
  })`);
  return { before, after };
}

/** The page as a Retry finds it, leaves it and gets its answer (#952): the queue, the button, where the focus is and its
 * ring, what was not looked at, and what the core was asked for. */
const RETRY = `(() => {
  const text = (node) => (node?.textContent ?? "").replace(/\\s+/g, " ").trim();
  const active = document.activeElement;
  const style = getComputedStyle(active);
  return {
    ...${MOMENT},
    buttons: [...document.querySelectorAll("[data-retry]")].map((button) => [text(button), button.getAttribute("aria-disabled") === "true"]),
    on: active.matches("[data-retry]") ? "retry" : active.id || active.tagName,
    ring: style.outlineStyle !== "none" && parseFloat(style.outlineWidth) >= 1,
    causes: [...document.querySelectorAll("[data-unchecked]")].map((line) => line.dataset.unchecked),
    tried: text(document.querySelector("[data-tried]")),
    asked: (window.harnessOuter ?? []).filter((call) => call === "load" || call === "loadMachine"),
  };
})()`;

/** The blocks of the second phase taken away while they are read again, as the brief did before #952. */
const TAKEN_AWAY = `new Promise((resolve) => {
  const block = document.querySelector("[data-retry]").closest("section.qgroup");
  for (const section of [block.previousElementSibling, block]) section.style.display = "none";
  requestAnimationFrame(() => requestAnimationFrame(() => resolve(true)));
})`;

/** A Retry with the keyboard alone: Tab from the screen's title to the button and Enter; the page before it, while the
 * harness holds the answer, and once it is in. `meanwhile` changes the page while it waits, for the control. */
async function retried(page, route, meanwhile = null) {
  await show(page, route);
  await page.evaluate(`(() => { window.harnessOuter.length = 0; document.querySelector("h1").focus(); })()`);
  let before = await page.evaluate(RETRY);
  for (let tabs = 0; before.on !== "retry" && tabs < 80; tabs++) {
    await page.press("Tab");
    before = await page.evaluate(RETRY);
  }
  const until = (expression) => page.waitFor(expression, 2000).catch(() => {});
  await page.press("Enter");
  await until(`document.querySelector("[data-machine]")?.dataset.machine === "checking"`);
  if (meanwhile) await page.evaluate(meanwhile);
  const during = await page.evaluate(RETRY);
  // A second press while it waits asks nothing more.
  await page.press("Enter");
  await page.evaluate(`window.harnessRelease?.()`);
  await until(`document.querySelector("[data-machine]")?.dataset.machine !== "checking"`);
  return { before, during, after: await page.evaluate(RETRY) };
}

const equal = (a, b, name) => (JSON.stringify(a) === JSON.stringify(b) ? [] : [`${name}: ${JSON.stringify(a)} for ${JSON.stringify(b)}`]);

/** While the second phase is read again, the queue and the focus are where they were, and the button says it waits. */
function stays({ before, during }, words) {
  const moved = before.rows.filter((row, index) => during.rows[index]?.number !== row.number || Math.abs(during.rows[index].top - row.top) > 0.5);
  return [
    ...(before.rows.length > 0 ? [] : ["no queue"]),
    ...equal([before.on, before.ring], ["retry", true], "Tab reaches the button, with its ring"),
    ...(moved.length === 0 ? [] : [`${moved.length} rows moved`]),
    ...equal(during.on, "retry", "the focus"),
    ...equal(during.buttons, [[words["brief-unchecked-again"], true]], "the button"),
    ...equal([during.causes, during.tried], [before.causes, ""], "what was not looked at, and nothing said yet of the new read"),
  ];
}

/** The check ran: nothing says it was skipped, no button is left, the focus is on `landed`, and the core was asked for
 * the second phase alone, once. */
function cleared({ after }, landed) {
  return [
    ...equal([after.causes, after.buttons, after.tried], [[], [], ""], "what is left of the notice"),
    ...equal(after.on, landed, "the focus"),
    ...equal(after.asked, ["loadMachine"], "asked of the core"),
  ];
}

/** It did not run again: the same button with the focus, and a line says it was tried. */
function stillThere({ after }, words, causes) {
  const said = words["brief-unchecked-still"].split("{")[0];
  return [
    ...equal([after.on, after.buttons, after.causes], ["retry", [[words["error-retry"], false]], causes], "the button"),
    ...(after.tried.startsWith(said) ? [] : [`it does not say it was tried: "${after.tried}"`]),
  ];
}

export const brief = {
  browser: true,
  async run({ ui, page, harness }) {
    const fixtures = JSON.parse(readFileSync(join(ui, "harness/brief.json"), "utf8"));
    const errors = page.consoleErrors.length;
    await page.send("Accessibility.enable");
    const results = [];
    const check = (name, problems) => results.push([name, problems]);
    const read = async (route) => {
      await show(page, route);
      return page.evaluate(READ);
    };
    await open(page, harness, "#/brief?data=demo&lang=en");

    // The order: the fixtures' lists are in an order no field gives (the worst case puts 2147483647 second).
    for (const data of ["demo", "worst", "one"]) {
      check(`${data}: the core's order, group by group`, order(await read(`#/brief?data=${data}&lang=en`), fixtures[data]));
    }

    // The due marks and the measures, as the core gave them, in both languages.
    let shortWords = [];
    let hoverOnly = [];
    for (const language of ["en", "it"]) {
      const words = messages(ui, language);
      const say = speaker(ui, language);
      const seen = Object.fromEntries((await read(`#/brief?data=demo&lang=${language}`)).rows.map((row) => [row.number, row]));
      const rows = Object.fromEntries(Object.entries(seen).map(([number, row]) => [number, row.text]));
      const wanted = [
        [101, format(words["queue-due"], { day: day("2026-11-13", language) })],
        [102, format(words["queue-overdue"], { day: day("2026-11-09", language) })],
        [121, format(words["queue-due"], { day: day("2026-11-12", language) })],
      ];
      // Of 5 tasks that wait for #101 the core counts 3 approved, and the longest chain is 4 with it; none of #103's 2 is.
      const measures = [
        [101, say("brief-unblocks", { n: 3 }), say("brief-unblocks-why", { n: 3, more: 2 })],
        [102, say("brief-unblocks", { n: 1 }), say("brief-unblocks-why", { n: 1, more: 0 })],
        [103, say("brief-unblocks-later", { more: 2 }), say("brief-unblocks-later-why", { more: 2 })],
        [131, words["queue-cycle"], words["brief-cycle-why"]],
      ];
      check(`demo, ${language}: each measure in plain words, the rest of it for whoever asks`, measured(seen, measures));
      if (language === "en") {
        check("demo: the rest of a measure from the keyboard and to a screen reader", await byKeys(page, ...measures[0]));
        shortWords = measured({ 101: { measure: `${format(words["queue-unlocks-total"], { n: 3, total: 5 })} · ${format(words["queue-chain"], { n: 4 })}`, why: null } }, measures.slice(0, 1));
        // The rows as they were before #949: the same words and the same title, in elements no key reaches.
        await page.evaluate(`document.querySelectorAll(".qrow-measure").forEach((button) => {
          const plain = document.createElement("span");
          plain.className = button.className;
          plain.title = button.title;
          plain.textContent = button.textContent;
          button.replaceWith(plain);
        })`);
        hoverOnly = await byKeys(page, ...measures[0]);
      }
      const problems = wanted.filter(([number, text]) => !rows[number]?.includes(text)).map(([number, text]) => `#${number} lacks "${text}"`);
      // A date far away is not marked, and a task that unblocks nothing has no measure.
      const far = format(words["queue-due"], { day: day("2026-12-20", language) });
      if (rows[104]?.includes(far)) problems.push("#104 is marked, and its date is far");
      if (seen[112]?.measure !== null) problems.push("#112 has a measure, and unblocks nothing");
      check(`demo, ${language}: the due marks`, problems);
    }

    // #439/D16: the cause of each warning is its own.
    const demoPage = await read("#/brief?data=demo&lang=en");
    const worstPage = await read("#/brief?data=worst&lang=en");
    check("demo: each warning of the controller with its own cause", causes(demoPage, fixtures.demo));
    check("worst: each warning of the controller with its own cause", causes(worstPage, fixtures.worst));

    // The strip is the chain alone (#932).
    const everyTask = (brief) => ["waiting_on_owner", "ready"].flatMap((section) => brief[section]);
    check("demo: the strip is the chain, a frame a task, the first apart", chains(demoPage.rows, everyTask(fixtures.demo)));
    check("worst: the strip is the chain, eight frames at most and how many more", chains(worstPage.rows, everyTask(fixtures.worst)));
    const twoCounts = everyTask(fixtures.demo).map((task) => ({ number: task.number, strip: Array.from({ length: Math.min(task.chain ?? 0, 8) }, (_, index) => index < (task.unblocks ?? 0)), beyond: "" }));

    // Today's dailies held by the ones before (#932), in both languages; the console's are these (prove/console.js).
    check("demo, en: today's dailies held by the ones before", heldBack(demoPage, fixtures.demo, speaker(ui, "en"), "en"));
    check("demo, it: today's dailies held by the ones before", heldBack(await read("#/brief?data=demo&lang=it"), fixtures.demo, speaker(ui, "it"), "it"));

    // Sections this version does not read: no block, no note (#824).
    const headings = blockHeadings(ui, "en");

    // What a check could not look at (#932): each cause alone, over a block with findings and in one that has none, in both
    // languages; every cause together; and a brief with every check run, which says nothing.
    const causesOf = Object.values(fixtures.unchecked);
    const swapped = [];
    for (const language of ["en", "it"]) {
      const words = spokenBy(ui, language);
      const named = blockHeadings(ui, language);
      for (const entry of causesOf) {
        const problems = [];
        for (const data of ["demo", "empty"]) {
          problems.push(...notLooked(await read(`#/brief?data=${data}&unchecked=${entry.cause}&lang=${language}`), [entry], words, named));
        }
        check(`${language}: ${entry.cause} not looked at is said where the findings are, or would be`, problems);
      }
    }
    // Why git did not read (#954), each reason alone and all of them with the ones the core does not know.
    const because = (places) => [{ cause: "git", places }];
    for (const language of ["en", "it"]) {
      const words = spokenBy(ui, language);
      const named = blockHeadings(ui, language);
      for (const why of [...new Set(fixtures.whys.map((place) => place.why))]) {
        const places = fixtures.whys.filter((place) => place.why === why);
        const seen = await read(`#/brief?data=one&unchecked=git&why=${why}&lang=${language}`);
        check(`${language}: git, ${why}: what to do is said`, notLooked(seen, because(places), words, named));
        const other = why === "not_a_repo" ? "remote_silent" : "not_a_repo";
        swapped.push([`${language}: ${why} taken for ${other}`, notLooked(seen, because(places.map((place) => ({ ...place, why: other }))), words, named)]);
      }
      const both = [...fixtures.whys, ...fixtures.unchecked.git.places];
      check(`${language}: git, every reason at once, and the ones the core does not know`, notLooked(await read(`#/brief?data=worst&unchecked=git&why=all&lang=${language}`), because(both), words, named));
      swapped.push([`${language}: what the source said, opened at once`, notLooked(await read(`#/brief?data=worst&unchecked=git&why=all&details=open&lang=${language}`), because(both), words, named)]);
    }
    check("worst: every cause at once", notLooked(await read("#/brief?data=worst&unchecked=all&lang=en"), causesOf, spokenBy(ui, "en"), headings));
    check("demo and empty: every check run, nothing said, and no block where nothing was found", [
      ...allLooked(demoPage, fixtures.demo, headings),
      ...allLooked(await read("#/brief?data=demo&offtracker=none&lang=en"), fixtures.empty, headings),
      ...allLooked(await read("#/brief?data=empty&lang=en"), fixtures.empty, headings),
    ]);
    // Its Retry (#952): over a block with findings and in one with none, in both languages; from a second phase that failed;
    // and with an answer that is the same, or none at all.
    for (const language of ["en", "it"]) {
      const words = messages(ui, language);
      const found = await retried(page, `#/brief?data=demo&unchecked=host&again=clean&lang=${language}`);
      check(`${language}: Retry from the keyboard keeps the queue and the focus while it reads, then the notice goes and the findings stay`, [...stays(found, words), ...cleared(found, "brief-offtracker")]);
      const nothing = await retried(page, `#/brief?data=one&unchecked=git,closed_tasks,reservations,checks&again=clean&lang=${language}`);
      check(`${language}: Retry where nothing was found: the whole block goes, the focus on the screen's title`, [
        ...stays(nothing, words),
        ...cleared(nothing, "H1"),
        ...(nothing.after.headings.includes(blockHeadings(ui, language).outside_tracker) ? ["the block is still there"] : []),
      ]);
    }
    const words_ = messages(ui, "en");
    const unchanged = await retried(page, "#/brief?data=demo&unchecked=host&again=same&lang=en");
    check("Retry with the same answer: the button keeps the focus, and it says it was tried", [...stays(unchanged, words_), ...stillThere(unchanged, words_, ["host"])]);
    const refused = await retried(page, "#/brief?data=demo&unchecked=host&again=error&lang=en");
    check("Retry with no answer at all: the failure is said, the focus on its own Retry", [...stays(refused, words_), ...stillThere(refused, words_, []), ...equal(refused.after.machine, "failed", "second phase")]);
    const recovered = await retried(page, "#/brief?data=demo&machine=error&again=clean&lang=en");
    check("Retry of a second phase that failed: the failure stays until the answer, then the blocks", [...stays(recovered, words_), ...cleared(recovered, "brief-offtracker")]);
    const takenAway = await retried(page, "#/brief?data=demo&unchecked=git&again=clean&lang=en", TAKEN_AWAY);
    const silentHost = await read("#/brief?data=empty&unchecked=host&lang=en");
    const readAsFine = allLooked(silentHost, fixtures.empty, headings);
    await page.evaluate(`document.querySelectorAll("[data-unchecked]").forEach((line) => line.remove())`);
    const dropped = notLooked(await page.evaluate(READ), [fixtures.unchecked.host], spokenBy(ui, "en"), headings);
    for (const data of ["one", "empty", "demo"]) {
      check(`${data}: no block for what is not read`, unported(await read(`#/brief?data=${data}&lang=en`), fixtures[data], headings));
    }

    // Every block in every state, and the marker of the first brief.
    const en = messages(ui, "en");
    const loading = await read("#/brief?data=loading&lang=en");
    check("loading: marked loading, said, and a skeleton in each block", [
      ...(loading.marker === "loading" ? [] : [`marker ${loading.marker}`]),
      ...(loading.status === en["brief-loading"] ? [] : [`status "${loading.status}"`]),
      ...(loading.groups.filter((group) => group.skeleton).length === 3 ? [] : ["not three skeletons"]),
    ]);
    const failed = await read("#/brief?data=error&lang=en");
    check("error: marked failed, the reason as text of its own, Retry, and each block not read", [
      ...(failed.marker === "failed" ? [] : [`marker ${failed.marker}`]),
      ...(failed.alert.startsWith(en["brief-error-lead"]) && failed.raw.includes(fixtures.error) ? [] : [`alert "${failed.alert.slice(0, 60)}"`]),
      ...(failed.retry.includes(en["error-retry"]) ? [] : ["no Retry"]),
      ...(failed.groups.filter((group) => group.text.includes(en["brief-not-read"])).length === 3 ? [] : ["not three blocks not read"]),
    ]);
    const empty = await read("#/brief?data=empty&lang=en");
    check("empty: marked ready, and each block says it is empty", [
      ...(empty.marker === "ready" ? [] : [`marker ${empty.marker}`]),
      ...["brief-empty", "brief-ready-empty", "brief-running-empty"].filter((id) => !empty.all.includes(en[id])).map((id) => `no ${id}`),
    ]);
    for (const data of ["demo", "worst", "one", "huge"]) {
      const marker = (await read(`#/brief?data=${data}&lang=en`)).marker;
      check(`${data}: marked ready`, marker === "ready" ? [] : [`marker ${marker}`]);
    }

    // Retry reads again: the marker goes back to loading, then to what the read gave.
    await show(page, "#/brief?data=error&lang=en");
    const markers = await page.evaluate(`new Promise((resolve) => {
      const screen = document.querySelector("[data-brief]");
      const seen = [];
      // Each change's value before it, then the last one: the observer may hear both changes at once.
      const observer = new MutationObserver((records) => seen.push(...records.map((record) => record.oldValue)));
      observer.observe(screen, { attributeFilter: ["data-brief"], attributeOldValue: true });
      [...document.querySelectorAll("button")].find((button) => button.textContent.trim() === ${JSON.stringify(en["error-retry"])})?.click();
      setTimeout(() => resolve([...seen, screen.dataset.brief]), 300);
    })`);
    const sequence = JSON.stringify(markers);
    check("Retry reads again", sequence === JSON.stringify(["failed", "loading", "failed"]) ? [] : [`markers ${sequence}`]);

    // #450: the second phase. The queue while it is out, the queue after it failed, and its arrival.
    check("demo, second phase out: the queue drawn, and a line says what is being checked", checking(await read("#/brief?data=demo&lang=en&machine=hold"), fixtures.demo, en, headings));
    check("demo, second phase failed: the queue stays, the failure said, Retry", failedSecond(await read("#/brief?data=demo&lang=en&machine=error"), fixtures.demo, en, fixtures.error));
    await show(page, "#/brief?data=demo&lang=en&machine=hold");
    const { before, after } = await arrival(page);
    check("demo, second phase in: its blocks below the queue, the queue and the focus where they were", steady(before, after, headings));
    await show(page, "#/brief?data=demo&lang=en&machine=hold&unchecked=all");
    const late = await arrival(page);
    check("demo, second phase in with what was not looked at: the queue and the focus where they were (#932)", steady(late.before, late.after, headings));

    // Hostile text: titles, projects, reasons and folders stay text.
    const hostile = fixtures.worst.waiting_on_owner[2].title;
    check("worst: hostile text stays text", [
      ...(worstPage.pwned === null ? [] : ["a script ran"]),
      ...(worstPage.markup === 0 ? [] : [`${worstPage.markup} elements from markup`]),
      ...(worstPage.raw.includes(hostile) ? [] : ["the hostile title is not shown as text"]),
    ]);

    // The negative controls, each with its check.
    const controls = [
      ["a view that orders by number", order(await read("#/brief?data=worst&lang=en&sort=number"), fixtures.worst)],
      ["the command line's short words on the rows", shortWords],
      ["a measure whose explanation is on hover only", hoverOnly],
      ["a strip that also counts what the answer unblocks", chains(twoCounts, everyTask(fixtures.demo))],
      ["a view that drops what was not looked at", dropped],
      ...swapped,
      ["a check not run read as a brief in order", readAsFine],
      ["the blocks taken away while they are read again", stays(takenAway, words_)],
      ["a check that still does not run taken for one that ran", cleared(unchanged, "brief-offtracker")],
      ["a brief with no dailies held", heldBack(await read("#/brief?data=one&lang=en"), fixtures.demo, speaker(ui, "en"), "en")],
      ["the prototype's stopped line, one cause for all", causes(await read("#/stopped?data=worst&lang=en"), fixtures.worst)],
      ["a page that draws the blocks it does not read", unported({ groups: Object.values(headings).map((heading) => ({ heading })) }, fixtures.one, headings)],
      ["the control page: no marker", (await read("#/control?data=planted&lang=en")).marker === null ? ["no marker"] : []],
      ["a view that waits for the second phase to draw the queue", checking(await read("#/brief?data=demo&lang=en&machine=hold&phases=one"), fixtures.demo, en, headings)],
      ["a view that loses the queue when the second phase fails", failedSecond(await read("#/brief?data=demo&lang=en&machine=error&phases=one"), fixtures.demo, en, fixtures.error)],
      ["a queue that moved and lost the focus", steady(before, { ...after, focus: null, rows: after.rows.map((row) => ({ ...row, top: row.top + 40 })) }, headings)],
    ];

    let failures = 0;
    for (const [name, problems] of results) {
      console.log(`${problems.length === 0 ? "ok  " : "FAIL"} ${name}${problems.length ? `: ${problems.slice(0, 3).join("; ")}` : ""}`);
      failures += problems.length === 0 ? 0 : 1;
    }
    console.log(`brief checks: ${results.length}; failed: ${failures}`);
    const missed = controls.filter(([, problems]) => problems.length === 0).map(([name]) => name);
    console.log(`negative controls, ${controls.length}: ${missed.length === 0 ? "all caught" : `missed ${JSON.stringify(missed)}`}`);
    for (const [name, problems] of controls) console.log(`  ${name}: ${problems.slice(0, 2).join("; ")}`);
    const newErrors = page.consoleErrors.slice(errors);
    console.log(`errors in the console: ${newErrors.length}`);
    for (const error of [...new Set(newErrors)].slice(0, 10)) console.log(`  ${error}`);
    return failures === 0 && missed.length === 0 && newErrors.length === 0;
  },
};

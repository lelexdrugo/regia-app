// The brief (#476): what the queue shows of the core's brief, read on the page against harness/brief.json. The order
// is the fixture's, group by group, as no field sorts it; the due marks and the measures are the core's; each
// warning of the controller shows its own cause (#439/D16); a section this version does not read is not drawn (#824); every
// block says its state; `data-brief` marks the first brief on screen; Retry reads again; hostile text stays text.
// Two phases (#450): the queue shows while the sections of this machine are still out, and says so; a second phase
// that fails leaves the queue; when it comes, its blocks are below the queue, and the queue and the focus stay put.
// A measure is in plain words on the row (#949), and the rest of it reaches whoever asks: on hover, as the description
// of its button, and under the row with a press, from the keyboard too.
// The negative controls: the same fixture sorted by number, as a view that orders would show it; the prototype's
// stopped line with its one cause; a page that draws the blocks it does not read; the control
// page, which has no brief at all; a view that waits for the second phase to draw anything, and loses everything when
// it fails, as the brief in one read; a queue that moved and lost the focus; the command line's short words on the rows;
// a measure whose explanation is on hover only, as it was before #949.
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { format, messages, speaker } from "./messages.js";
import { focused, named } from "./roles.js";
import { open, show } from "./views.js";

/** The page as the checks read it: each row with its list and place, each group, each warning, the marker. */
const READ = `(() => {
  const text = (node) => (node?.textContent ?? "").replace(/\\s+/g, " ").trim();
  const rows = [...document.querySelectorAll("li[data-section]")].map((row) => ({
    section: row.dataset.section,
    number: Number(row.dataset.number),
    rank: Number(row.dataset.rank),
    text: text(row),
    measure: row.querySelector(".qrow-measure") ? text(row.querySelector(".qrow-measure > .faint")) : null,
    why: row.querySelector(".qrow-measure")?.title ?? null,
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
    raw: [...document.querySelectorAll("[data-raw]")].map(text),
    status: text(document.querySelector("[role=status]")),
    alert: text(document.querySelector("[role=alert]")),
    retry: [...document.querySelectorAll("button")].map(text),
    pwned: window.__pwned ?? null,
    markup: document.querySelectorAll("#root img, #root script, #root svg, #root iframe").length,
    all: document.getElementById("root")?.innerText ?? "",
  };
})()`;

/** The heading of each block the core may not read, by its name in `not_ported`. */
function blockHeadings(ui, language) {
  const words = messages(ui, language);
  return { controller: words["brief-controller"], dossier: words["brief-dossiers"], outside_tracker: words["brief-offtracker"] };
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
        [101, say("brief-unblocks", { n: 3 }), say("brief-unblocks-why", { n: 3, more: 2, chain: 4 })],
        [102, say("brief-unblocks", { n: 1 }), say("brief-unblocks-why", { n: 1, more: 0, chain: 2 })],
        [103, say("brief-unblocks-later", { more: 2 }), say("brief-unblocks-later-why", { more: 2, chain: 2 })],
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

    // Sections this version does not read: no block, no note (#824).
    const headings = blockHeadings(ui, "en");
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

// Every link that opens in the browser (#820), on the harness, whose browser is of paper: it keeps the addresses the page
// asked for (window.harnessOpened) and opens none. For each place of the app that has an address, in both languages: the
// mouse and the keyboard ask for that very address, whole, and the button says that it opens, in its words or in its title;
// when the browser does not open, the address to copy is beside it. Then what the page says of each other answer of the
// core, a double click, and a memo, whose links are the ones the core found: the page looks for none.
// The negative controls: every place with its address as text and no button, and a memo whose core found no link.
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { open, show } from "./views.js";

const ISSUE = "https://github.com/example/tracker/issues/";
const PLAN = "https://github.com/example/garden/issues/7";
const FILE = "https://github.com/example/garden/blob/main/shed.md";
const MOMENT = "01JCF000000000000000000000";
const EVIDENCE = ".memo-field:has(button[data-url])";

/** The object of the fixture `test` picks, wherever it is. */
function find(value, test) {
  if (value === null || typeof value !== "object") return null;
  if (test(value)) return value;
  for (const each of Object.values(value)) {
    const found = find(each, test);
    if (found) return found;
  }
  return null;
}

/** Each place: where it is, the part of the screen the button is in, the address it opens, and the catalog's message it
 * reads when its text is not the tracker's. */
function places(ui) {
  const fixture = JSON.parse(readFileSync(join(ui, "harness/moviola.json"), "utf8"));
  const moment = find(fixture, (value) => value.id === MOMENT && Array.isArray(value.links?.issue));
  const recorded = fixture.cases.find((each) => each.name === "frame").frames.find((each) => each.id === MOMENT);
  const board = find(fixture, (value) => value.project === "frame" && value.project_url).project_url;
  const frame = `#/moviola/frame/${MOMENT}?data=demo`;
  const references = ".frame section:has(.frame-kv button[data-url])";
  return [
    { name: "console: the board", route: "#/console?data=demo", part: ".console", url: "https://github.com/users/example/projects/1", says: "console-project" },
    { name: "moviola: a #N of a text", route: frame, part: ".frame-list", url: recorded.changed.flat().find((run) => run.url).url },
    { name: "moviola: an issue", route: frame, part: references, url: moment.links.issue.find((link) => link.url).url },
    { name: "moviola: a commit", route: frame, part: references, url: moment.links.commit.find((link) => link.url).url },
    { name: "moviola: the board", route: frame, part: ".frame", url: board, says: "moviola-tracker-project" },
    { name: "memo: the title", route: "#/brief/101?data=demo&memo=links", part: ".memo h1", url: `${ISSUE}101` },
    { name: "memo: a link with words", route: "#/brief/101?data=demo&memo=links", part: EVIDENCE, url: PLAN },
    { name: "memo: an address in full", route: "#/brief/101?data=demo&memo=links", part: EVIDENCE, url: FILE },
    { name: "dailies, the memo: the title", route: "#/daily/101?data=demo&memo=links", part: ".memo h1", url: `${ISSUE}101` },
    { name: "dailies, the memo: an address in full", route: "#/daily/101?data=demo&memo=links", part: EVIDENCE, url: FILE },
    { name: "dailies: a task of the queue", route: "#/daily?data=demo", part: '[data-daily-item="101"]', url: `${ISSUE}101` },
    { name: "dailies: an issue closed", route: "#/daily?data=demo", part: ".daily-story", url: `${ISSUE}98` },
    { name: "session", route: "#/session/12?data=demo", part: ".session-facts", url: "https://tracker.invalid/issues/12" },
    { name: "idea, once left", route: "#/idea?data=demo", part: ".idea-outcome", url: "https://tracker.invalid/issues/9", prepare: leaveIdea },
    { name: "settings: the board", route: "#/settings/github?data=demo&github=in", part: "[data-tracker]", url: "https://github.com/users/example-owner/projects/7" },
    { name: "setup, no gh", route: "#/setup/tools?data=demo&case=nogh&programs=nogh", part: ".setup", url: "https://cli.github.com/", says: "setup-tools-gh-open" },
    { name: "setup, the end", route: "#/setup/finish?data=demo&done=yes", part: '.setup .check:last-of-type', url: "https://github.com/users/example/projects/7", says: "setup-finish-board" },
    { name: "setup, the end, 295 characters", route: "#/setup/finish?data=demo&done=yes&case=worst", part: ".setup", url: `https://github.com/users/example/projects/${"7?".padEnd(260, "wide")}`, says: "setup-finish-board" },
  ];
}

/** An idea typed and left, as the owner does it. */
async function leaveIdea(page) {
  await page.evaluate(`(() => {
    const field = document.getElementById("idea-text");
    field.value = "A synthetic idea";
    field.dispatchEvent(new Event("input", { bubbles: true }));
  })()`);
  await page.evaluate(`new Promise((done) => requestAnimationFrame(done)).then(() => [...document.querySelectorAll("[data-idea] button.primary")].at(-1).click())`);
  await page.waitFor(`document.querySelector(".idea-outcome") !== null`, 5_000);
}

/** The catalog's messages of one line, and the two variants of the note, by language. */
function wordsOf(ui, language) {
  const words = {};
  for (const file of ["console", "content", "moviola", "setup", "demo"]) {
    const text = readFileSync(join(ui, `../../crates/regia-i18n/locales/${language}/${file}.ftl`), "utf8").replaceAll("\r\n", "\n");
    for (const [, id, message] of text.matchAll(/^([a-z][\w-]*) = (\S.*)$/gm)) words[id] = message;
    if (file === "content") {
      words.failed = /\*\[failed\] (.*)$/m.exec(text)[1];
      words.refused = /\[refused\] (.*)$/m.exec(text)[1];
      words.scheme = /\[scheme\] (.*)$/m.exec(text)[1];
    }
  }
  return words;
}

const isolates = /[\u2066-\u2069]/g;
const button = (place) => `document.querySelector(${JSON.stringify(place.part)})?.querySelector(${JSON.stringify(`button.link[data-url=${JSON.stringify(place.url)}]`)})`;
const opened = (page) => page.evaluate("window.harnessOpened");
const frames = (page) => page.evaluate("new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(true))))");
const NOTES = `[...document.querySelectorAll(".link-note")].map((note) => ({ text: note.textContent.replace(/\\s+/g, " ").trim(), address: note.querySelector(".link-address")?.textContent ?? null, role: note.getAttribute("role"), seen: note.getBoundingClientRect().height > 0 }))`;

/** The place drawn anew, with what `more` asks of the harness, and nothing asked of the browser yet. */
async function draw(page, place, language, more = "") {
  await show(page, `${place.route}&lang=${language}${more}`);
  await place.prepare?.(page);
  await page.evaluate("window.harnessOpened.length = 0");
}

/** A click of the real mouse in the middle of the button, `times` in a row; false when there is no button to click. */
async function click(page, place, times = 1) {
  const at = await page.evaluate(`(() => {
    const link = ${button(place)};
    if (!link) return null;
    link.scrollIntoView({ block: "center" });
    const box = link.getClientRects()[0];
    const spot = { x: box.left + box.width / 2, y: box.top + box.height / 2 };
    return link.contains(document.elementFromPoint(spot.x, spot.y)) ? spot : null;
  })()`);
  if (!at) return false;
  for (let clickCount = 1; clickCount <= times; clickCount++) {
    for (const type of ["mousePressed", "mouseReleased"]) await page.send("Input.dispatchMouseEvent", { type, ...at, button: "left", clickCount });
  }
  await frames(page);
  return true;
}

/** What is wrong with the place, in one language: pressed with the mouse, then with the keyboard, then with no browser. */
async function problems(page, place, language, words, alter = null) {
  const wrong = [];
  const want = (count) => JSON.stringify(Array(count).fill(place.url));
  await draw(page, place, language);
  if (alter) await page.evaluate(alter);
  if (!(await click(page, place))) return ["no button to click"];
  if (JSON.stringify(await opened(page)) !== want(1)) wrong.push(`the mouse asked for ${JSON.stringify(await opened(page))}`);
  const name = await page.evaluate(`(() => { const link = ${button(place)}; return { text: link.textContent.trim(), title: link.title }; })()`);
  const title = name.title.replace(isolates, "");
  if (title !== (name.text === place.url ? words["content-link-open"] : `${words["content-link-open"]}: ${place.url}`)) wrong.push(`its title is «${title}»`);
  if (place.says && name.text !== words[place.says]) wrong.push(`it reads «${name.text}»`);
  const reached = await page.evaluate(`(() => { const link = ${button(place)}; document.activeElement?.blur(); link.focus(); return document.activeElement === link && link.tabIndex === 0; })()`);
  await page.press("Enter");
  await page.press(" ");
  await frames(page);
  if (!reached || JSON.stringify(await opened(page)) !== want(3)) wrong.push(`the keyboard: ${reached ? JSON.stringify(await opened(page)) : "no focus"}`);
  if ((await page.evaluate(NOTES)).length > 0) wrong.push("a link that opened has a note");

  await draw(page, place, language, "&link=failed");
  if (!(await click(page, place))) return [...wrong, "no button to click, with no browser"];
  const notes = await page.evaluate(NOTES);
  const [note] = notes;
  if (notes.length !== 1 || !note.seen || note.role !== "alert" || note.address !== place.url || !note.text.startsWith(words.failed)) {
    wrong.push(`with no browser it says ${JSON.stringify(notes)}`);
  }
  return wrong;
}

export const links = {
  browser: true,
  async run({ ui, page, harness }) {
    const errors = page.consoleErrors.length;
    const checks = [];
    const check = (name, wrong) => checks.push([name, wrong]);
    const all = places(ui);
    await open(page, harness, `${all[0].route}&lang=en`);

    let controls = 0;
    for (const language of ["en", "it"]) {
      const words = wordsOf(ui, language);
      for (const place of all) check(`${language}: ${place.name}`, await problems(page, place, language, words));

      // The other answers of the core, on the console's link.
      const [board] = all;
      const said = async (link, times = 1) => {
        await draw(page, board, language, link === "" ? "" : `&link=${link}`);
        await click(page, board, times);
        return { asked: (await opened(page)).length, notes: await page.evaluate(NOTES) };
      };
      const refused = await said("refused");
      check(`${language}: refused: why, and the address`, refused.notes.length === 1 && refused.notes[0].text.startsWith(words.refused) && refused.notes[0].text.endsWith(words.scheme) && refused.notes[0].address === board.url ? [] : [JSON.stringify(refused)]);
      const declined = await said("declined");
      check(`${language}: the owner's no: nothing more is said`, declined.asked === 1 && declined.notes.length === 0 ? [] : [JSON.stringify(declined)]);
      const lost = await said("lost");
      check(`${language}: no answer from the core: the address to copy`, lost.notes.length === 1 && lost.notes[0].address === board.url ? [] : [JSON.stringify(lost)]);
      const double = await said("", 2);
      check(`${language}: a double click opens one page`, double.asked === 1 ? [] : [JSON.stringify(double)]);
      await said("held");
      await click(page, board);
      check(`${language}: while one waits, the same link asks nothing more`, (await opened(page)).length === 1 ? [] : [JSON.stringify(await opened(page))]);

      // The memo's evidence, as the core split it: two links, and all the rest as it was written.
      const evidence = async (memo) => {
        await show(page, `#/brief/101?data=demo&memo=${memo}&lang=${language}`);
        return page.evaluate(`(() => {
          const field = [...document.querySelectorAll(".memo-field")].find((each) => each.textContent.includes("SHED-1"));
          return { text: field.querySelector(".memo-text").textContent, links: field.querySelectorAll("button, a").length };
        })()`);
      };
      const text = "the plan (github.com), https://github.com/example/garden/blob/main/shed.md, `{dati}/SHED-1/sizes.csv` and [press](javascript:alert(1))";
      const split = await evidence("links");
      check(`${language}: the memo: a path and a javascript: link stay text, and a link with words says its host`, split.links === 2 && split.text === text ? [] : [JSON.stringify(split)]);
      const whole = await evidence("links:unsplit");
      check(`${language}: the page looks for no link by itself`, whole.links === 0 && whole.text.includes(FILE) ? [] : [JSON.stringify(whole)]);

      const deaf = `document.querySelectorAll("button.link[data-url]").forEach((link) => link.replaceWith(link.textContent))`;
      for (const place of all) controls += (await problems(page, place, language, words, deaf)).length > 0 ? 1 : 0;
    }

    // The guided demo: whatever a screen had to open, its links open nothing, and say so.
    await show(page, "#/brief/7?data=demo&tour=decision&lang=en");
    const inDemo = await page.evaluate(`({ links: document.querySelectorAll("button.link[data-url]").length, opened: window.harnessOpened.length })`);
    check("the demo has no link that opens", inDemo.links === 0 ? [] : [JSON.stringify(inDemo)]);

    const caught = controls === all.length * 2;
    console.log(`negative control, every place with its address as text: ${caught ? "caught" : "NOT CAUGHT"} (${controls} of ${all.length * 2})`);
    const news = page.consoleErrors.slice(errors);
    if (news.length > 0) check("no error in the browser's console", news);
    const failed = checks.filter(([, wrong]) => wrong.length > 0);
    for (const [name, wrong] of failed) console.log(`FAIL ${name}: ${wrong.join("; ")}`);
    console.log(`${checks.length - failed.length} of ${checks.length} checks passed`);
    return failed.length === 0 && caught;
  },
};

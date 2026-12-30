// A memo that asks more than one thing (#969), on the memos of the core's corpus as the core reads them
// (harness/memos.json), in both languages and with the keyboard alone. Three questions with letters are three groups,
// none chosen; a digit answers the one with the focus and moves on; the confirmation is off until each has its answer,
// and then one request goes, with the answers by number in its words. The numbers are the memo's: a first question with
// no letters does not shift the others. Where the memo has numbered points that are no question here, a line says so
// before the confirmation, the memo's text is there to its last line, as text, and a field takes an answer to them that
// is never required. An answer in words is on one line, several fields together stay within what the core takes, and a
// memo whose numbers cannot be used is answered in words. The negative controls: a core that numbers the questions by
// their place, one that says nothing of the points left out, and a page whose letters are all chosen but one.
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { speaker } from "./messages.js";
import { all, find, focus } from "./roles.js";

/** The pane as the checks read it. */
const READ = `(() => {
  const text = (node) => (node?.textContent ?? "").replace(/\\s+/g, " ").trim();
  const seen = (node) => Boolean(node?.checkVisibility() && node.getBoundingClientRect().height > 0);
  const confirm = document.querySelector(".memo-actions .btn.primary");
  const notice = document.querySelector("#memo-points");
  const whole = document.querySelector(".memo-whole");
  const active = document.activeElement;
  const ring = getComputedStyle(active);
  return {
    groups: [...document.querySelectorAll(".memo-options")].map((group) => ({
      legend: text(group.querySelector("legend")),
      options: [...group.querySelectorAll("label")].map((label) => text(label.querySelector(".memo-option-text"))),
      recommended: [...group.querySelectorAll("label")].flatMap((label) => (label.querySelector(".pill") ? [label.querySelector("input").value] : [])),
      chosen: group.querySelector("input:checked")?.value ?? null,
      digits: [...group.querySelectorAll(".memo-key")].filter((key) => key.textContent !== "" && getComputedStyle(key).visibility === "visible").length,
    })),
    at: [...document.querySelectorAll(".memo-options")].indexOf(active.closest(".memo-options")),
    ring: ring.outlineStyle !== "none" && parseFloat(ring.outlineWidth) >= 2,
    confirm: { name: text(confirm), on: confirm ? !confirm.disabled : false },
    notice: seen(notice) && Boolean(notice.compareDocumentPosition(confirm) & Node.DOCUMENT_POSITION_FOLLOWING) ? text(notice) : null,
    whole: { open: whole?.open ?? false, seen: seen(whole?.querySelector("p")), text: whole?.querySelector("p")?.textContent ?? "", elements: whole?.querySelector("p")?.childElementCount ?? -1 },
    rest: document.querySelector(".memo-rest textarea") !== null,
    writes: document.querySelector(".memo-comment")?.textContent ?? null,
    long: text(document.querySelector(".memo-too-long")),
  };
})()`;

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

export const memo = {
  browser: true,
  async run({ ui, page, harness }) {
    const errors = page.consoleErrors.length;
    const memos = JSON.parse(readFileSync(join(ui, "harness/memos.json"), "utf8"));
    const prefix = JSON.parse(readFileSync(join(ui, "harness/decisions.json"), "utf8")).answer_prefix;
    const results = [];
    let loads = 0;
    let language = "en";
    let say = speaker(ui, language);
    const check = (name, ok, detail = "") => results.push([`${language} · ${name}`, ok, typeof detail === "string" ? detail : JSON.stringify(detail)]);
    const read = () => page.evaluate(READ);
    /** The memo `shape` in a page of its own, whose seconds to undo are a fifth of one (harness/Speaking.svelte). */
    const start = async (shape) => {
      loads += 1;
      const route = `#/speaking?data=demo&lang=${language}&memo=${shape}`;
      await page.goto(`${harness}?memo=${loads}${route}`);
      await page.waitFor(`document.documentElement.dataset.settled === ${JSON.stringify(route)}`, 8_000);
    };
    const press = async (...keys) => {
      for (const key of keys) await page.press(key);
      return read();
    };
    const type = async (selector, text) => {
      if (await page.evaluate(`document.querySelector(${JSON.stringify(selector)})?.focus(), document.activeElement.matches("textarea")`)) {
        await page.send("Input.insertText", { text });
      }
      return read();
    };
    const requests = () => page.evaluate(`(window.harnessDecided ?? []).map(({ decision, option, answer_text }) => ({ decision, option, answer_text }))`);
    /** What was sent after `keys`: every request of the half second that follows. */
    const sent = async (...keys) => {
      await press(...keys);
      await page.waitFor(`(window.harnessDecided ?? []).length > 0`, 1_500).catch(() => {});
      await new Promise((resolve) => setTimeout(resolve, 300));
      return requests();
    };
    const words = (answer_text) => [{ decision: "answer", option: null, answer_text }];
    const letter = (option, answer_text = null) => [{ decision: "answer", option, answer_text }];
    await page.send("Accessibility.enable");

    for (language of ["it", "en"]) {
      say = speaker(ui, language);
      const missing = (...numbers) => say("memo-confirm-missing", { count: numbers.length, numbers: numbers.join(", ") });

      // Three questions, from the page as it opens, with keys alone.
      await start("three-questions");
      const opened = await read();
      const core = memos["three-questions"].questions;
      check("each question is a group, by its number, with every option whole and «Other»", same(opened.groups.map((group) => group.legend), core.map((question) => `${question.number}. ${question.title}`)) && opened.groups.every((group, index) => group.options.length === core[index].options.length + 1 && core[index].options.every((option, place) => group.options[place].startsWith(`${option.letter}) ${option.title}`) && group.options[place].endsWith(option.detail)) && group.options.at(-1) === say("memo-other") && !group.options.join().includes("…")), opened.groups);
      const named = (await all(page, "group")).map((node) => node.name).filter((name) => /^\d/.test(name));
      check("the groups have their question's name for a screen reader", same(named, core.map((question) => `${question.number}. ${question.title}`)), named);
      check("the recommended option is marked, none is chosen", same(opened.groups.map((group) => group.recommended.join()), ["A", "C", ""]) && opened.groups.every((group) => group.chosen === null), opened.groups.map((group) => [group.recommended, group.chosen]));
      check("nothing is missing from the pane: no notice, the text closed", opened.notice === null && !opened.whole.open && !opened.rest, opened.notice ?? "");
      check("the confirmation is off and names the questions without an answer", !opened.confirm.on && opened.confirm.name === missing(1, 2, 3), opened.confirm);
      check("the digits show on the first question alone", same(opened.groups.map((group) => group.digits > 0), [true, false, false]), opened.groups.map((group) => group.digits));
      const first = await press("1");
      check("a digit answers the first question and the focus goes on to the second", first.groups[0].chosen === "A" && first.at === 1 && first.ring && first.groups[1]?.chosen === null && same(first.groups.map((group) => group.digits > 0), [false, true, false]), { chosen: first.groups.map((group) => group.chosen), at: first.at, ring: first.ring });
      await page.evaluate(`document.activeElement.dispatchEvent(new KeyboardEvent("keydown", { key: "1", repeat: true, bubbles: true })), true`);
      const held = await read();
      check("a digit held down is one answer, and does not answer the next question", held.at === 1 && same(held.groups.map((group) => group.chosen), ["A", null, null]), { at: held.at, chosen: held.groups.map((group) => group.chosen) });
      const early = await press("Enter");
      const second = await press("3");
      check("with two answers of three the confirmation is still off, and Enter sends nothing", !early.confirm.on && !second.confirm.on && second.confirm.name === missing(3) && second.at === 2 && second.ring && second.writes === null && same(await requests(), []), { confirm: second.confirm, at: second.at });
      const third = await press("2");
      check("after the last question the focus stays, and the confirmation is on", third.at === 2 && third.ring && third.confirm.on && third.confirm.name === say("memo-confirm", { choice: "1: A; 2: C; 3: B" }), { at: third.at, confirm: third.confirm });
      check("«What it will write» is the whole comment", third.writes === `${prefix} 1: A; 2: C; 3: B`, third.writes ?? "");
      const three = await sent("Enter");
      check("one request goes, with the answers by number", same(three, words("1: A; 2: C; 3: B")), three);

      // A question answered again keeps the others, and the arrows never leave their question.
      await start("three-questions");
      await press("1", "1", "1");
      await focus(page, (await all(page, "radio"))[0]);
      const again = await press("ArrowDown");
      check("the arrows move within a question, and the focus stays there", again.at === 0 && same(again.groups.map((group) => group.chosen), ["B", "A", "A"]), { at: again.at, chosen: again.groups.map((group) => group.chosen) });
      const back = await press("1");
      check("a digit changes the answer of the question with the focus, and nothing is left to go to", back.at === 0 && same(back.groups.map((group) => group.chosen), ["A", "A", "A"]), { at: back.at, chosen: back.groups.map((group) => group.chosen) });

      // One of three in words, on two lines, and the reason.
      await start("three-questions");
      await press("1");
      const inWords = await press("ArrowUp");
      check("«Other» is an answer only once it has words", inWords.groups[1]?.chosen === "other" && !inWords.confirm.on && inWords.confirm.name === missing(2, 3), { chosen: inWords.groups.map((group) => group.chosen), confirm: inWords.confirm });
      await type(".memo-options:nth-of-type(2) .memo-words", "the one\nof last year");
      await page.evaluate(`document.querySelector(".memo-options:last-of-type input").focus(), true`);
      const ready = await press("1");
      await page.evaluate(`document.querySelector(".memo-why").open = true, true`);
      await type(".memo-why textarea", "it is on the shelf");
      const reasoned = await read();
      const spoken = "1: A; 2: «the one of last year»; 3: A\n\nit is on the shelf";
      check("an answer in words is on one line and in quotes, the reason after a blank one", ready.confirm.name === say("memo-confirm", { choice: "1: A; 2: …; 3: A" }) && reasoned.writes === `${prefix} ${spoken}`, { confirm: ready.confirm, writes: reasoned.writes });
      const long = await type(".memo-why textarea", "è".repeat(4_200));
      check("several fields together stay within what the core takes, in bytes: over it the confirmation is off and says why", !long.confirm.on && long.long === say("memo-too-long"), { confirm: long.confirm, long: long.long });

      // The first question has no letters: the others keep their numbers, and the point left out is told and answered.
      await start("first-unlettered");
      const shifted = await read();
      check("a first question with no letters: the groups are 2 and 3, and the memo's text is open under a notice", same(shifted.groups.map((group) => group.legend.split(" ")[0]), ["2.", "3."]) && shifted.notice === say("memo-points") && shifted.whole.open && shifted.whole.seen, { legends: shifted.groups.map((group) => group.legend), notice: shifted.notice });
      await press("1", "2");
      await type(".memo-rest textarea", "1: around the pond");
      const answered = "2: A; 3: B\n\n1: around the pond";
      check("the answer has the memo's numbers, then the words for the point left out", (await read()).writes === `${prefix} ${answered}`, (await read()).writes ?? "");
      await focus(page, (await all(page, "radio"))[0]);
      const numbers = await sent("Enter");
      check("one request goes, with the numbers of the memo", same(numbers, words(answered)), numbers);

      // A question with letters and one without (acceptance 3): the second is told and can be read, to its last line.
      await start("lettered-and-not");
      const both = await read();
      const ends = memos["lettered-and-not"].whole.text.trimEnd().split("\n").at(-1);
      const told = (pane) => pane.notice === say("memo-points") && pane.whole.open && pane.whole.seen && pane.whole.text.includes(ends);
      check("a question without letters is told before the confirmation, and its text is there to the last line", told(both), { notice: both.notice, open: both.whole.open });
      check("the memo's text is text: its marks are characters, and no element is made", both.whole.elements === 0 && both.whole.text.includes("**Domanda 2") === memos["lettered-and-not"].whole.text.includes("**Domanda 2") && both.whole.text === memos["lettered-and-not"].whole.text, `${both.whole.elements} elements`);
      const notices = (await find(page, "button", both.confirm.name))?.description ?? "";
      check("the confirmation's button says the notice to a screen reader", notices === say("memo-points"), notices);
      await type(".memo-rest textarea", "2: the day of the storm");
      await focus(page, (await all(page, "radio"))[0]);
      const letterAnd = await sent("1", "Enter");
      check("the letter goes as it always did, with the words for the other point after it", same(letterAnd, letter("A", "2: the day of the storm")), letterAnd);

      // A numbered list that asks nothing (acceptance 4), numbers in bold, a memo with no letters, two equal numbers.
      await start("plain-list");
      const listed = await press("1");
      const alone = await sent("Enter");
      check("a list that is no question: a letter and Enter are enough", listed.notice === say("memo-points") && listed.confirm.on && same(alone, letter("A")), { confirm: listed.confirm, alone });
      await start("bold-headings");
      const bold = await read();
      check("points with their number in bold, which are no question here, are told too", told({ ...bold, whole: { ...bold.whole, text: ends } }) && bold.groups.length === 1 && bold.groups[0].legend === say("memo-options"), { notice: bold.notice, groups: bold.groups.length });
      await start("open-points");
      const open = await read();
      await press("Tab");
      await page.evaluate(`document.querySelector('input[value="other"]').click(), true`);
      await type(".memo-words", "1: the red one\n2: steady");
      await page.evaluate(`document.querySelector('input[value="other"]').focus(), true`);
      const free = await sent("Enter");
      check("a memo with no letters: its points are told, its text is open, and one answer in words does for all", open.notice === say("memo-points") && open.whole.open && !open.rest && open.groups[0].options.length === 1 && same(free, words("1: the red one\n2: steady")), { notice: open.notice, rest: open.rest, free });
      await start("same-number");
      const twice = await read();
      check("two questions with the same number: one answer, in words", twice.groups.length === 1 && twice.groups[0].options.length === 1, twice.groups);
    }

    // The controls, in English: each check on a page that must fail it.
    await start("first-unlettered:position");
    const byPlace = await sent("1", "2", "Enter");
    const shiftCaught = byPlace.length === 1 && byPlace[0].answer_text === "1: A; 2: B";
    await start("lettered-and-not:untold");
    const untold = await read();
    const silenceCaught = untold.notice === null && !untold.whole.open && !untold.rest;
    await start("three-questions");
    const half = await sent("1", "1", "Enter");
    const halfCaught = half.length === 0;

    const failed = results.filter(([, ok]) => !ok);
    console.log(`checks: ${results.length}, failed: ${failed.length}`);
    for (const [name, , detail] of failed) console.log(`  ${name}: ${detail.slice(0, 600)}`);
    console.log(`negative control, the questions numbered by their place: ${shiftCaught ? "caught" : "NOT CAUGHT"} ${JSON.stringify(byPlace)}`);
    console.log(`negative control, the points left out not told: ${silenceCaught ? "caught" : "NOT CAUGHT"}`);
    console.log(`negative control, two answers of three confirmed: ${halfCaught ? "nothing sent" : `SENT ${JSON.stringify(half)}`}`);
    const newErrors = page.consoleErrors.slice(errors);
    console.log(`errors in the console: ${newErrors.length}`);
    for (const error of [...new Set(newErrors)].slice(0, 10)) console.log(`  ${error}`);
    return failed.length === 0 && shiftCaught && silenceCaught && halfCaught && newErrors.length === 0;
  },
};

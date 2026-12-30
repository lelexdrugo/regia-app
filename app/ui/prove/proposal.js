// The task's own text and the answers it takes (#972), in both languages. A Proposal's text of 16,000 characters is on the
// page to its last line with nothing opened, from the brief and from the dailies; at 1024x700 its buttons and its first
// line are on the screen together; its markup stays characters. It is answered in words: one request, with the comment and
// the state read before. While something is written that approving and discarding would not send, they are off, for the
// mouse and for the keys. A Proposal with letters in a comment can be discarded, one that asks for a session has no field,
// and a Decision with no memo shows the text too. A Decision is discarded with its answer, by the button beside the one
// that lets it go on, each with its state; Enter is still the answer. «Done today» has the letters of an answer by numbers.
// Then two leftovers of #969: an option of 120 characters is whole with one question too, and Retry pressed twice keeps the
// answer given in between, also when the second read fails. The negative controls: the text closed, a window too short for
// its first line, and a second read that finds another version, which does drop the answer and all that was written.
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { speaker } from "./messages.js";
import { focused } from "./roles.js";

const FIRST = "**In brief.** A synthetic proposal";
const LAST = "The last line of the synthetic proposal.";
const MARKUP = ["**In brief.**", "<b>tool shed</b>", "[greenhouse](https://example.invalid/shed)"];

/** The pane as the checks read it: each button with what is written beside it, and the last text that opens. */
const READ = `(() => {
  const text = (node) => (node?.textContent ?? "").replace(/\\s+/g, " ").trim();
  const seen = (box) => Boolean(box && box.height > 0 && box.top >= 0 && box.bottom <= innerHeight);
  const buttons = [...document.querySelectorAll(".memo .btn")].map((button) => {
    const effect = button.nextElementSibling?.matches(".memo-effect") ? button.nextElementSibling : null;
    return { name: text(button), on: !button.disabled, effect: text(effect), seen: seen(button.getBoundingClientRect()) && (text(effect) === "" || seen(effect.getBoundingClientRect())) };
  });
  const whole = [...document.querySelectorAll(".memo-whole")].at(-1);
  const words = whole?.querySelector("p")?.firstChild ?? null;
  const first = document.createRange();
  if (words) {
    first.setStart(words, 0);
    first.setEnd(words, Math.min(20, words.length));
  }
  return {
    buttons,
    label: text(whole?.querySelector("summary")),
    shown: Boolean(words?.parentElement.checkVisibility() && words.parentElement.getBoundingClientRect().height > 0),
    text: words?.textContent ?? "",
    elements: words?.parentElement.childElementCount ?? -1,
    first: seen(words ? first.getBoundingClientRect() : null),
    notes: [...document.querySelectorAll(".memo .note, .memo-writes p")].map(text),
    field: document.querySelector(".memo textarea.memo-words") !== null,
    why: document.querySelector(".memo-why textarea")?.value ?? null,
    comments: [...document.querySelectorAll(".memo-comment")].map((node) => node.textContent),
    options: [...document.querySelectorAll(".memo-option-title")].map(text),
    chosen: document.querySelector(".memo-options input:checked")?.value ?? null,
    radios: document.querySelectorAll(".memo-options input").length,
  };
})()`;

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

export const proposal = {
  browser: true,
  async run({ ui, page, harness }) {
    const errors = page.consoleErrors.length;
    const format = JSON.parse(readFileSync(join(ui, "harness/decisions.json"), "utf8"));
    const memos = JSON.parse(readFileSync(join(ui, "harness/memos.json"), "utf8"));
    const results = [];
    let loads = 0;
    let language = "en";
    let say = speaker(ui, language);
    const check = (name, ok, detail = "") => results.push([`${language} · ${name}`, Boolean(ok), typeof detail === "string" ? detail : JSON.stringify(detail)]);
    const read = () => page.evaluate(READ);
    const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
    /** `route` in a page of its own. */
    const at = async (route) => {
      loads += 1;
      await page.goto(`${harness}?proposal=${loads}${route}`);
      await page.waitFor(`document.documentElement.dataset.settled === ${JSON.stringify(route)}`, 8_000);
      return read();
    };
    /** Task `task` alone, whose seconds to undo are a fifth of one (harness/Speaking.svelte). */
    const start = (task, query = "") => at(`#/speaking?data=demo&lang=${language}&task=${task}${query}`);
    const press = async (...keys) => {
      for (const key of keys) await page.press(key);
      return read();
    };
    /** `text` in place of what the field of `selector` has. */
    const type = async (selector, text) => {
      if (await page.evaluate(`(() => { const field = document.querySelector(${JSON.stringify(selector)}); field?.focus(); field?.select?.(); return document.activeElement === field && field !== null; })()`)) {
        await (text === "" ? page.send("Input.dispatchKeyEvent", { type: "keyDown", key: "Delete", code: "Delete", windowsVirtualKeyCode: 46 }) : page.send("Input.insertText", { text }));
      }
      return read();
    };
    const button = (pane, name) => pane.buttons.find((entry) => entry.name === name);
    /** The mouse on the button of this name, on or off. */
    const click = async (name) => {
      const spot = await page.evaluate(`(() => {
        const found = [...document.querySelectorAll(".memo .btn, .error-box .btn")].find((node) => node.textContent.replace(/\\s+/g, " ").trim() === ${JSON.stringify(name)});
        found?.scrollIntoView({ block: "nearest" });
        const box = found?.getBoundingClientRect();
        return box ? { x: box.left + box.width / 2, y: box.top + box.height / 2 } : null;
      })()`);
      for (const type of spot ? ["mousePressed", "mouseReleased"] : []) {
        await page.send("Input.dispatchMouseEvent", { type, ...spot, button: "left", clickCount: 1 });
      }
    };
    const choose = (value) => page.evaluate(`document.querySelector('.memo-options input[value="${value}"]')?.click(), true`);
    const requests = () => page.evaluate(`(window.harnessDecided ?? []).map(({ decision, option, answer_text }) => [decision, option, answer_text])`);
    /** What was sent after `act`: every request, up to half a second after the first. */
    const sent = async (act) => {
      await act();
      await page.waitFor(`(window.harnessDecided ?? []).length > 0`, 1_500).catch(() => {});
      await sleep(300);
      return requests();
    };
    /** The row of «Done today» of task 101, on the brief. */
    const row = async () => {
      await page.evaluate(`location.hash = "#/brief", true`);
      const line = `document.querySelector('.qrow-done[data-done="101"]')`;
      await page.waitFor(`${line} !== null`, 4_000).catch(() => {});
      return page.evaluate(`${line}?.textContent.replace(/\\s+/g, " ") ?? ""`);
    };

    /** A task whose first read fails, and Retry pressed twice: an answer is given after the first of the two answers of the
     * tracker, and the pane is read then and after the second, which `second` says how it goes. */
    const twice = async (second) => {
      await start(101, `&reads=${second}`);
      await click(say("error-retry"));
      await click(say("error-retry"));
      await page.evaluate("window.harnessRead?.(), true");
      await page.waitFor(`document.querySelector(".memo-options") !== null`, 2_000).catch(() => {});
      await press("1");
      await page.evaluate(`(document.querySelector(".memo-why") ?? {}).open = true, true`);
      const given = await type(".memo-why textarea", "it holds");
      await page.evaluate("window.harnessRead?.(), true");
      await sleep(150);
      return [given, await read()];
    };

    for (language of ["it", "en"]) {
      say = speaker(ui, language);
      const [approve, discard, answer] = ["proposal-approve", "proposal-discard", "proposal-answer"].map((id) => say(id));
      const [approved, discarded] = ["state-approved", "state-discarded"].map((id) => say(id));
      const data = `data=demo&lang=${language}`;

      // The text, from the brief and from the dailies, at the smallest window.
      await page.resize(1024, 700);
      for (const screen of ["brief", "daily"]) {
        const pane = await at(`#/${screen}/102?${data}&proposal=long`);
        const names = [approve, discard, answer].map((name) => button(pane, name));
        check(`1 · ${screen}: 16,000 characters from the first line to the last, nothing opened`, pane.shown && pane.text.length >= 16_000 && pane.text.startsWith(FIRST) && pane.text.includes(LAST) && pane.label === say("task-text"), { shown: pane.shown, length: pane.text.length, label: pane.label });
        check(`2 · ${screen}: at 1024x700 the three buttons and the text's first line are on the screen together`, names.every((entry) => entry?.seen) && pane.first, { buttons: names, first: pane.first });
        check(`7 · ${screen}: the text is text, its marks are characters`, pane.elements === 0 && MARKUP.every((mark) => pane.text.includes(mark)), `${pane.elements} elements`);
      }

      // Answered in words, by keys; and what is written holds the other two.
      const empty = await start(102, "&proposal=long");
      check("3 · with nothing written the answer is off, and each button has its state beside it", button(empty, approve)?.on && button(empty, approve).effect.includes(approved) && button(empty, discard)?.on && button(empty, discard).effect.includes(discarded) && button(empty, answer)?.on === false && button(empty, answer).effect.includes(approved) && empty.comments.length === 0, empty.buttons);
      check("3 · a line says that not doing the work is Discard", empty.notes.includes(say("memo-not-to-do", { button: discard })), empty.notes);
      const typed = await type(".memo-words", "1: A; 2: B");
      check("3 · the comment is on the page before the confirmation", same(typed.comments, [`${format.answer_prefix} 1: A; 2: B`]) && button(typed, answer)?.on, typed.comments);
      check("4 · with something written approving and discarding are off, and a line says why", button(typed, approve)?.on === false && button(typed, discard)?.on === false && typed.notes.includes(say("proposal-unsent")), typed.buttons);
      await click(approve);
      await click(discard);
      await sleep(500);
      check("4 · the mouse on either sends nothing", typed.field && same(await requests(), []) && (await read()).comments.length === 1, await requests());
      await page.evaluate(`document.querySelector(".memo-words")?.focus(), true`);
      await page.press("Tab");
      const tabbed = (await focused(page))?.name;
      check("4 · Tab goes past them, to the answer", tabbed === answer, tabbed ?? "nothing");
      const words = await sent(() => page.press("Enter"));
      check("3 · one request goes, an answer with those words", same(words, [["answer", null, "1: A; 2: B"]]), words);
      await start(102, "&proposal=long");
      await type(".memo-words", "B");
      const emptied = await type(".memo-words", "");
      check("4 · the field emptied, both are on again", button(emptied, approve)?.on && button(emptied, discard)?.on && button(emptied, answer)?.on === false && !emptied.notes.includes(say("proposal-unsent")), emptied.buttons);
      const thrown = await sent(() => click(discard));
      check("4 · and discarding sends the status alone", same(thrown, [["discard", null, null]]), thrown);

      // Letters in a comment, and a reason or words the discard would lose.
      const lettered = await start(102, "&proposal=letters");
      check("5 · a Proposal with letters in a comment has Discard too, and its text closed under the memo", lettered.radios === 4 && button(lettered, discard)?.on && button(lettered, discard).effect.includes(discarded) && !lettered.shown && lettered.label === say("task-text") && lettered.text.startsWith(FIRST), { buttons: lettered.buttons, shown: lettered.shown, label: lettered.label });
      await page.evaluate(`document.querySelector(".memo-why").open = true, true`);
      const reasoned = await type(".memo-why textarea", "it is late");
      check("4 · a reason written holds Discard, and a line says why", button(reasoned, discard)?.on === false && reasoned.notes.includes(say("proposal-unsent-discard")), reasoned.buttons);
      await choose("other");
      const both = await type(".memo-words", "neither");
      check("4 · a reason already written stays with an answer in words, and goes with it", both.why === "it is late" && same(both.comments, [`${format.answer_prefix} neither\n\nit is late`]), { why: both.why, comments: both.comments });
      await type(".memo-why textarea", "");
      await choose("A");
      const left = await read();
      check("4 · words left under another choice are still there, hold it too, and go with the letter", left.chosen === "A" && left.field && button(left, discard)?.on === false && left.comments[0]?.startsWith(`${format.answer_prefix} A) `) && left.comments[0].endsWith("\n\nneither"), { chosen: left.chosen, field: left.field, comments: left.comments });
      await type(".memo-words", "");
      const dropped = await sent(() => click(discard));
      check("5 · discarding it sends the status alone", same(dropped, [["discard", null, null]]), dropped);
      const many = await start(102, "&proposal=many");
      check("3 · a Proposal whose comment asks several questions has the field to answer them", many.field && button(many, answer) && many.notes.includes(say("memo-question-many")), many.notes);

      // A session's, one with no text, and a Decision with no memo.
      const session = await start(102, "&proposal=session");
      check("9 · one that asks for a session shows the text and says it opens in a chat, with no field", session.shown && session.text.startsWith(FIRST) && session.notes.includes(say("proposal-session")) && !session.field && !button(session, answer) && button(session, approve)?.on && button(session, discard)?.on, { notes: session.notes, field: session.field });
      const roads = await start(102, "&proposal=session-letters");
      check("9 · with its roads in a comment too: no answer in words", roads.radios === 3 && !roads.field && roads.notes.includes(say("proposal-session")) && button(roads, discard)?.on, { radios: roads.radios, notes: roads.notes });
      const blank = await start(102, "&proposal=empty");
      check("a Proposal with no text says so", blank.notes.includes(say("task-text-none")) && blank.label === "", blank.notes);
      const memoless = await start(101, "&memo=none");
      check("6 · a Decision with no memo shows the task's text, open, and says where the question may be", memoless.shown && memoless.text.startsWith(FIRST) && memoless.label === say("task-text") && memoless.notes.includes(say("memo-none")) && memoless.radios === 1, { shown: memoless.shown, notes: memoless.notes });

      await at(`#/brief/101?${data}&memo=none`);
      await choose("other");
      await type(".memo-words", "as last year");
      await click(say("memo-confirm-words"));
      await page.evaluate(`location.hash = "#/brief/101", true`);
      await page.waitFor(`document.querySelector(".memo-held") !== null`, 3_000).catch(() => {});
      const answered = await read();
      check("6 · once answered it asks for nothing more, and its text is closed", answered.radios === 0 && !answered.notes.includes(say("memo-none")) && answered.label === say("task-text") && !answered.shown, { notes: answered.notes, shown: answered.shown });

      // A Decision discarded with its answer: a letter and its reason, words, and letters by number.
      const off = await start(101);
      check("11 · with no answer the button that discards is off", button(off, say("memo-discard-none"))?.on === false && !off.label.includes(say("task-text")), off.buttons);
      await press("1");
      await page.evaluate(`document.querySelector(".memo-why").open = true, true`);
      await type(".memo-why textarea", "it costs more than it gives");
      const letter = await sent(() => press("Tab", "Tab", "Enter"));
      check("11 · a letter and its reason, then the second Tab: one request, a discard with both", same(letter, [["discard", "A", "it costs more than it gives"]]), letter);
      await start(101);
      await choose("other");
      await type(".memo-words", "none of the three");
      const free = await sent(() => click(say("memo-discard-words")));
      check("11 · the same with an answer in words", same(free, [["discard", null, "none of the three"]]), free);
      await start(101, "&memo=first-unlettered");
      await press("1", "2");
      const numbers = await sent(() => click(say("memo-discard", { choice: "2: A; 3: B" })));
      check("11 · and with a letter for each question", same(numbers, [["discard", null, "2: A; 3: B"]]), numbers);

      // Both states beside their buttons before the confirmation; Enter is the answer; a session's has no discard.
      await at(`#/brief/101?${data}`);
      const pressed = await press("1");
      const [go, drop] = [button(pressed, say("memo-confirm", { choice: "A" })), button(pressed, say("memo-discard", { choice: "A" }))];
      check("13 · at 1024x700 each of the two buttons has its state beside it, on the screen, and the comment is there once", go?.on && go.seen && go.effect.includes(approved) && drop?.on && drop.seen && drop.effect.includes(discarded) && drop.effect.includes(format.discard_line) && pressed.comments.length === 1 && !pressed.comments[0].includes(format.discard_line), pressed.buttons);
      check("13 · a line says that not doing the work is the button that discards", pressed.notes.includes(say("memo-not-to-do", { button: say("memo-discard", { choice: "A" }) })), pressed.notes);
      await start(101);
      const entered = await sent(() => press("1", "Enter"));
      check("14 · Enter after a letter is still the answer", same(entered, [["answer", "A", null]]), entered);
      const chat = await start(105);
      const road = await press("2");
      check("14 · a Decision that asks for a session has no button that discards", chat.radios === 4 && road.buttons.length > 0 && [...chat.buttons, ...road.buttons].every((entry) => !entry.effect.includes(discarded) && entry.name !== say("memo-discard-none") && entry.name !== say("memo-discard", { choice: "B" })), road.buttons);

      // «Done today» has the letters, also once the core has the answer and the brief is read again.
      await at(`#/brief/101?${data}&memo=first-unlettered`);
      await press("1", "2", "Enter");
      const waiting = await row();
      check("«Done today» has the letters of an answer by numbers", waiting.includes(say("brief-done-choice", { outcome: "option", choice: "2: A; 3: B" })), waiting);
      if (language === "en") {
        await page.waitFor(`document.querySelector('.qrow-done[data-done="101"]')?.dataset.state === "written"`, 12_000).catch(() => {});
        await page.evaluate(`location.hash = "#/console", true`);
        await sleep(300);
        const later = await row();
        check("and still has them once it is written and the brief is read again", later.includes("2: A; 3: B") && later.includes(say("brief-done-written")), later);
      }
      await at(`#/brief/101?${data}`);
      await press("2");
      await click(say("memo-discard", { choice: "B" }));
      const gone = await row();
      check("«Done today» says both the letter and the discard", gone.includes(say("brief-done-choice", { outcome: "discard_option", choice: "B" })), gone);

      // An option of more than 120 characters, with one question.
      const long = await start(101, "&memo=long-option");
      const title = memos["long-option"]?.questions[0].options[0].title ?? "";
      check("an option of 120 characters is whole in a memo of one question", title.length >= 120 && long.options[0] === `A) ${title}` && !long.options[0].includes("…"), long.options[0] ?? "");

      // Retry pressed twice: the second answer of the tracker keeps what was answered after the first.
      for (const second of ["held", "failing"]) {
        const [, kept] = await twice(second);
        check(`Retry pressed twice: the second read (${second}) keeps the answer given after the first`, kept.chosen === "A" && kept.why === "it holds" && kept.radios === 4, { chosen: kept.chosen, why: kept.why, radios: kept.radios });
      }
    }

    // The controls, in English: each check on a page that must fail it.
    await at("#/brief/102?data=demo&lang=en&proposal=long");
    await page.evaluate(`[...document.querySelectorAll(".memo-whole")].forEach((node) => (node.open = false)), true`);
    const closedCaught = !(await read()).shown;
    await page.resize(1024, 300);
    const short = await at("#/brief/102?data=demo&lang=en&proposal=long");
    const shortCaught = short.shown && !short.first;
    await page.resize(1440, 900);
    const [given, moved] = await twice("moved");
    const movedCaught = given.chosen === "A" && given.why === "it holds" && moved.chosen === null && moved.why === "";

    const failed = results.filter(([, ok]) => !ok);
    console.log(`checks: ${results.length}, failed: ${failed.length}`);
    for (const [name, , detail] of failed) console.log(`  ${name}: ${detail.slice(0, 600)}`);
    console.log(`negative control, the text closed: ${closedCaught ? "caught" : "NOT CAUGHT"}`);
    console.log(`negative control, a window too short for the text's first line: ${shortCaught ? "caught" : "NOT CAUGHT"}`);
    console.log(`negative control, a second read that finds another version drops the answer: ${movedCaught ? "caught" : "NOT CAUGHT"}`);
    const newErrors = page.consoleErrors.slice(errors);
    console.log(`errors in the console: ${newErrors.length}`);
    for (const error of [...new Set(newErrors)].slice(0, 10)) console.log(`  ${error}`);
    return failed.length === 0 && closedCaught && shortCaught && movedCaught && newErrors.length === 0;
  },
};

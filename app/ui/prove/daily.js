// The story of the dailies (#965), in both languages. Every task closed has its title beside its number, as text and in the
// core's order; past ten the others come with one gesture, by the keys alone, and the focus stays where it was. After the
// story, what the brief warns of: the cycle and the dependencies read in part, in the brief's own words, and how many
// project folders are to be fixed, one a project whatever its warnings (#966), with the way to the brief. With nothing wrong
// there is no line, and with that check not done the line says so. The story and the queue never wait for it, and the queue
// does not move when it answers.
// The negative controls: the numbers alone, as before; every task there from the start; the warnings counted in place of
// the folders; no word of the check not done.
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { speaker } from "./messages.js";
import { open, show } from "./views.js";

/** The story as a person sees it: a task within a closed detail is not there. */
const READ = `(() => {
  const text = (node) => (node?.textContent ?? "").replace(/\\s+/g, " ").trim();
  const story = document.querySelector(".daily-story");
  const folders = story.querySelector("[data-folders]");
  const on = document.activeElement;
  const title = (row) => row.querySelector(".daily-closed-title");
  return {
    said: text(story.querySelector(".daily-project li > span")),
    tasks: [...story.querySelectorAll("[data-closed-task]")].filter((row) => row.checkVisibility()).map((row) => [Number(row.dataset.closedTask), text(title(row))]),
    markup: [...story.querySelectorAll(".daily-closed-title *")].length,
    others: [...story.querySelectorAll("summary")].map(text),
    warnings: [...story.querySelectorAll(".warnings li")].map(text),
    folders: [folders.dataset.folders, text(folders), folders.querySelector("a")?.getAttribute("href") ?? null],
    queue: document.querySelector(".daily-queue").getBoundingClientRect().top,
    items: document.querySelectorAll("[data-daily-item]").length,
    focus: on.closest("[data-closed-task]")?.dataset.closedTask ?? on.tagName,
  };
})()`;

const equal = (found, wanted, name) => (JSON.stringify(found) === JSON.stringify(wanted) ? [] : [`${name}: ${JSON.stringify(found)} for ${JSON.stringify(wanted)}`]);

export const daily = {
  browser: true,
  async run({ ui, page, harness }) {
    const errors = page.consoleErrors.length;
    const { many } = JSON.parse(readFileSync(join(ui, "harness/daily.json"), "utf8"));
    const checks = [];
    const controls = [];
    const read = () => page.evaluate(READ);
    await open(page, harness, "#/daily?data=demo&lang=en");

    for (const language of ["en", "it"]) {
      const say = speaker(ui, language);
      const check = (name, wrong) => checks.push([`${language}: ${name}`, wrong]);
      const at = async (query) => {
        await show(page, `#/daily?data=${query}&lang=${language}`);
        return read();
      };

      /** `count` tasks closed, the first `shown` of them there, and what the way to the others says. */
      const closed = (seen, count, shown) => [
        ...equal(seen.said, `${say("daily-closed", { n: count })}:`, "how many"),
        ...equal(seen.tasks, many.slice(0, shown).map(({ number, title }) => [number, title]), "the tasks"),
        ...equal(seen.markup, 0, "elements in the titles"),
        ...equal(seen.others, count > 10 ? [say("daily-closed-others", { n: count - 10 })] : [], "the way to the others"),
      ];
      for (const count of [10, 11]) check(`${count} closed`, closed(await at(`demo&closed=${count}`), count, 10));
      check("12 closed: ten of them, each with its title", closed(await at("demo&closed=12"), 12, 10));
      await page.evaluate(`document.querySelectorAll("[data-closed-task] button")[8].focus()`);
      await page.press("Tab");
      const reached = await read();
      await page.press("Enter");
      const all = await read();
      await page.press("Tab");
      check("the others with Tab and Enter, and the focus goes on from there", [
        ...equal([reached.focus, reached.tasks.length], ["SUMMARY", 10], "Tab after the tenth"),
        ...closed(all, 12, 12),
        ...equal([all.focus, (await read()).focus], ["SUMMARY", String(many[10].number)], "the focus after Enter, then after Tab"),
      ]);
      controls.push(["every task there from the start", closed(all, 12, 10)]);
      await page.evaluate(`document.querySelectorAll(".daily-closed-title").forEach((title) => title.remove())`);
      controls.push(["the numbers alone", closed(await read(), 12, 12)]);

      const line = (id, args) => `${say(id, args)} ${say("daily-to-brief")}`;
      const plan = [say("brief-cycle", { reason: "#131, #132" }), say("brief-truncated", { reason: "#140" })];
      const toFix = ["ready", line("daily-warn-dossiers", { n: 2 }), "#/brief"];
      const after = (seen, warnings, folders) => [...equal(seen.warnings, warnings, "the plan"), ...equal(seen.folders, folders, "the folders")];
      check("a cycle, a dependency read in part and two folders: three lines", after(await at("demo"), plan, toFix));
      const warned = await at("demo&branches=1");
      check("three warnings on two projects: two folders", after(warned, plan, toFix));
      controls.push(["a folder for each warning", after(warned, plan, ["ready", line("daily-warn-dossiers", { n: 3 }), "#/brief"])]);
      check("nothing wrong: no line", after(await at("one"), [], ["ready", "", null]));
      const unchecked = ["failed", line("daily-warn-unchecked"), "#/brief"];
      check("the folders not checked: the line says so", after(await at("demo&machine=error"), plan, unchecked));
      await page.evaluate(`document.querySelector("[data-folders]").replaceChildren()`);
      controls.push(["no word of the check not done", after(await read(), plan, unchecked)]);

      for (const [data, warnings, folders] of [["demo", plan, toFix], ["one", [], ["ready", "", null]]]) {
        const before = await at(`${data}&machine=hold`);
        await page.evaluate("window.harnessRelease()");
        await page.waitFor(`document.querySelector("[data-folders]").dataset.folders !== "checking"`, 3_000).catch(() => {});
        const answered = await read();
        check(`${data}: the story and the queue are there before the check answers, and do not move`, [
          ...after(before, warnings, ["checking", say("daily-warn-checking"), null]),
          ...(before.tasks.length > 0 && before.items > 0 ? [] : ["no story or no queue"]),
          ...after(answered, warnings, folders),
          ...equal(answered.queue, before.queue, "the queue's place"),
        ]);
      }
    }

    const news = page.consoleErrors.slice(errors);
    if (news.length > 0) checks.push(["no error in the browser's console", news]);
    const missed = controls.filter(([, wrong]) => wrong.length === 0);
    console.log(`negative controls: ${missed.length === 0 ? `all ${controls.length} caught` : `NOT CAUGHT ${missed.map(([name]) => name).join("; ")}`}`);
    const failed = checks.filter(([, wrong]) => wrong.length > 0);
    for (const [name, wrong] of failed) console.log(`FAIL ${name}: ${wrong.join("; ")}`);
    console.log(`${checks.length - failed.length} of ${checks.length} checks passed`);
    return failed.length === 0 && missed.length === 0;
  },
};

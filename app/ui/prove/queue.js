// What is in the queue once the owner answered or deferred (#968), pressed as a person would on the harness whose tracker
// moves (harness/decisions.ts). An answer is the answer to one question: at the next read a task that asks another one is
// back in the brief's queue with its new options, a Proposal approved whose work stopped on a Decision too, the counts
// count them, and the answer of before stays in «Done today»; the dailies already open stay as they opened, and the next
// ones ask. An answer written while the brief was being read does not come back with that read. A deferral undone in its
// seconds leaves nothing; kept, it outlives a restart that day, with its due date, and the dailies' note says it is
// deferred; at midnight the task is back and the day's rows go, with the app left on and with nothing read again, and
// after a restart. A language changed with an option chosen sends the same letter (#439/D13), and so does one changed
// during the seconds. The negative control is the page as it was before, whose decisions hold for as long as it lives: it
// must not bring the question back.
import { messages } from "./messages.js";
import { all, find, focus } from "./roles.js";

const DAY = 86_400_000;

/** The page as the checks read it: the brief's queue and its counts, «Done today», the dailies' items. */
const READ = `(() => {
  const text = (node) => (node?.textContent ?? "").replace(/\\s+/g, " ").trim();
  const groups = [...document.querySelectorAll("section.qgroup")].filter((group) => group.querySelector('li[data-section="waiting_on_owner"]'));
  return {
    queue: [...document.querySelectorAll('li[data-section="waiting_on_owner"]')].map((row) => Number(row.dataset.number)),
    counted: groups.reduce((sum, group) => sum + Number(text(group.querySelector(".count"))), 0),
    title: text(document.querySelector(".titlerow-sub")),
    done: Object.fromEntries([...document.querySelectorAll(".qrow-done")].map((row) => [row.dataset.done, row.dataset.state + " " + text(row)])),
    dailies: Object.fromEntries([...document.querySelectorAll("[data-daily-item]")].map((row) => [row.dataset.dailyItem, row.dataset.state])),
    asked: text(document.querySelector(".memo-question")),
    held: text(document.querySelector(".memo-held")),
  };
})()`;

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

let loads = 0;

export const queue = {
  browser: true,
  async run({ ui, page, harness }) {
    const en = messages(ui, "en");
    const errors = page.consoleErrors.length;
    const results = [];
    const check = (name, ok, detail = "") => results.push([name, ok, typeof detail === "string" ? detail : JSON.stringify(detail)]);
    const settled = (route) => page.waitFor(`document.documentElement.dataset.settled === ${JSON.stringify(route)}`, 8_000);
    /** The app started at `route`: a page loaded anew, whose memory is gone. */
    const start = async (route) => {
      loads += 1;
      await page.goto(`${harness}?queue=${loads}${route}`);
      await settled(route);
    };
    const to = async (route) => {
      await page.evaluate(`location.hash = ${JSON.stringify(route)}, true`);
      await settled(route);
    };
    /** The brief read again: another section, then back. */
    const reread = async () => {
      await to("#/console");
      await to("#/brief");
      return page.evaluate(READ);
    };
    const press = async (role, name) => {
      const node = await find(page, role, name);
      if (!node) throw new Error(`no ${role} ${name}`);
      await focus(page, node);
      await page.press("Enter");
    };
    const radios = async () => (await all(page, "radio")).map((node) => node.name);
    const speak = async (from, key, language) => {
      await focus(page, await find(page, "radio", from));
      await page.press(key);
      await page.waitFor(`document.documentElement.lang === "${language}"`, 3_000);
    };
    await page.send("Accessibility.enable");

    // The language under a memo with B chosen and not confirmed, then Enter.
    await start("#/speaking?data=demo&lang=it");
    await page.press("2");
    const before = await radios();
    await page.evaluate(`window.harnessSpeak("en"), true`);
    await page.waitFor(`document.querySelector("#memo-options")?.textContent === ${JSON.stringify(en["memo-options"])}`, 3_000);
    const chosen = (await all(page, "radio")).find((node) => node.checked === "true")?.name ?? "";
    await page.press("Enter");
    await page.waitFor(`(window.harnessDecided ?? []).length > 0`, 3_000).catch(() => {});
    const letter = await page.evaluate(`JSON.stringify((window.harnessDecided ?? []).map((request) => request.option))`);
    check("another language with an option chosen and not confirmed: the same letter is sent", before.at(-1) !== en["memo-other"] && chosen.startsWith("B)") && letter === '["B"]', { other: before.at(-1), chosen, letter });

    // The dailies closed while a deferral could still be undone: their note has it, so it is kept, and `z` finds nothing.
    await start("#/daily/104?data=demo&lang=en&disk=late");
    await page.press("r");
    await to("#/daily");
    await page.evaluate(`document.querySelector("button[data-close]").click(), true`);
    await page.waitFor(`!!document.querySelector("[data-closed]")`, 3_000);
    await page.press("z");
    const late = await page.evaluate(`JSON.stringify([window.harnessDeferred.length, document.querySelector(".daily-note pre").textContent.includes("- #104 deferred"), document.querySelector(".corner-top").innerText.includes(${JSON.stringify(en["toast-undo-none"])})])`);
    check("the dailies closed in a deferral's seconds: the note has it, and it is no longer undone", late === "[1,true,true]", late);

    // One evening's work: the dailies open, then 101 is answered B, 102 approved and 104 deferred in the brief.
    await start("#/daily?data=demo&lang=en&disk=day&then=101:ask,102:none");
    const opened = (await page.evaluate(READ)).dailies;
    await to("#/brief");
    const first = await page.evaluate(READ);
    await to("#/brief/101");
    await page.press("2");
    await page.press("Enter");
    await settled("#/brief/102");
    await press("button", en["proposal-approve"]);
    await settled("#/brief/103");
    await to("#/brief/104");
    await page.press("r");
    await page.press("z");
    await page.waitFor(`!document.querySelector('[data-toast][data-number="104"]')`, 3_000);
    const undone = await page.evaluate(`JSON.stringify([window.harnessDeferred, sessionStorage.getItem("day")])`);
    await to("#/brief/104");
    await page.press("r");
    await page.waitFor(`!!document.querySelector('[data-toast][data-number="104"]')`, 3_000);
    // The language changes, and back, while the three wait.
    await to("#/settings");
    await speak(en["language-self"], "ArrowUp", "it");
    await speak(messages(ui, "it")["language-self"], "ArrowDown", "en");
    await to("#/brief");
    await page.waitFor(`(window.harnessDecided ?? []).length === 2 && window.harnessDeferred.length === 1`, 12_000).catch(() => {});
    const sent = JSON.parse(await page.evaluate(`JSON.stringify([window.harnessDecided.map((r) => [r.task_ref, r.decision, r.option]), window.harnessDeferred])`));
    check("«Defer» undone in its seconds: nothing kept, nothing asked of the core", undone === "[[],null]", undone);
    check("after the seconds each is sent once, in whatever language: 101 with B, and the deferral with the version shown", same(sent, [[[101, "answer", "B"], [102, "approve", null]], [[104, "68".padStart(64, "0")]]]), sent);

    const after = await reread();
    check("the next read: 101 and 102, which ask again, are back in the queue; 104, deferred, is not", first.queue.includes(104) && same(after.queue, first.queue.filter((number) => number !== 104)), { first: first.queue, after: after.queue });
    check("the counts count them, and the line under the title the same tasks", after.counted === 7 && first.title.startsWith("8 ") && after.title.startsWith("7 "), { counted: after.counted, title: after.title });
    check("«Done today» keeps the answers of before, and the deferral with its due date", /^written .*\bB\b/.test(after.done[101] ?? "") && (after.done[102] ?? "").startsWith("written ") && /^deferred .*(Dec 20|20 Dec)/.test(after.done[104] ?? "") && after.done[104].includes(en["brief-done-deferred"]), after.done);
    await to("#/brief/101");
    const again = { ...(await page.evaluate(READ)), radios: await radios() };
    check("its memo offers the options of now", again.held === "" && again.asked.startsWith("The layout is in") && again.radios.length === 3 && again.radios[1].startsWith("C) send them"), again.radios);
    await to("#/brief/102");
    const stopped = { ...(await page.evaluate(READ)), radios: await radios() };
    check("a Proposal approved and stopped on a Decision with no memo is answered in words", stopped.held === "" && stopped.radios.length === 1 && !(await find(page, "button", en["proposal-approve"])), stopped.radios);

    await to("#/daily");
    const still = (await page.evaluate(READ)).dailies;
    check("the dailies open since before stay as they opened: 101 and 102 answered, 104 deferred", opened[101] === "waiting" && still[101] === "written" && still[102] === "written" && still[104] === "deferred", still);
    await page.evaluate(`document.querySelector("button[data-close]").click(), true`);
    await page.waitFor(`!!document.querySelector("[data-closed]")`, 3_000);
    const note = await page.evaluate(`document.querySelector(".daily-note pre").textContent`);
    check("their note says 104 is deferred", note.includes("- #104 deferred") && note.includes("- #101 answered"), note.replace(/\n/g, " "));
    // The dailies are dated to the second: the next ones open in a second after the answers'.
    await new Promise((resolve) => setTimeout(resolve, 1_100));
    await press("button", en["daily-new"]);
    await page.waitFor(`!!document.querySelector("[data-daily-item]")`, 3_000);
    const next = (await page.evaluate(READ)).dailies;
    check("the next dailies ask 101 and 102", next[101] === "waiting" && next[102] === "waiting" && next[104] === "deferred", next);

    // Restarted the same day; then midnight with the app on, and restarted the day after.
    await start("#/brief?data=demo&lang=en&disk=day&then=101:ask,102:none");
    const restarted = await page.evaluate(READ);
    check("restarted the same day: 104 is still out of the queue, and in «Done today» with its due date", same(restarted.queue, after.queue) && /^deferred .*(Dec 20|20 Dec)/.test(restarted.done[104] ?? ""), restarted.done[104]);
    await to("#/daily");
    check("and deferred in the dailies", (await page.evaluate(READ)).dailies[104] === "deferred");
    await to("#/brief");
    const reads = `window.harnessOuter.filter((call) => call === "load").length`;
    const asked = await page.evaluate(reads);
    const tomorrow = `Date.now = ((now) => () => now() + ${DAY})(Date.now.bind(Date));`;
    await page.evaluate(`${tomorrow} true`);
    await page.waitFor(`!!document.querySelector('li[data-section="waiting_on_owner"][data-number="104"]')`, 8_000).catch(() => {});
    const morning = await page.evaluate(READ);
    const gone = (done) => [101, 102, 104].every((number) => done[number] === undefined);
    check("the day after with the app on: 104 is back and yesterday's rows are gone, with nothing read again", same(morning.queue, first.queue) && gone(morning.done) && (await page.evaluate(reads)) === asked, { queue: morning.queue, done: Object.keys(morning.done) });
    const { identifier } = await page.send("Page.addScriptToEvaluateOnNewDocument", { source: tomorrow });
    await start("#/brief?data=demo&lang=en&disk=day&then=101:ask,102:none");
    const nextDay = await page.evaluate(READ);
    await page.send("Page.removeScriptToEvaluateOnNewDocument", { identifier });
    check("and restarted the day after", same(nextDay.queue, first.queue) && gone(nextDay.done), { queue: nextDay.queue, done: Object.keys(nextDay.done) });

    // The brief read while the answer was being written gives the task as it was; and the control, in the same seconds,
    // needs a page of its own: the one before #968.
    await start("#/brief/103?data=demo&lang=en&slow=2500");
    await page.waitFor(`document.querySelector("[data-memo]")?.dataset.memo === "ready"`, 5_000);
    await press("button", en["proposal-approve"]);
    await new Promise((resolve) => setTimeout(resolve, 6_300));
    await page.evaluate(`location.hash = "#/console", true`);
    await settled("#/console");
    await page.evaluate(`location.hash = "#/brief", true`);
    const during = await page.evaluate(`(window.harnessDecided ?? []).length`);
    await settled("#/brief");
    const crossed = await page.evaluate(READ);
    check("an answer written while the brief was being read does not come back with it", during === 0 && (await page.evaluate(`window.harnessDecided.length`)) === 1 && !crossed.queue.includes(103) && crossed.done[103]?.startsWith("written"), { during, queue: crossed.queue });

    await start("#/brief/101?data=demo&lang=en&then=101:ask&endless=1");
    await page.press("2");
    await page.press("Enter");
    await page.waitFor(`(window.harnessDecided ?? []).length > 0`, 12_000);
    const control = await reread();
    await to("#/brief/101");
    const options = await radios();
    const caught = !control.queue.includes(101) && options.length === 0;

    await page.evaluate(`sessionStorage.clear(), true`);
    for (const [name, ok, detail] of results) console.log(`${ok ? "ok " : "NO "} ${name}${detail ? `  → ${detail}` : ""}`);
    const failed = results.filter(([, ok]) => !ok).length;
    console.log(`queue checks: ${results.length}; failed: ${failed}`);
    console.log(`negative control, decisions that hold for as long as the app is on: ${caught ? "caught" : "NOT CAUGHT"} (queue ${JSON.stringify(control.queue)}, ${options.length} options)`);
    const newErrors = page.consoleErrors.slice(errors);
    console.log(`errors in the console: ${newErrors.length}`);
    for (const error of [...new Set(newErrors)].slice(0, 10)) console.log(`  ${error}`);
    return failed === 0 && caught && newErrors.length === 0;
  },
};

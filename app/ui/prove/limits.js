// The limits of every view: the UX prototype's prove-limits, on the views the app has. Each view and state, in
// it, en and the pseudo-locale, at three window sizes. A problem is what a person would see: content outside the
// window, a control cut by its box, text squeezed into a column, a raw value (undefined, NaN, [object), a
// parameter left in braces, markup that became elements. The negative control: the harness's control page,
// with a too wide element, a raw value and a parameter left in braces. The same parameter on the moment whose report is
// a reference to `{dati}` (#619): the reference passes, the catalog's word left in braces beside it does not. Then a long
// memo's options, all in the first screen at 1024x700 (#477), against the same memo with its fields first.
import { messages } from "./messages.js";
import { BRACES, open, show, VIEWS } from "./views.js";

const SIZES = [
  [1440, 900, "1440x900"],
  [1024, 700, "1024x700, the smallest window"],
  [720, 450, "720x450, 1440x900 at 200 %"],
];
const LANGUAGES = ["it", "en", "xx"];

const SCAN = `(() => {
  const found = [];
  const width = innerWidth;
  const name = (element) => element.tagName.toLowerCase() + (element.className ? "." + String(element.className).split(" ")[0] : "");
  const scroller = (element) => {
    for (let parent = element.parentElement; parent; parent = parent.parentElement) {
      if (/(auto|scroll|hidden)/.test(getComputedStyle(parent).overflowX)) return parent;
    }
    return null;
  };
  for (const element of document.querySelectorAll("#root *")) {
    const box = element.getBoundingClientRect();
    if (!box.width || !box.height) continue;
    const parent = scroller(element);
    const unscrolled = !parent || parent === document.body || parent === document.documentElement;
    if ((box.right > width + 1 || box.left < -1) && unscrolled) found.push("outside the window: " + name(element));
    if (parent && getComputedStyle(parent).overflowX === "hidden" && element.matches("button, a, input, select, textarea")) {
      const limit = parent.getBoundingClientRect();
      if (limit.width > 0 && box.right > limit.right + 1) found.push("a control cut by its box: " + name(element));
    }
  }
  for (const element of document.querySelectorAll("#root p, #root span, #root li, #root td, #root th, #root code")) {
    const text = element.textContent.trim();
    if (element.children.length || !text.includes(" ")) continue;
    const box = element.getBoundingClientRect();
    if (!box.width) continue;
    const line = parseFloat(getComputedStyle(element).lineHeight) || 18;
    const words = text.split(/\\s+/).length;
    if (words >= 4 && box.height / line >= words * 0.7 && box.width < 90) found.push("text squeezed into a column: " + text.slice(0, 30));
  }
  const text = document.getElementById("root").innerText;
  for (const raw of ["undefined", "NaN", "[object"]) if (text.includes(raw)) found.push("a raw value on screen: " + raw);
  // A parameter left in braces is the catalog's: text from others (data-raw), such as a reference to \`{dati}\` in the
  // story as text, is left out, as the catalog's proof leaves it out.
  const others = [...document.querySelectorAll("#root [data-raw]")];
  const displays = others.map((element) => element.style.display);
  for (const element of others) element.style.display = "none";
  const ours = document.getElementById("root").innerText;
  others.forEach((element, i) => (element.style.display = displays[i]));
  if (/\\{\\s*\\$?[\\w-]+\\s*\\}/.test(ours)) found.push("a parameter left in braces");
  if (document.querySelector("#root script, #root img, #root iframe, #root svg, #root style, #root form")) found.push("markup that became elements");
  return [...new Set(found)];
})()`;

/** The memo's radios, and how many end below the window with nothing scrolled. */
const OPTIONS = `(() => {
  for (const element of document.querySelectorAll("main, .screen")) element.scrollTop = 0;
  scrollTo(0, 0);
  const radios = [...document.querySelectorAll(".memo-options input[type=radio]")];
  return { count: radios.length, below: radios.filter((radio) => radio.closest("label").getBoundingClientRect().bottom > innerHeight).length };
})()`;

export const limits = {
  browser: true,
  async run({ ui, page, harness }) {
    const errors = page.consoleErrors.length;
    const failures = [];
    let checked = 0;
    await open(page, harness, `${VIEWS[0]}&lang=it`);
    for (const [width, height, label] of SIZES) {
      await page.resize(width, height);
      for (const language of LANGUAGES) {
        for (const view of VIEWS) {
          const route = `${view}&lang=${language}`;
          await show(page, route);
          for (const problem of await page.evaluate(SCAN)) failures.push(`${label} · ${language} · ${view} · ${problem}`);
          checked += 1;
        }
      }
    }

    await page.resize(1440, 900);
    await show(page, "#/brief?data=demo&lang=en");
    const started = Date.now();
    await show(page, "#/brief?data=huge&lang=en");
    const drawn = Date.now() - started;
    const rows = await page.evaluate(`document.querySelectorAll("li[data-number]").length`);

    // The memo's options in the first screen at the smallest window (#477): every option of a long memo, unscrolled,
    // in both languages. The control: the same memo with its fields first (memo=late) must push options below.
    await page.resize(1024, 700);
    const firstScreen = {};
    for (const route of ["#/brief/104?data=demo&lang=it", "#/brief/104?data=demo&lang=en", "#/brief/104?data=demo&lang=en&memo=late"]) {
      await show(page, route);
      firstScreen[route] = await page.evaluate(OPTIONS);
    }
    const [inItalian, inEnglish, late] = Object.values(firstScreen);
    const optionsFirst = [inItalian, inEnglish].every((seen) => seen.count === 4 && seen.below === 0);
    const lateCaught = late.count === 4 && late.below > 0;

    // The moment with braces of its own (#619), in both languages: they are on the screen and are no problem; then one of
    // its own words, a message of the catalog put back as the catalog writes it, with its parameter still in braces.
    const inBraces = [];
    for (const language of ["it", "en"]) {
      await show(page, `#/moviola/${BRACES}?data=demo&lang=${language}`);
      const theirs = await page.evaluate(`document.querySelector("aside.frame[data-moment]").innerText.includes("{dati}/")`);
      const before = await page.evaluate(SCAN);
      const raw = messages(ui, language)["moviola-task-closes"];
      await page.evaluate(`document.querySelector(".frame-work > p").textContent = ${JSON.stringify(raw)}, true`);
      const after = await page.evaluate(SCAN);
      inBraces.push({ language, theirs, before, after });
    }
    const bracesTold = inBraces.every(({ theirs, before, after }) => theirs && before.length === 0 && after.join() === "a parameter left in braces");

    await show(page, "#/control?data=planted&lang=en");
    const control = await page.evaluate(SCAN);
    const planted = ["outside the window", "a raw value on screen: undefined", "a parameter left in braces"];
    const missed = planted.filter((kind) => !control.some((problem) => problem.startsWith(kind)));

    console.log(`combinations checked: ${checked} (${SIZES.length} windows, ${LANGUAGES.length} languages, ${VIEWS.length} views and states)`);
    console.log(`the brief of 1,284 tasks: ${rows} rows drawn in ${drawn} ms`);
    console.log(`problems: ${failures.length}`);
    console.log(`a long memo at 1024x700, its options in the first screen: ${optionsFirst ? "yes" : "NO"} ${JSON.stringify(firstScreen)}`);
    console.log(`negative control, the same memo with its fields first: ${lateCaught ? "caught" : "NOT CAUGHT"}`);
    for (const failure of failures.slice(0, 40)) console.log(`  ${failure}`);
    console.log(`negative control, ${planted.length} planted mistakes: ${missed.length === 0 ? "all caught" : `missed ${JSON.stringify(missed)}`} ${JSON.stringify(control)}`);
    console.log(`negative control, a parameter left in braces beside a reference to {dati}: ${bracesTold ? "caught, and the reference alone is not" : `NOT TOLD APART ${JSON.stringify(inBraces)}`}`);
    const newErrors = page.consoleErrors.slice(errors);
    console.log(`errors in the console: ${newErrors.length}`);
    for (const error of [...new Set(newErrors)].slice(0, 10)) console.log(`  ${error}`);
    return failures.length === 0 && missed.length === 0 && bracesTold && newErrors.length === 0 && rows === 1284 && optionsFirst && lateCaught;
  },
};

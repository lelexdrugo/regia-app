// The first project (#846), in Chrome on the harness: from the setup's last step to the session, with the mouse and with
// the keyboard alone. What will be created and where is on the page before the system's window asks; without its yes
// nothing is written, and the answers stay. A run that stops says what is there and what is not, and goes on without
// writing anything twice. With a project there already the way out is «Leave an idea», its box on; a desk no project can
// have is said, with the way to change it; in the guided demo the screen is not reached, and asks the core nothing. The
// controls: a core that writes on the look is caught by the count of the writes before the yes; the walk with the window
// saying no never reaches the session; and the plan's words without the folder fail the check of the page.
import { messages } from "./messages.js";
import { find, focused, named } from "./roles.js";

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

let loads = 0;
async function fresh(page, harness, route) {
  loads += 1;
  await page.goto(`${harness}?first=${loads}${route}`);
  await page.waitFor(`document.documentElement.dataset.settled === ${JSON.stringify(route)}`);
}

const hash = (page) => page.evaluate("location.hash");
const asked = async (page) => JSON.parse(await page.evaluate("JSON.stringify(window.harnessFirst ?? [])"));
const writes = async (page) => (await page.evaluate("JSON.stringify(window.harnessFirstWrites ?? [])")).replace(/"/g, "");
const ended = (page) => page.evaluate(`document.querySelector("[data-first-ended]")?.dataset.firstEnded ?? null`);
const marks = (page) => page.evaluate(`[...document.querySelectorAll("[data-first-ended] [data-done]")].map((row) => row.dataset.done).join(" ")`);
const plan = (page) => page.evaluate(`document.querySelector(".first-plan")?.innerText.replace(/\\s+/g, " ") ?? ""`);
const typed = (page) => page.evaluate(`["work", "delegate", "name"].map((id) => document.getElementById("first-" + id)?.value ?? "").join("|")`);
const RING = `(() => { const active = document.activeElement; if (!active || active === document.body) return false; const style = getComputedStyle(active); return active.matches(":focus-visible") && style.outlineStyle !== "none" && parseFloat(style.outlineWidth) >= 2; })()`;

const ANSWERS = ["A newsletter for the neighbourhood, one page a month", "The calls to the shops", "Il Cortile"];

/** Tab until the focus is on the control `wanted` recognizes; its name, how many Tabs, whether its ring shows. */
async function tabTo(page, wanted) {
  for (let tabs = 0; tabs < 30; tabs += 1) {
    const node = await focused(page);
    if (node && wanted(node)) return { node, tabs, ring: await page.evaluate(RING) };
    await page.press("Tab");
  }
  return null;
}

const is = (role, name) => (node) => node.role === role && node.name === name;

/** The three answers typed and the start pressed with the keyboard alone, from the screen's heading. */
async function keys(page, words) {
  const stops = [];
  const fields = [words["first-work"], `${words["first-delegate"]} (${words["first-optional"]})`, `${words["first-name"]} (${words["first-optional"]})`];
  for (const [index, name] of fields.entries()) {
    const stop = await tabTo(page, is("textbox", name));
    if (!stop) return { stops, missed: name };
    stops.push(stop);
    await page.send("Input.insertText", { text: ANSWERS[index] });
  }
  const start = await tabTo(page, is("button", words["first-start"]));
  if (!start) return { stops, missed: words["first-start"] };
  stops.push(start);
  await page.press("Enter");
  await sleep(200);
  return { stops, missed: null };
}

/** Writes the answers in the fields as typing does, and presses the primary. */
async function quick(page, work = ANSWERS[0]) {
  await page.evaluate(`(() => { const field = document.getElementById("first-work"); field.value = ${JSON.stringify(work)}; field.dispatchEvent(new Event("input", { bubbles: true })); })()`);
  await sleep(50);
  await page.evaluate(`document.querySelector("button[data-primary]").click()`);
  await sleep(200);
}

/** What the page must name before anything is created: the tracker, the project, the folder and the Inbox. */
const NAMED = ["example/tracker", "«desk»", "C:\\Users\\anna\\regia\\desk", "Inbox"];
const unnamed = (text) => NAMED.filter((word) => !text.includes(word));

export const first = {
  browser: true,
  async run({ ui, page, harness }) {
    const errors = page.consoleErrors.length;
    await page.send("Accessibility.enable");
    await page.send("DOM.enable");
    await page.send("DOM.getDocument", { depth: 0 });
    const results = [];
    const check = (name, ok, detail = "") => results.push([name, ok, detail]);
    const base = "data=demo&lang=en";
    const en = messages(ui, "en");

    // The way out sits beside the control room's, which stays the primary, and only once every step is done.
    await fresh(page, harness, `#/setup/finish?${base}&done=yes`);
    const primary = await page.evaluate(`document.querySelector("[data-primary]")?.innerText.trim()`);
    const link = await find(page, "link", en["first-open"]);
    check("the last step offers the first project, and the control room stays its primary", link !== undefined && primary === en["setup-finish-go"], `${named(link)} · primary ${primary}`);
    await page.evaluate(`document.querySelector("[data-first-open]")?.click()`);
    await page.waitFor(`document.querySelector("[data-first-standing]") !== null`, 5000).catch(() => {});
    const heading = await focused(page);
    check("it opens in the setup's room, the focus on its heading", (await hash(page)) === "#/setup/first" && heading?.name === en["first-title"], `${await hash(page)} · ${named(heading)}`);
    await fresh(page, harness, `#/setup/finish?${base}`);
    check("not before the steps are done", (await find(page, "link", en["first-open"])) === undefined);

    // Before the yes: what will be created and where, nothing written, and no start without an answer.
    for (const language of ["en", "it"]) {
      const words = messages(ui, language);
      await fresh(page, harness, `#/setup/first?data=demo&lang=${language}&confirm=yes`);
      const missing = unnamed(await plan(page));
      check(`${language}: the page names the tracker, the project, the folder and the Inbox before anything is asked`, missing.length === 0 && (await writes(page)) === "[]", missing.join(", "));
      await page.evaluate(`document.querySelector("button[data-primary]").click()`);
      await sleep(50);
      check(`${language}: without the first answer nothing starts`, (await asked(page)).every((step) => step.kind === "look"), words["first-work-empty"]);
      // The whole way with Tab and the keys alone.
      await page.evaluate(`document.querySelector("h1").focus()`);
      const walk = await keys(page, words);
      const steps = await asked(page);
      const sent = JSON.stringify(steps.at(-1));
      check(`${language}: with the keyboard alone, from the heading to the session`, walk.missed === null && (await hash(page)) === "#/session/9?from=brief", `${walk.missed ?? walk.stops.map((stop) => stop.tabs).join(" ")} · ${await hash(page)}`);
      check(`${language}: a ring on every stop`, walk.stops.length === 4 && walk.stops.every((stop) => stop.ring));
      check(`${language}: the core gets the three answers as they are, and no path`, sent === JSON.stringify({ kind: "start", work: ANSWERS[0], delegate: ANSWERS[1], name: ANSWERS[2] }), sent);
      check(`${language}: one project, one folder, one idea`, (await writes(page)) === "[project,folder,idea]", await writes(page));
    }

    // The window says no: nothing written, the answers still there, the focus on what happened.
    await fresh(page, harness, `#/setup/first?${base}`);
    await page.evaluate(`document.querySelector("h1").focus()`);
    await keys(page, en);
    const no = { end: await ended(page), writes: await writes(page), kept: await typed(page), at: await hash(page) };
    const onOutcome = await page.evaluate(`document.activeElement?.id === "first-outcome"`);
    check("a no writes nothing, keeps the answers and says so where the focus is", no.end === "declined" && no.writes === "[]" && no.kept === ANSWERS.join("|") && onOutcome, `${no.end} · ${no.writes} · ${no.kept}`);
    await page.evaluate(`location.hash = "#/setup/finish"`);
    await sleep(200);
    await page.evaluate(`location.hash = "#/setup/first"`);
    await sleep(300);
    check("a way back to the last step and here again loses no word", (await typed(page)) === ANSWERS.join("|"), await typed(page));

    // Stopped at each point: what is there, what is not, and the same button goes on from there.
    for (const [stop, wanted, before] of [
      ["project", "false false false", "[]"],
      ["folder", "true false false", "[project]"],
      ["idea", "true true false", "[project,folder]"],
    ]) {
      await fresh(page, harness, `#/setup/first?${base}&confirm=yes&stop=${stop}`);
      await quick(page);
      const at = { end: await ended(page), marks: await marks(page), writes: await writes(page) };
      const again = await find(page, "button", en["first-again"]);
      await page.evaluate(`document.querySelector("button[data-primary]").click()`);
      await sleep(200);
      check(`stopped before the ${stop}: it says what is there, and goes on without writing twice`, at.end === "stopped" && at.marks === wanted && at.writes === before && again !== undefined && (await writes(page)) === "[project,folder,idea]" && (await hash(page)) === "#/session/9?from=brief", `${at.marks} · ${at.writes} → ${await writes(page)}`);
    }

    // The folder is the core's to choose; one already on the tracker keeps its own.
    await fresh(page, harness, `#/setup/first?${base}`);
    await page.evaluate(`document.querySelector("[data-first-choose]").click()`);
    await sleep(100);
    const chosen = await page.evaluate(`document.querySelector(".first-path").innerText + " · " + document.querySelector("[data-setup-status]").textContent`);
    check("another folder, from the system's picker, is shown and said", chosen === `D:\\Work\\desk · ${en["first-folder-now"].replace("{ $path }", "D:\\Work\\desk")}`, chosen);
    await fresh(page, harness, `#/setup/first?${base}&first=there&host=1`);
    const there = await plan(page);
    check("a desk already there keeps its number and its folder, and the host's line is there", there.includes("#20") && there.includes("In Orca") && !(await page.evaluate(`!!document.querySelector("[data-first-choose]")`)), there.slice(0, 120));

    // Where it does not start: a project there, no desk, a desk no project can have, a tracker that does not answer.
    await page.goto(`${harness}?first=exists#/setup/first?${base}&first=exists`);
    await page.waitFor(`document.querySelector("[data-idea='ready']") !== null`, 5000).catch(() => {});
    const handed = await page.evaluate(`JSON.stringify([location.hash, document.querySelector(".idea-discuss input")?.checked, document.querySelector(".idea-handed")?.innerText])`);
    check("with a project there, «Leave an idea» opens with its box on and says why, and nothing is created", handed === JSON.stringify(["#/idea?from=setup", true, en["first-exists"]]) && (await writes(page)) === "[]", handed);
    for (const [kind, words] of [["nodesk", en["first-no-desk"]], ["unusable", en["first-desk-unusable"].replace("{ $desk }", "Desk_1")]]) {
      await fresh(page, harness, `#/setup/first?${base}&first=${kind}`);
      const said = await page.evaluate(`document.querySelector("[data-first-standing]")?.innerText`);
      const way = await find(page, "link", en["first-to-tracker"]);
      check(`${kind}: said, with the way to the tracker's step, and no start`, said === words && way !== undefined && !(await page.evaluate(`!!document.querySelector("[data-primary]")`)), said);
    }
    await fresh(page, harness, `#/setup/tracker?${base}&case=unusable`);
    const notice = await page.evaluate(`document.querySelector("[data-desk-unusable]")?.innerText + "|" + document.getElementById("setup-desk-id")?.value + "|" + JSON.stringify(window.harnessSetupReads)`);
    check("the tracker's step says it too, and waits for the owner's own name", notice === `${en["setup-desk-unusable"].replace("{ $desk }", "Desk_1")}||[null]`, notice);
    await fresh(page, harness, `#/setup/first?${base}&first=error`);
    check("a tracker that does not answer can be read again", (await find(page, "button", en["setup-retry"])) !== undefined);

    // Warnings are read before the session; the demo leaves the screen out.
    await fresh(page, harness, `#/setup/first?${base}&confirm=yes&warn=1`);
    await quick(page);
    check("a warning stays on the page, with the way to the session", (await ended(page)) === "done" && (await find(page, "link", en["idea-session"])) !== undefined && (await hash(page)).startsWith("#/setup/first"));
    await fresh(page, harness, `#/setup/first?${base}&tour=idea`);
    check("in the guided demo the first project is not reached, and asks nothing", (await page.evaluate(`!!document.querySelector(".first-plan, #first-work")`)) === false && (await asked(page)).length === 0);
    check("the demo's own bar is there", await page.evaluate(`!!document.querySelector("[data-demo-bar]")`));

    // The controls.
    await fresh(page, harness, `#/setup/first?${base}&first=eager`);
    const eager = (await writes(page)) !== "[]";
    const refused = no.at !== "#/session/9?from=brief";
    const bare = unnamed(there.replace(NAMED[2], "")).length > 0;
    const caught = eager && refused && bare;
    for (const [name, ok, detail] of results) console.log(`${ok ? "ok " : "NO "} ${name}${detail ? `  → ${detail}` : ""}`);
    const failed = results.filter(([, ok]) => !ok).length;
    console.log(`first project checks: ${results.length}; failed: ${failed}`);
    console.log(`negative control, a core that writes before the yes, the walk with the window saying no, a plan without its folder: ${caught ? "caught" : "NOT CAUGHT"} (${eager} ${refused} ${bare})`);
    const newErrors = page.consoleErrors.slice(errors);
    console.log(`errors in the console: ${newErrors.length}`);
    for (const error of [...new Set(newErrors)].slice(0, 10)) console.log(`  ${error}`);
    return failed === 0 && caught && newErrors.length === 0;
  },
};

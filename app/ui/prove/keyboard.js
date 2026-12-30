// The shell's keyboard, tried in Chrome on the harness (#475): the UX prototype's prove-keyboard, rewritten on roles
// and fixtures. Each case presses real keys and reads Chrome's accessibility tree, so it finds what a person
// reaches by its role and name, not by a class. The cases: g and a letter to each section, with the focus on its
// heading, and nothing with a modifier or a letter too late; the help on ? and away on Esc, with the focus back
// where it was; the help's words, those #439/D31 asked for among them, in both languages; the Tab order from the
// skip link, with a ring on every stop; the skip link; the settings changed with the arrow keys and saved; no
// transition under prefers-reduced-motion; the sidebar's quota in words, used and left (#439/D29); the moviola's
// search and moments (#487). The negative control: the same checks on the harness's control page, which has none
// of it, must fail, and so must the prototype's glossary against #439/D31's words and its "claude 6 %" against
// #439/D29, and / on the moviola's portfolio, which has no search. The guided setup (#483): the arrows on the
// principal in its services step, and the whole setup with Tab and Enter alone; its control, the same walk with the
// system's window saying no, must stop before the control room.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { format, messages } from "./messages.js";
import { all, find, focus, focused, named } from "./roles.js";

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

// Every section, «Leave an idea» among them (#924/V3); the brief last, where the checks after these start.
const GO = [
  ["m", "#/moviola", "Moviola"],
  ["c", "#/console", "Console"],
  ["s", "#/settings", "Settings: General"],
  ["d", "#/daily", "Dailies"],
  ["i", "#/idea", "Leave an idea"],
  ["b", "#/brief", "Brief"],
];

/** The words #439/D31 found missing from the help, those the app's first readers found unexplained (#949), and the two
 * the screens name most (#952), by their catalog ids. */
const D31 = ["decision", "memo", "chronicler", "idle", "project", "precheck", "session", "behalf", "proposal", "permissions", "tracker", "inbox"].map(
  (word) => `words-${word}-term`,
);

/** The terms of the UX prototype's help, in English: what the help had before. */
const PROTOTYPE = ["Gate", "Chain", "Unblocks", "Moviola", "Dailies", "Dossier", "Off the tracker", "Orchestrator", "Controller", "Worker", "Round", "Lock", "Fallback"];

/** The D31 words, as `catalog` spells them, that `terms` lacks. */
const lacking = (catalog, terms) => D31.map((id) => catalog[id]).filter((word) => !terms.includes(word));

const RING = `(() => {
  const element = document.activeElement;
  if (!element || element === document.body) return false;
  const style = getComputedStyle(element);
  return style.outlineStyle !== "none" && parseFloat(style.outlineWidth) >= 1;
})()`;

const hash = (page) => page.evaluate("location.hash");

/**
 * A real load: Page.navigate to an address that differs only after # does not reload the page, so each load has a
 * query of its own, which the harness does not read.
 */
let loads = 0;
async function fresh(page, harness, route) {
  loads += 1;
  await page.goto(`${harness}?load=${loads}${route}`);
  await page.waitFor(`document.documentElement.dataset.settled === ${JSON.stringify(route)}`);
}

/** g and a letter, then where the page went and what holds the focus. */
async function go(page, letter, modifiers = 0) {
  await page.press("g", modifiers);
  await page.press(letter, modifiers);
  await sleep(150);
  return { hash: await hash(page), focus: await focused(page) };
}

/** The help, as ? leaves it: the dialog, its terms and definitions, and the focus. */
async function help(page) {
  await page.press("?");
  await sleep(150);
  const dialog = (await all(page, "dialog"))[0];
  return {
    dialog,
    focus: await focused(page),
    terms: (await all(page, "term")).map((node) => node.name),
    definitions: (await all(page, "definition")).length,
  };
}

/** The first `count` stops of Tab from the top of the page. */
async function tabs(page, count) {
  await page.evaluate("document.activeElement?.blur(); window.getSelection()?.removeAllRanges(); true");
  const stops = [];
  for (let index = 0; index < count; index++) {
    await page.press("Tab");
    stops.push({ node: await focused(page), ring: await page.evaluate(RING) });
  }
  return stops;
}

/** Waits until the control `role` named `name` is in the page, and gives it; none after five seconds. */
async function reach(page, role, name) {
  for (let waited = 0; waited < 5_000; waited += 50) {
    const node = await find(page, role, name);
    if (node) return node;
    await sleep(50);
  }
  return undefined;
}

/**
 * The guided setup with the keyboard alone (#483): from `route`, for each control in turn, Tab until it holds the
 * focus (none when it already does), then Enter, then wait for the core. Each control pressed, with its Tabs and its
 * ring; where the walk ended; what the core was asked to run.
 */
async function keyWalk(page, harness, route, words) {
  await fresh(page, harness, route);
  const is = (role, name) => (node) => node?.role === role && node.name === name;
  const path = [
    is("link", words["setup-begin"]),
    is("link", words["setup-next"]),
    is("button", words["setup-github-recheck"]),
    is("link", words["setup-next"]),
    (node) => node?.role === "button" && node.name.startsWith("Create"),
    is("link", words["setup-next"]),
    is("button", words["setup-probes-refuse"]),
    is("link", words["setup-finish-go"]),
  ];
  const pressed = [];
  for (const wanted of path) {
    let node = await focused(page);
    let tabs = 0;
    while (!wanted(node) && tabs < 40) {
      await page.press("Tab");
      tabs += 1;
      node = await focused(page);
    }
    if (!wanted(node)) break;
    pressed.push({ name: node.name, tabs, ring: await page.evaluate(RING) });
    await page.press("Enter");
    await sleep(150);
    await page
      .waitFor(`!document.querySelector('.setup[data-setup="reading"]') && !document.querySelector('[aria-disabled="true"]')`, 5_000)
      .catch(() => {});
    await sleep(100);
  }
  return { pressed, end: await hash(page), runs: await page.evaluate("JSON.stringify(window.harnessSetupRuns)") };
}

export const keyboard = {
  browser: true,
  async run({ ui, page, harness }) {
    const catalogs = { en: messages(ui, "en"), it: messages(ui, "it") };
    const missing = (terms, language) => lacking(catalogs[language], terms);
    const errors = page.consoleErrors.length;
    await page.send("Accessibility.enable");
    const results = [];
    const check = (name, ok, detail = "") => results.push([name, ok, detail]);

    // g and a letter.
    await fresh(page, harness, "#/brief?data=demo&lang=en");
    for (const [letter, to, title] of GO) {
      const after = await go(page, letter);
      await page.waitFor(`document.documentElement.dataset.settled === ${JSON.stringify(to)}`, 5_000).catch(() => {});
      const heading = await focused(page);
      check(`g ${letter} opens ${to}, the focus on its heading`, after.hash === to && heading?.role === "heading" && heading.name === title, named(heading));
    }
    check("Ctrl+g Ctrl+m goes nowhere", (await go(page, "m", 2)).hash === "#/brief");
    await page.press("g");
    await sleep(1_400);
    await page.press("m");
    await sleep(150);
    check("g, then a letter after 1.2 s, goes nowhere", (await hash(page)) === "#/brief");

    // The help: ? opens it over the page, Esc closes it, the focus goes back.
    const opener = await find(page, "link", "Settings");
    await focus(page, opener);
    const opened = await help(page);
    const titled = opened.dialog?.name === catalogs.en["keys-title"];
    check("? opens the help, a modal dialog named Keyboard", opened.dialog?.modal === true && titled, named(opened.dialog));
    check("the focus is inside the help", opened.focus?.role === "button" && opened.focus.name === "Close", named(opened.focus));
    check("the help's words have their meanings", opened.terms.length > 0 && opened.terms.length === opened.definitions, `${opened.terms.length} terms, ${opened.definitions} definitions`);
    check("the help has #439/D31's words and #949's, in English", missing(opened.terms, "en").length === 0, JSON.stringify(missing(opened.terms, "en")));
    // The moviola's part (#487): the prototype's guide in the page, made again as the help's section.
    const signs = ["kinds", "health", "rings", "badges", "undeclared", "lanes", "playhead", "joint"].map((w) => catalogs.en[`moviola-word-${w}-term`]);
    const moviolaKeys = await page.evaluate(`[...document.querySelectorAll("dialog kbd")].map((k) => k.textContent)`);
    const partOk = signs.every((term) => opened.terms.includes(term)) && ["/", ", .", "← →", "Esc"].every((k) => moviolaKeys.includes(k))
      && (await all(page, "heading")).some((h) => h.name === catalogs.en["moviola-help-title"]);
    check("the help has the moviola's part: its keys and the signs of its stage", partOk, signs.filter((term) => !opened.terms.includes(term)).join(", "));
    await page.press("Escape");
    await sleep(150);
    const back = await focused(page);
    check("Esc closes the help", !(await find(page, "dialog")), "");
    check("the focus is back where it was", back?.role === "link" && back.name === "Settings", named(back));
    await fresh(page, harness, "#/brief?data=demo&lang=it");
    const inItalian = await help(page);
    const italianMissing = missing(inItalian.terms, "it");
    check("the help has #439/D31's words and #949's, in Italian", italianMissing.length === 0, JSON.stringify(italianMissing));
    await page.press("Escape");

    // Tab from the top: the skip link first, then the sidebar in order, a ring on every stop. The language is chosen
    // in the settings only (#824), so the sidebar ends with the help.
    await fresh(page, harness, "#/brief?data=demo&lang=en");
    const stops = await tabs(page, 9);
    const order = stops.map(({ node }) => named(node));
    const expected = ['link "Skip to content"', 'link "regia: go to the brief"', 'link "Brief"', 'link "Dailies"', 'link "Moviola"', 'link "Console"', 'link "Leave an idea"', 'link "Settings"', 'button "Help"'];
    check("Tab: the skip link, then the sidebar in order", expected.every((stop, index) => order[index] === stop), order.join(" · "));
    check("Tab: a visible ring on every stop", stops.every((stop) => stop.ring), stops.filter((stop) => !stop.ring).map(({ node }) => named(node)).join(", "));

    // The skip link leads to the screen's heading.
    await fresh(page, harness, "#/brief?data=demo&lang=en");
    await tabs(page, 1);
    await page.press("Enter");
    await sleep(100);
    const skipped = await focused(page);
    check("the skip link puts the focus on the screen's heading", skipped?.role === "heading" && skipped.name === "Brief", named(skipped));

    // The settings, with the arrow keys: Black after Dark and Light, then the comfortable density, each saved.
    await fresh(page, harness, "#/settings?data=demo&lang=en");
    await focus(page, await find(page, "radio", "Dark"));
    await page.press("ArrowRight");
    await page.press("ArrowRight");
    await focus(page, await find(page, "radio", "Compact"));
    await page.press("ArrowRight");
    await sleep(150);
    const look = await page.evaluate(`({ dir: document.documentElement.dataset.dir, density: document.documentElement.dataset.density, saved: window.harnessSaved })`);
    const chosen = (await all(page, "radio")).filter((node) => node.checked === "true").map((node) => node.name);
    check("the arrow keys choose Black and Comfortable, drawn at once", look.dir === "nero" && look.density === "comfortable", `${look.dir} ${look.density}`);
    check("each choice is saved", JSON.stringify(look.saved.slice(-2)) === JSON.stringify([{ direction: "nero" }, { density: "comfortable" }]), JSON.stringify(look.saved));
    check("the radios say what is chosen", ["Black", "Comfortable"].every((name) => chosen.includes(name)), chosen.join(", "));

    // The levers: the areas are links; the principal is chosen with the arrow keys and proposed, never saved by
    // the choice alone, then saved by its button, which the core confirms; a project's wip saves only with its button.
    await fresh(page, harness, "#/settings/services?data=demo&levers=on&lang=en");
    const areas = (await all(page, "link")).map((node) => node.name);
    check("the settings' areas are links", ["General", "Agent services", "Projects", "Budget", "Dailies' chat", "Programs", "GitHub"].every((name) => areas.includes(name)), areas.join(", "));
    await focus(page, await find(page, "radio", "claude"));
    await page.press("ArrowRight");
    await sleep(150);
    const proposed = await find(page, "button", "Make codex the principal");
    const unsaved = await page.evaluate(`JSON.stringify(window.harnessSaved)`);
    check("an arrow proposes codex, and saves nothing", proposed !== undefined && unsaved === "[]", unsaved);
    if (proposed) {
      await focus(page, proposed);
      await page.press("Enter");
      await sleep(150);
    }
    const principal = await page.evaluate(`JSON.stringify(window.harnessSaved)`);
    check("its button asks for the principal", principal === JSON.stringify([{ principal: "codex" }]), principal);
    await fresh(page, harness, "#/settings/projects?data=demo&lang=en");
    const wip = (await all(page, "spinbutton"))[0];
    if (wip) {
      await focus(page, wip);
      await page.press("ArrowUp");
      await sleep(100);
    }
    const save = await find(page, "button", "Save the levers of alpha");
    const ready = await page.evaluate(`document.querySelector("tbody tr button")?.disabled === false`);
    const silent = await page.evaluate(`document.querySelector(".settings [role=status]")?.innerText.trim() ?? ""`);
    check("a project's lever waits for its button", save !== undefined && ready && silent === "", `${named(save)} ${ready} ${silent}`);
    if (save) {
      await focus(page, save);
      await page.press("Enter");
      await sleep(150);
    }
    const leverSaid = await page.evaluate(`document.querySelector(".settings [role=status]")?.innerText ?? ""`);
    check("its button saves it and says what changed", leverSaid.includes("wip 2 → 3"), leverSaid);

    // No motion when the system asks for none.
    const moving = await page.evaluate(`getComputedStyle(document.querySelector("aside nav a")).transitionDuration`);
    await page.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "reduce" }] });
    const still = await page.evaluate(`getComputedStyle(document.querySelector("aside nav a")).transitionDuration`);
    await page.send("Emulation.setEmulatedMedia", { features: [] });
    check("prefers-reduced-motion: no transition", /^0s(, 0s)*$/.test(still) && !/^0s(, 0s)*$/.test(moving), `${moving} → ${still}`);

    // The guided setup (#483), the UX prototype's checks 8 and 9 on this slice's screens (#477/V5). In the services
    // step the arrows propose another principal, which only its button saves. Then the whole setup with the keyboard
    // alone, real Tab and Enter from the first screen to the control room, a ring on every control pressed: after
    // «Check again» and after the plan is applied the focus is already on Continue (#483/V2), so Enter goes on.
    const setupWords = catalogs.en;
    await fresh(page, harness, "#/setup/services?data=demo&lang=en");
    const setupRadio = await reach(page, "radio", "claude");
    if (setupRadio) await focus(page, setupRadio);
    await page.press("ArrowRight");
    await sleep(150);
    const setupOffer = await find(page, "button", "Make codex the principal");
    const setupUnsaved = await page.evaluate(`JSON.stringify(window.harnessSaved)`);
    if (setupOffer) {
      await focus(page, setupOffer);
      await page.press("Enter");
      await sleep(150);
    }
    const setupSaved = await page.evaluate(`JSON.stringify(window.harnessSaved)`);
    check("in the setup's services step an arrow proposes codex, saved only by its button", setupOffer !== undefined && setupUnsaved === "[]" && setupSaved === JSON.stringify([{ principal: "codex" }]), `${named(setupOffer)} · ${setupUnsaved} → ${setupSaved}`);
    const byKeys = await keyWalk(page, harness, "#/setup/welcome?data=demo&lang=en&case=signedout&confirm=yes&programs=confirmed", setupWords);
    const landed = byKeys.pressed.filter((stop) => stop.tabs === 0).map((stop) => stop.name);
    check("the setup with Tab and Enter alone, from the first screen to the control room", byKeys.pressed.length === 8 && byKeys.end === "#/brief" && byKeys.runs === JSON.stringify(["apply_plan", "refuse_probes"]), `${byKeys.pressed.map((stop) => `${stop.name} (${stop.tabs})`).join(" → ")} · ${byKeys.end}`);
    check("after «Check again» and after the plan is applied, the focus is already on Continue", landed.length === 2 && landed.every((name) => name === setupWords["setup-next"]), landed.join(", "));
    check("a visible ring on every control pressed in the setup", byKeys.pressed.length > 0 && byKeys.pressed.every((stop) => stop.ring), byKeys.pressed.filter((stop) => !stop.ring).map((stop) => stop.name).join(", "));
    const refusedWalk = await keyWalk(page, harness, "#/setup/welcome?data=demo&lang=en&case=signedout&programs=confirmed", setupWords);

    // The sidebar's quota says what is used and what is left (#439/D29), in words and as a meter.
    const says = (text, language) => text.includes(format(catalogs[language]["nav-quota-used-left"], { used: 6, left: 94 }));
    for (const language of ["en", "it"]) {
      await fresh(page, harness, `#/brief?data=demo&quota=6&lang=${language}`);
      const meter = (await all(page, "meter"))[0];
      const text = await page.evaluate(`document.querySelector("aside")?.innerText ?? ""`);
      check(`the quota says used and left, in ${language === "en" ? "English" : "Italian"}`, says(text, language) && meter !== undefined && meter.name !== "", named(meter));
    }
    const prototypeQuota = says("claude 6 %", "en");

    // The moviola's search and moments (#487), the UX prototype's cases: / finds, typing filters, Enter opens the
    // first found, `,` walks back within the search, Esc empties it; a search with no moment says why and offers to
    // clear the filters; leaving the screen forgets the search; ← on the range moves the playhead.
    const moviola = catalogs.en;
    const frameMoment = `document.querySelector("aside.frame")?.dataset.moment ?? null`;
    const value = `document.getElementById("search")?.value ?? null`;
    const rows = `[...document.querySelectorAll(".results-list .result")].map((b) => b.dataset.id)`;
    // Each step waits for what the next check reads, not for a time: a slower runner only waits longer.
    const until = (expression) => page.waitFor(expression, 5_000).catch(() => console.log(`  waited 5 s in vain for ${expression.slice(0, 80)}`));
    await fresh(page, harness, "#/moviola/alpha?data=demo&lang=en");
    await page.press("/");
    await until(`document.activeElement?.id === "search"`);
    const searchbox = await focused(page);
    check("/ goes to the search", searchbox?.role === "searchbox" && searchbox.name === moviola["moviola-search"], named(searchbox));
    await page.send("Input.insertText", { text: "probe" });
    await until(`${rows}.length > 0`);
    const hits = await page.evaluate(rows);
    check("typing filters the moments", hits.length > 0 && hits.length < 7, `${hits.length} of 7`);
    await page.press("Enter");
    await until(`(${frameMoment}) !== null`);
    const newest = await page.evaluate(frameMoment);
    check("Enter opens the first moment found, the newest", newest === hits[0] && (await focused(page))?.role !== "searchbox", `${newest}`);
    await page.press(",");
    await until(`(${frameMoment}) !== ${JSON.stringify(newest)}`);
    const before = await page.evaluate(frameMoment);
    check(", goes to the moment before, within the search", before !== newest && hits.includes(before), `${newest} → ${before}`);
    await page.evaluate(`document.getElementById("search").focus(), true`);
    await page.press("Escape");
    await until(`(${value}) === ""`);
    check("Esc empties the search", (await page.evaluate(value)) === "" && (await page.evaluate(rows)).length === 0);
    await page.send("Input.insertText", { text: "zzzz" });
    await until(`document.querySelector(".noresult") !== null`);
    const nothing = await page.evaluate(`document.querySelector(".noresult")?.textContent.trim() ?? ""`);
    // One «Clear the filters» for the search and the filters (#598), right after the field.
    const clears = await all(page, "button", moviola["moviola-filter-clear"]);
    check("a search with no moment says why, and offers one «Clear the filters»", nothing.includes("“zzzz”") && clears.length === 1, `${nothing.slice(0, 70)} · ${clears.length}`);
    await page.press("Tab");
    await page.press("Tab");
    const clearing = await focused(page);
    await page.press("Enter");
    await until(`(${value}) === ""`);
    check("«Clear the filters» from the keyboard empties the search", clearing?.name === moviola["moviola-filter-clear"] && (await page.evaluate(value)) === "", named(clearing));
    await page.send("Input.insertText", { text: "#99" });
    await until(`${rows}.length === 1`);
    await page.press("Enter");
    await until(`(${frameMoment}) === "01JCM600000000000000000000"`);
    check("a #number finds the moment that names the task", (await page.evaluate(frameMoment)) === "01JCM600000000000000000000", await page.evaluate(frameMoment));
    await page.evaluate(`document.getElementById("search").focus(), true`);
    await page.send("Input.insertText", { text: " probe" });
    await page.evaluate(`document.querySelector(".stage canvas").focus(), true`);
    await go(page, "b");
    await page.evaluate(`location.hash = "#/moviola/alpha"`);
    await page.waitFor(`document.documentElement.dataset.settled === "#/moviola/alpha"`, 5_000);
    check("leaving the screen forgets the search", (await page.evaluate(value)) === "", await page.evaluate(value));
    await page.evaluate(`document.querySelector(".scrub").focus(), true`);
    const t1 = await page.evaluate(`document.querySelector(".timecode").dataset.t`);
    await page.press("ArrowLeft");
    await until(`document.querySelector(".timecode").dataset.t !== ${JSON.stringify(t1)}`);
    const t2 = await page.evaluate(`document.querySelector(".timecode").dataset.t`);
    check("← on the range moves the playhead", Number(t2) < Number(t1), `${t1} → ${t2}`);

    // The filters and the project at the playhead (#598), from the keyboard alone: Tab from the search reaches the
    // kinds, Space hides one, the count says how many are left and `.` walks only those; the arrow keys choose the
    // advanced mode, a lane is chosen from its select, and back to basic clears it; «Clear the filters» shows every
    // kind again. Home on the range takes the playhead to the first moment: the panel says what the project was then,
    // and its last moment is a button that opens it.
    const gate = moviola["type-gate"];
    const counted = `document.getElementById("moviola-found")?.dataset.count ?? null`;
    const status = `document.getElementById("moviola-status").dataset.selected`;
    const rawKey = async (name, code, keyCode) => {
      await page.send("Input.dispatchKeyEvent", { type: "rawKeyDown", key: name, code, windowsVirtualKeyCode: keyCode });
      await page.send("Input.dispatchKeyEvent", { type: "keyUp", key: name, code, windowsVirtualKeyCode: keyCode });
    };
    await fresh(page, harness, "#/moviola/alpha?data=demo&lang=en");
    await page.press("/");
    await until(`document.activeElement?.id === "search"`);
    let box = null;
    for (let i = 0; i < 14 && box?.name !== gate; i++) {
      await page.press("Tab");
      box = await focused(page);
    }
    check("Tab from the search reaches the kinds, each a checkbox", box?.role === "checkbox" && box.name === gate && box.checked === "true", named(box));
    await page.press(" ");
    await until(`(${counted}) === "6"`);
    const unchecked = await find(page, "checkbox", gate);
    check("Space hides the kind: its box unchecked, 6 moments of 7 counted", unchecked?.checked === "false" && (await page.evaluate(counted)) === "6", `${unchecked?.checked} · ${await page.evaluate(counted)}`);
    await page.evaluate(`document.querySelector(".stage canvas").focus(), true`);
    await rawKey("Home", "Home", 36);
    await until(`(${status}) === "01JCM100000000000000000000"`);
    const walked = [await page.evaluate(status)];
    for (let i = 0; i < 7; i++) {
      await page.press(".");
      await sleep(40);
      walked.push(await page.evaluate(status));
    }
    const kept = [...new Set(walked)];
    check("`.` walks the moments the filters keep, never the hidden gate", kept.length === 6 && !kept.includes("01JCM5A0000000000000000000"), kept.map((id) => id.slice(5, 7)).join(" "));
    await focus(page, await find(page, "radio", moviola["moviola-filter-basic"]));
    await page.press("ArrowRight");
    await until(`document.querySelector(".moviola-filters")?.dataset.mode === "advanced"`);
    const lanes = (await all(page, "combobox")).find((node) => node.name.startsWith(moviola["moviola-filter-lane"]));
    if (lanes) await focus(page, lanes);
    await page.press("ArrowDown");
    await until(`(${counted}) === "3"`);
    check("the arrow keys choose the advanced mode, and a lane from its select", (await page.evaluate(counted)) === "3", `${named(lanes)} · ${await page.evaluate(counted)}`);
    await focus(page, await find(page, "radio", moviola["moviola-filter-advanced"]));
    await page.press("ArrowLeft");
    await until(`(${counted}) === "6"`);
    const selects = (await all(page, "combobox")).filter((node) => node.name.startsWith(moviola["moviola-filter-lane"])).length;
    check("back to basic by the arrow keys lets the lane go, the kind stays hidden", (await page.evaluate(counted)) === "6" && selects === 0, `${await page.evaluate(counted)} · ${selects} lane selects`);
    await page.evaluate(`document.getElementById("search").focus(), true`);
    await page.press("Tab");
    const clearer = await focused(page);
    await page.press("Enter");
    await until(`(${counted}) === null`);
    check("«Clear the filters» from the keyboard shows every kind again", clearer?.name === moviola["moviola-filter-clear"] && (await find(page, "checkbox", gate))?.checked === "true", named(clearer));
    await page.evaluate(`document.querySelector(".scrub").focus(), true`);
    await rawKey("Home", "Home", 36);
    await until(`document.querySelector(".at-date")?.dataset.before === "1"`);
    const panel = await find(page, "region", moviola["moviola-at"]);
    const said = await page.evaluate(`(({ before, after, last }) => [before, after, last])(document.querySelector(".at-date").dataset)`);
    check("Home on the range: the panel at the playhead, 1 before and 6 after, the first moment the last", panel !== undefined && JSON.stringify(said) === '["1","6","01JCM100000000000000000000"]', `${named(panel)} · ${said}`);
    let jump = null;
    for (let i = 0; i < 8 && !jump?.name.includes("First synthetic step"); i++) {
      await page.press("Tab");
      jump = await focused(page);
    }
    await page.press("Enter");
    await until(`(${frameMoment}) === "01JCM100000000000000000000"`);
    check("Tab and Enter on the panel's last moment open it", jump?.role === "button" && (await page.evaluate(frameMoment)) === "01JCM100000000000000000000", named(jump));
    // The portfolio has no search: / finds nothing there.
    await fresh(page, harness, "#/moviola?data=demo&lang=en");
    await page.press("/");
    await sleep(100);
    const nowhere = (await focused(page))?.role !== "searchbox";

    // The decisions (#477), the UX prototype's scenarios 1 to 3 and the cases of #439/D8–D12, D21 and D27, on roles: j
    // and k walk the memos, and a digit and Enter still decide after them (D12); a digit chooses an option, a radio, and
    // the arrows move between them; «What it will write» is the core's comment; Enter confirms and goes to the first
    // memo left; nothing is sent for eight seconds, z undoes and goes back to the memo, z with nothing left says so; z
    // on a memo reopened at its own address draws it again; another notice leaves the seconds alone; a second decision
    // is undone alone; Enter alone decides nothing; r defers, keeps the due date and is undone by z; a decided task
    // offers no deferral.
    const en = catalogs.en;
    const decided = `JSON.stringify(window.harnessDecided ?? [])`;
    const settledAt = (route) => page.waitFor(`document.documentElement.dataset.settled === ${JSON.stringify(route)}`, 5_000).catch(() => {});
    const checkedRadio = async () => (await all(page, "radio")).find((node) => node.checked === "true")?.name ?? null;
    const toasts = `[...document.querySelectorAll(".corner-top .toast")].map((t) => t.dataset.number + ":" + t.innerText.replace(/\\s+/g, " ")).join(" | ")`;
    const doneRow = (number) => `document.querySelector('.qrow-done[data-done="${number}"]')?.innerText.replace(/\\s+/g, " ") ?? null`;
    await fresh(page, harness, "#/brief/101?data=demo&lang=en");
    await page.press("j");
    await settledAt("#/brief/102");
    check("j goes to the next memo", (await hash(page)) === "#/brief/102", await hash(page));
    await page.press("k");
    await settledAt("#/brief/101");
    check("k goes back to the memo before", (await hash(page)) === "#/brief/101", await hash(page));
    await page.evaluate("document.activeElement?.blur(), true");
    const options = (await all(page, "radio")).map((node) => node.name);
    check("the options are radios in the memo's order, none chosen", options.length === 4 && options[0].startsWith("A)") && options[1].startsWith("B)") && (await checkedRadio()) === null, options.join(" · "));
    check("the recommended option is marked", options[1].includes(en["memo-recommended"]) && !options[0].includes(en["memo-recommended"]), options[1]);
    await page.press("1");
    check("1 chooses the first option, A", (await checkedRadio())?.startsWith("A)") === true, await checkedRadio());
    await page.press("2");
    const onB = await focused(page);
    check("2 chooses the second, B, the focus on its radio", (await checkedRadio())?.startsWith("B)") === true && onB?.role === "radio", named(onB));
    await page.press("ArrowDown");
    const down = await checkedRadio();
    await page.press("ArrowUp");
    check("the arrows move between the options", down?.startsWith("C)") === true && (await checkedRadio())?.startsWith("B)") === true, `${down} → ${await checkedRadio()}`);
    const willWrite = await page.evaluate(`document.querySelector(".memo-comment")?.textContent ?? null`);
    const prefix = JSON.parse(readFileSync(join(ui, "harness/decisions.json"), "utf8")).answer_prefix;
    check("«What it will write» is the core's comment for B (#439/D27)", willWrite === `${prefix} B) use the second synthetic layout`, willWrite);
    await page.press("Enter");
    await settledAt("#/brief/102");
    const waitingToast = await page.evaluate(toasts);
    check("Enter confirms and goes to the first memo left; the seconds show", (await hash(page)) === "#/brief/102" && waitingToast.includes("101:") && /\b[78] s\b/.test(waitingToast), waitingToast);
    check("nothing is sent during the seconds", (await page.evaluate(decided)) === "[]", await page.evaluate(decided));
    await go(page, "b");
    await settledAt("#/brief");
    const waitingRow = (await page.evaluate(doneRow(101))) ?? "";
    check("the decided task is in «Done today» with its choice and its seconds", /\bB\b/.test(waitingRow) && (await page.evaluate(`document.querySelector('.qrow-done[data-done="101"]')?.dataset.state`)) === "waiting", waitingRow);
    await page.press("z");
    await settledAt("#/brief/101");
    check("z undoes and goes back to the memo, nothing sent", (await hash(page)) === "#/brief/101" && (await page.evaluate(decided)) === "[]", `${await hash(page)} ${await page.evaluate(decided)}`);
    await page.press("z");
    await sleep(150);
    const nothingLeft = await page.evaluate(`document.querySelector(".corner-top")?.innerText ?? ""`);
    check("z with nothing left to undo says so", nothingLeft.includes(en["toast-undo-none"]), nothingLeft.replace(/\s+/g, " ").slice(0, 120));
    await go(page, "b");
    await settledAt("#/brief");
    check("the undone task is back in the queue", (await all(page, "link")).some((node) => node.name.startsWith("Choose the default colour direction")), "");

    // #439/D11: decided, reopened at once at its own address, and undone there. No navigation happens, and the pane
    // draws the choice again all the same, because it reads the decisions and not the address.
    await page.evaluate(`location.hash = "#/brief/101"`);
    await settledAt("#/brief/101");
    await page.evaluate("document.activeElement?.blur(), true");
    await page.press("2");
    await page.press("Enter");
    await settledAt("#/brief/102");
    await page.evaluate(`location.hash = "#/brief/101"`);
    await settledAt("#/brief/101");
    const heldThere = await page.evaluate(`document.querySelector(".memo-held") !== null`);
    await page.press("z");
    await sleep(200);
    const drawnAgain = await page.evaluate(`document.querySelector(".memo-held") === null && document.querySelectorAll('input[name="memo-choice"]').length === 4`);
    check("z on the memo reopened at its own address draws the choice again (#439/D11)", heldThere && drawnAgain && (await hash(page)) === "#/brief/101" && (await page.evaluate(decided)) === "[]", `held ${heldThere} · drawn ${drawnAgain} · ${await hash(page)} · ${await page.evaluate(decided)}`);

    // Acceptance 3 and #439/D8: decided again, then another notice (Copy for chat on the next memo); the seconds go on,
    // and only after them the decision is sent, once, and «Done today» says it is written.
    await page.evaluate(`location.hash = "#/brief/101"`);
    await settledAt("#/brief/101");
    await page.evaluate("document.activeElement?.blur(), true");
    await page.press("2");
    await page.press("Enter");
    const sentAt = Date.now();
    await settledAt("#/brief/102");
    await focus(page, await find(page, "button", en["memo-copy"]));
    await page.press("Enter");
    await sleep(1_000);
    const copied = await page.evaluate(`JSON.stringify(window.harnessCopied ?? [])`);
    check("«Copy for chat» asks the core for the open task's pack, and says it", copied === "[102]" && (await page.evaluate(`document.querySelector(".corner-top")?.innerText ?? ""`)).includes(en["toast-copied"]), copied);
    check("another notice leaves the seconds alone: still nothing sent (#439/D8)", (await page.evaluate(decided)) === "[]" && (await page.evaluate(toasts)).includes("101:"), await page.evaluate(toasts));
    await page.waitFor(`(window.harnessDecided ?? []).length > 0`, 12_000).catch(() => {});
    const after = (Date.now() - sentAt) / 1000;
    const sent = JSON.parse(await page.evaluate(decided));
    const one = sent.length === 1 && sent[0].task_ref === 101 && sent[0].decision === "answer" && sent[0].option === "B" && /^[0-9a-f]{64}$/.test(sent[0].spec_hash);
    check("after eight seconds the decision is sent once, with the version shown", one && after >= 7.5, `${after.toFixed(1)} s · ${JSON.stringify(sent)}`);
    await go(page, "b");
    await settledAt("#/brief");
    await page.waitFor(`document.querySelector('.qrow-done[data-done="101"]')?.dataset.state === "written"`, 5_000).catch(() => {});
    check("«Done today» says it is written", ((await page.evaluate(doneRow(101))) ?? "").includes(en["brief-done-written"]), await page.evaluate(doneRow(101)));

    // The dailies say the same thing (#479, the UX prototype's check): the task decided in the brief has its choice in
    // the dailies' queue, and its question there offers no option and no deferral, with «Next» first (#439/D10, D20);
    // j past the last question says where the owner is (#439/D20).
    await go(page, "d");
    await settledAt("#/daily");
    const dailyRow = (await page.evaluate(`document.querySelector('[data-daily-item="101"]')?.innerText.replace(/\\s+/g, " ") ?? null`)) ?? "";
    check("g d: the dailies say the same thing, #101 decided B", /\bB\b/.test(dailyRow) && dailyRow.includes(en["brief-done-written"]), dailyRow);
    // #439/D22: the dailies' queue, «By project» and the brief count the same tasks waiting.
    const number = `(node) => Number((node?.textContent ?? "").replace(/\\D/g, "") || "NaN")`;
    const inDailies = await page.evaluate(`(() => {
      const number = ${number};
      const rows = [...document.querySelectorAll(".daily-table tbody tr")].map((row) => number(row.querySelector("td")));
      return { queue: number(document.querySelector(".daily-queue .count")), table: rows.reduce((sum, n) => sum + n, 0) };
    })()`);
    await go(page, "b");
    await settledAt("#/brief");
    const inBrief = await page.evaluate(`(() => {
      const number = ${number};
      const heads = ${JSON.stringify([en["brief-waiting"], en["brief-session"]])};
      return [...document.querySelectorAll(".qgroup")]
        .filter((section) => heads.includes(section.querySelector("h2")?.textContent?.trim()))
        .reduce((sum, section) => sum + number(section.querySelector(".count")), 0);
    })()`);
    check("the brief, the dailies' queue and «By project» count the same tasks waiting (#439/D22)", inBrief > 0 && inDailies.queue === inBrief && inDailies.table === inBrief, `brief ${inBrief} · queue ${inDailies.queue} · by project ${inDailies.table}`);
    await page.evaluate(`location.hash = "#/daily/101"`);
    await settledAt("#/daily/101");
    const onward = (await all(page, "button")).map((node) => node.name);
    const radios = (await all(page, "radio")).length;
    check("decided in the brief, not again in the dailies: no option, no deferral, «Next» first", radios === 0 && !onward.includes(en["memo-defer"]) && onward.includes(en["memo-next"]), `${radios} radios · ${onward.join(", ")}`);
    // #439/D15: the next question opens at its top, its title focused, wherever the last one was scrolled to. A spacer
    // of the proof's own keeps the screen scrollable across the two questions, so a scroll left as it was would show.
    const scrolled = await page.evaluate(`(() => {
      const screen = document.querySelector(".screen");
      const spacer = document.createElement("div");
      spacer.dataset.proofSpacer = "";
      spacer.style.height = "3000px";
      screen.append(spacer);
      screen.scrollTop = screen.scrollHeight;
      return screen.scrollTop;
    })()`);
    await focus(page, await find(page, "button", en["memo-next"]));
    await page.press("Enter");
    await settledAt("#/daily/102");
    const nextOpened = await page.evaluate(`({ hash: location.hash, top: document.querySelector(".screen").scrollTop, focus: document.activeElement?.tagName ?? null })`);
    await page.evaluate(`document.querySelector("[data-proof-spacer]")?.remove(), true`);
    check("«Next» opens the next question at its top, its title focused (#439/D15)", scrolled > 0 && nextOpened.hash === "#/daily/102" && nextOpened.top === 0 && nextOpened.focus === "H1", `scrolled ${scrolled} · ${JSON.stringify(nextOpened)}`);
    await page.evaluate(`location.hash = "#/daily/106"`);
    await settledAt("#/daily/106");
    await page.press("j");
    await sleep(200);
    check("j past the last question says so, and stays", (await hash(page)) === "#/daily/106" && (await page.evaluate(toasts)).includes("That was the last question"), await page.evaluate(toasts));

    // #439/D10: a decided task offers no deferral, and r does nothing there.
    await page.evaluate(`location.hash = "#/brief/101"`);
    await settledAt("#/brief/101");
    await page.press("r");
    await sleep(150);
    check("a decided task offers no deferral, and r leaves it (#439/D10)", (await hash(page)) === "#/brief/101" && !(await find(page, "button", en["memo-defer"])), await hash(page));

    // #439/D9: two decisions in their seconds; z undoes the second alone, and the first is sent after its own.
    await page.evaluate(`location.hash = "#/brief/102"`);
    await settledAt("#/brief/102");
    await focus(page, await find(page, "button", en["proposal-approve"]));
    await page.press("Enter");
    await settledAt("#/brief/103");
    await focus(page, await find(page, "button", en["proposal-approve"]));
    await page.press("Enter");
    await sleep(200);
    await page.press("z");
    await settledAt("#/brief/103");
    await page.waitFor(`(window.harnessDecided ?? []).length > 1`, 12_000).catch(() => {});
    await sleep(500);
    const second = JSON.parse(await page.evaluate(decided)).slice(1).map((request) => `${request.task_ref} ${request.decision}`);
    check("z undoes the second decision alone; the first is sent after its seconds (#439/D9)", JSON.stringify(second) === '["102 approve"]' && (await hash(page)) === "#/brief/103", JSON.stringify(second));

    // Scenario 2: on an irreversible memo, Enter alone decides nothing. Scenario 3 and #439/D21: r defers and goes on,
    // the deferral keeps its due date in «Done today», and z undoes it.
    await page.evaluate(`location.hash = "#/brief/104"`);
    await settledAt("#/brief/104");
    await page.evaluate("document.activeElement?.blur(), true");
    await page.press("Enter");
    await sleep(150);
    check("on an irreversible memo Enter alone decides nothing", (await hash(page)) === "#/brief/104" && !(await page.evaluate(toasts)).includes("104:"), await page.evaluate(toasts));
    await page.press("r");
    await sleep(300);
    check("r defers and goes on", (await hash(page)) !== "#/brief/104", await hash(page));
    await go(page, "b");
    await settledAt("#/brief");
    const deferredRow = (await page.evaluate(doneRow(104))) ?? "";
    const deferredState = await page.evaluate(`document.querySelector('.qrow-done[data-done="104"]')?.dataset.state ?? null`);
    check("the deferral keeps its due date in «Done today» (#439/D21)", deferredState === "deferred" && /20 Dec|Dec 20/.test(deferredRow), deferredRow);
    await page.press("z");
    await sleep(300);
    check("z undoes the deferral: back in the queue", (await page.evaluate(doneRow(104))) === null && (await all(page, "link")).some((node) => node.name.startsWith("Review the fixture for the empty state")), "");

    // #439/D28: a close that fails says so, and never that the note was written; the close was asked once.
    await fresh(page, harness, "#/daily?data=demo&lang=en&close=fail");
    await page.evaluate(`window.harnessClosed = [], document.querySelector("button[data-close]")?.click(), true`);
    await page.waitFor(`!!document.querySelector(".daily-close .error-box")`, 5_000).catch(() => {});
    const failedClose = await page.evaluate(`({
      closed: !!document.querySelector("[data-closed]"),
      asked: (window.harnessClosed ?? []).length,
      text: document.querySelector(".daily-close")?.innerText.replace(/\\s+/g, " ") ?? "",
    })`);
    check(
      "a close that fails says so, and never that the note was written (#439/D28)",
      !failedClose.closed && failedClose.asked === 1 && failedClose.text.includes(en["daily-close-failed"]) && !failedClose.text.includes(en["daily-end-title"]),
      failedClose.text,
    );

    // #975: no folder for the note on this computer. The button is off and a sentence says where the note goes and what to
    // do: with projects, the other computer or a chat; with none, the first idea, which makes the desk, by keys alone. The
    // control is a computer that has the folder. A note saved where there is no copy elsewhere is no error, and no commit.
    const closing = async (address) => {
      await fresh(page, harness, address);
      return page.evaluate(`(() => {
        const box = document.querySelector(".daily-close");
        return { off: box?.querySelector("button[data-close]")?.disabled ?? null, text: box?.innerText.replace(/\\s+/g, " ") ?? "" };
      })()`);
    };
    const lead = (id) => en[id].split(". ")[0];
    /** The whole sentence, with the product's name wherever the catalog has it. */
    const whole = (text, id) => en[id].split("{ -product }").every((part) => text.includes(part.trim()));
    const withFolder = await closing("#/daily?data=demo&lang=en");
    check("with a folder for the note the button is on, and no sentence sends elsewhere", withFolder.off === false && !withFolder.text.includes(lead("daily-close-home")) && !withFolder.text.includes(lead("daily-close-home-first")), JSON.stringify(withFolder));
    const noFolder = await closing("#/daily?data=demo&lang=en&home=none");
    check("with none the button is off, and the sentence says where the note goes and what to do (#975)", noFolder.off === true && whole(noFolder.text, "daily-close-home") && !noFolder.text.includes(en["first-open"]), JSON.stringify(noFolder));
    const noProject = await closing("#/daily?data=empty&lang=en&home=first");
    const firstIdea = await find(page, "link", en["first-open"]);
    if (firstIdea) {
      await focus(page, firstIdea);
      await page.press("Enter");
      await sleep(200);
    }
    check("with no project either, Enter on the way beside it opens the first idea, which makes the desk (#975)", noProject.off === true && whole(noProject.text, "daily-close-home-first") && (await hash(page)) === "#/setup/first", `${JSON.stringify(noProject)} · ${await hash(page)}`);
    await fresh(page, harness, "#/daily?data=demo&lang=en&close=1&sync=no_remote");
    await page.waitFor(`!!document.querySelector("[data-closed]")`, 5_000).catch(() => {});
    const alone = await page.evaluate(`({ text: document.querySelector("[data-closed]")?.innerText.replace(/\\s+/g, " ") ?? "", error: !!document.querySelector(".error-box") })`);
    check("a note saved in a folder with no copy elsewhere says so, with no error and no commit (#975)", !alone.error && alone.text.includes(en["daily-end-noremote"]) && !alone.text.includes(`${en["daily-end-commit"]} `), JSON.stringify(alone));

    // #478 and #475/V8: the first field of text, «Leave an idea». g and ? typed in it stay words; Esc leaves it.
    await fresh(page, harness, "#/idea?data=demo&lang=en");
    const field = await find(page, "textbox", en["idea-text"]);
    if (field) await focus(page, field);
    for (const key of ["g", "d", "?"]) await page.press(key);
    await sleep(200);
    const typed = await page.evaluate(`document.getElementById("idea-text")?.value ?? null`);
    check("g and ? typed in the idea's field stay words: no section, no help (#475/V8)", typed === "gd?" && (await hash(page)).startsWith("#/idea") && !(await find(page, "dialog")), JSON.stringify(typed));
    await page.press("Escape");
    await sleep(100);
    const away = await page.evaluate(`document.activeElement?.id ?? ""`);
    check("Esc leaves the idea's field, and g b goes on from there (#475/V8)", away !== "idea-text" && (await go(page, "b")).hash === "#/brief", away);

    // Acceptance 1 and 2 in the view: without the box one idea and no session; with it the idea, then its session.
    await fresh(page, harness, "#/idea?data=demo&lang=en");
    const sessions = `JSON.stringify(window.harnessSessions ?? [])`;
    const leave = async (discuss) => {
      const box = await find(page, "textbox", en["idea-text"]);
      await focus(page, box);
      for (const key of ["a", "b", "c"]) await page.press(key);
      if (discuss) {
        await focus(page, await find(page, "checkbox", en["idea-discuss"]));
        await page.press(" ");
      }
      await focus(page, await find(page, "button", en["idea-submit"]));
      await page.press("Enter");
      await page.waitFor(`!!document.getElementById("idea-outcome")`, 5_000).catch(() => {});
    };
    await leave(false);
    const plain = JSON.parse(await page.evaluate(sessions));
    check("an idea without the box: one idea left, no session (Acceptance 1)", JSON.stringify(plain) === '["leave alpha false"]' && !(await find(page, "link", en["idea-session"])), JSON.stringify(plain));
    await focus(page, await find(page, "button", en["idea-another"]));
    await page.press("Enter");
    await sleep(150);
    await leave(true);
    const discussed = JSON.parse(await page.evaluate(sessions));
    const toSession = await find(page, "link", en["idea-session"]);
    check("with the box: the idea first, then its session, reached from the outcome (Acceptance 2)", discussed.at(-1) === "leave alpha true" && toSession !== undefined, JSON.stringify(discussed));

    // #439/D24: «Watch» on a session at work shows it and offers no second one; the back link returns to the console.
    // #439/D17: it shows the service it started with, claude, while the principal is now codex, and says so.
    await fresh(page, harness, "#/console?data=demo&lang=en&principal=codex");
    await page.waitFor(`!!document.querySelector('a[href="#/session/12?from=console"]')`, 5_000).catch(() => {});
    const watch = await find(page, "link", en["console-watch"]);
    if (watch) await focus(page, watch);
    await page.press("Enter");
    await settledAt("#/session/12?from=console");
    const offers = (await all(page, "button")).map((node) => node.name);
    const again = [en["session-host-open"], en["session-headless-start"], en["session-terminal-open"]].filter((name) => offers.includes(name));
    check("«Watch» on a session at work shows it, with its stop, and no second session (#439/D24)", (await hash(page)) === "#/session/12?from=console" && offers.includes(en["session-run-stop"]) && again.length === 0, offers.join(", "));
    const backLink = await find(page, "link", en["session-back-console"]);
    const facts = await page.evaluate(`document.querySelector(".session-facts")?.innerText.replace(/\\s+/g, " ") ?? ""`);
    const keptNote = format(en["session-service-kept"], { service: "codex" });
    check("the session keeps its service when the principal changes (#439/D17)", facts.includes("claude") && (await page.evaluate(`document.body.innerText.includes(${JSON.stringify(keptNote)})`)), facts);
    if (backLink) await focus(page, backLink);
    await page.press("Enter");
    await settledAt("#/console");
    check("its back link returns to the console, where it came from (#439/D24)", backLink !== undefined && (await hash(page)) === "#/console", await hash(page));
    // Any task from the console: its number, then Enter (#478).
    await fresh(page, harness, "#/console?data=demo&lang=en");
    const ask = await find(page, "textbox", en["console-session-open-label"]);
    if (ask) await focus(page, ask);
    for (const key of ["1", "2", "Enter"]) await page.press(key);
    await settledAt("#/session/12?from=console");
    check("a session on any task from the console: its number, then Enter (#478)", (await hash(page)) === "#/session/12?from=console", await hash(page));
    // After a session handed over, the screen still offers the ways to open one; a deep-dive offers no headless agent.
    await focus(page, await find(page, "button", en["session-terminal-open"]));
    await page.press("Enter");
    await page.waitFor(`!!document.getElementById("session-opened")`, 5_000).catch(() => {});
    const afterOpen = (await all(page, "button")).map((node) => node.name);
    check("after a session handed over the screen still opens one (#478)", afterOpen.includes(en["session-terminal-open"]) && afterOpen.includes(en["session-headless-start"]), afterOpen.join(", "));
    await fresh(page, harness, "#/session/9?data=demo&lang=en&inbox=9");
    const deepOffers = (await all(page, "button")).map((node) => node.name);
    check("an idea's deep-dive offers no agent with no interface (#478)", !deepOffers.includes(en["session-headless-start"]) && deepOffers.includes(en["session-terminal-open"]), deepOffers.join(", "));
    // A long log reads to its end, page after page, the result last.
    await fresh(page, harness, "#/session/12?data=demo&lang=en&principal=codex&lines=450");
    await page.waitFor(`document.querySelectorAll(".session-entry").length >= 450`, 5_000).catch(() => {});
    const read = await page.evaluate(`[document.querySelectorAll(".session-entry").length, document.querySelector(".session-entry:last-child .session-text")?.textContent ?? ""]`);
    check("a log of 450 lines reads to its end, the result last (#478)", read[0] === 450 && read[1] === "Done.", JSON.stringify(read));
    await fresh(page, harness, "#/session/7?data=demo&lang=en&busy=7");
    const busyOffers = (await all(page, "button")).map((node) => node.name);
    check("a task a worker is at work on offers no session (#439/D24)", !!(await find(page, "heading", en["session-busy-title"])) && ![en["session-host-open"], en["session-headless-start"], en["session-terminal-open"]].some((name) => busyOffers.includes(name)), busyOffers.join(", "));

    // The control: a page with none of it.
    await fresh(page, harness, "#/control?data=planted&lang=en");
    const control = [];
    if ((await go(page, "s")).hash === "#/settings") control.push("g s opened the settings");
    if ((await help(page)).dialog) control.push("? opened a help");
    const first = (await tabs(page, 1))[0];
    if (named(first.node) === 'link "Skip to content"') control.push("Tab found a skip link");
    // The setup's walk with the system's window saying no stops at the tracker, before the control room.
    const refusedCaught = refusedWalk.end !== "#/brief" && refusedWalk.pressed.length < 8;
    if (!refusedCaught) control.push(`the setup reached ${refusedWalk.end} with the window saying no`);
    const caught = control.length === 0 && missing(PROTOTYPE, "en").length > 0 && !prototypeQuota && nowhere;

    for (const [name, ok, detail] of results) console.log(`${ok ? "ok " : "NO "} ${name}${detail ? `  → ${detail}` : ""}`);
    const failed = results.filter(([, ok]) => !ok).length;
    console.log(`keyboard checks: ${results.length}; failed: ${failed}`);
    console.log(`negative control, the control page, the prototype's glossary and its "claude 6 %", the setup with the window saying no: ${caught ? "caught" : "NOT CAUGHT"} (prototype misses ${JSON.stringify(missing(PROTOTYPE, "en"))}${control.length ? `; passed: ${control.join(", ")}` : ""})`);
    const newErrors = page.consoleErrors.slice(errors);
    console.log(`errors in the console: ${newErrors.length}`);
    for (const error of [...new Set(newErrors)].slice(0, 10)) console.log(`  ${error}`);
    return failed === 0 && caught && newErrors.length === 0;
  },
};

// The guided setup (#483), in Chrome on the harness. First the UX prototype's count: eight clicks from the first
// screen to the control room, on a computer with the tools whose gh signs in from a terminal while the setup waits
// (`case=signedout`), each one a real mouse click on a control found by its role and name. The system's windows are
// not clicks of the page, and the prototype has none: the harness's window says yes (`confirm=yes`). Then each case
// where a step stops or says something of its own: no gh, the token without `project`, a tracker that has everything,
// another login, another tracker, another configuration, a desk project to give, a read that fails, gh not confirmed;
// and the probes' answer, which a window that says no leaves unwritten. The controls: the same eight clicks with the
// window saying no never reach the control room, and the clean computer's tools let Continue through. Then the rail of the
// steps under forced colours (#993): the only line is the current step's; without its rules every step has one. In a
// window 720 px wide, where the names are out of sight (#995), the line is under the current step's number alone, at a
// step to do and at one already done, in the lamp's colour and, under forced colours, in the system's highlight. There
// too (#997) a real click on the mark of each step reached opens it, on a mark still to reach does nothing, and the
// focus ring goes around the whole row; without the rule that lays the links on their rows, both fail.
import { emulate, onlyCurrent } from "./forced.js";
import { messages } from "./messages.js";
import { find, focus, named } from "./roles.js";

const SETUP_STEPS = ["welcome", "tools", "github", "tracker", "services", "finish"];

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

let loads = 0;
async function fresh(page, harness, route) {
  loads += 1;
  await page.goto(`${harness}?load=${loads}${route}`);
  await page.waitFor(`document.documentElement.dataset.settled === ${JSON.stringify(route)}`);
}

/** Waits until the control `role` named `name` is in the page, and gives it; none after five seconds. */
async function control(page, role, name) {
  for (let waited = 0; waited < 5000; waited += 50) {
    const node = await find(page, role, name);
    if (node) return node;
    await sleep(50);
  }
  return undefined;
}

/** A click of the mouse in the middle of `node`, as a person makes it. */
async function click(page, node) {
  const { model } = await page.send("DOM.getBoxModel", { backendNodeId: node.backendNodeId });
  const [x1, y1, , , x3, y3] = model.content;
  const at = { x: (x1 + x3) / 2, y: (y1 + y3) / 2 };
  await page.send("DOM.scrollIntoViewIfNeeded", { backendNodeId: node.backendNodeId });
  const { model: shown } = await page.send("DOM.getBoxModel", { backendNodeId: node.backendNodeId });
  const [a, b, , , c, d] = shown.content;
  Object.assign(at, { x: (a + c) / 2, y: (b + d) / 2 });
  for (const type of ["mousePressed", "mouseReleased"]) {
    await page.send("Input.dispatchMouseEvent", { type, x: at.x, y: at.y, button: "left", clickCount: 1 });
  }
}

const hash = (page) => page.evaluate("location.hash");
const text = (page) => page.evaluate(`document.querySelector(".setup-col")?.innerText.replace(/\\s+/g, " ") ?? ""`);
const disabled = (page) => page.evaluate(`document.querySelector("[data-primary]")?.disabled === true`);

/** What holds the focus, what the status line says, and whether the element `selector` is still in the page: read
 * while the core is at work and after it. */
const held = (page, selector) =>
  page.evaluate(`(() => {
    const element = document.querySelector(${JSON.stringify(selector)});
    const active = document.activeElement;
    return {
      kept: element !== null && active === element,
      present: element !== null,
      on: active === document.body || active === null ? "the page" : (active.getAttribute("data-primary") !== null ? "primary " : "") + active.tagName.toLowerCase() + " " + JSON.stringify(active.textContent.trim().slice(0, 40)),
      primary: active?.getAttribute("data-primary") !== null && active !== document.body,
      status: document.querySelector("[data-setup-status]")?.textContent ?? null,
    };
  })()`);

/**
 * The focus through a read or a write (#483/V2): the control used stays in the page and keeps the focus while the core
 * is at work, the status line says so, and when the control goes away the focus lands on the step's way on, never on
 * the page. The harness's `delay` keeps the core at work long enough to look. `act` presses the key; `selector` is the
 * control; `after` is where the focus should be at the end: on the control, or on the primary.
 */
async function through(page, harness, route, selector, act, busyWords, after) {
  await fresh(page, harness, route);
  const node = await page.evaluate(`!!document.querySelector(${JSON.stringify(selector)})`);
  if (!node) return { ok: false, detail: `no ${selector}` };
  await act();
  await sleep(150);
  const during = await held(page, selector);
  await page.waitFor(`document.querySelector(".setup")?.dataset.setup === "ready" && !document.querySelector('[aria-disabled="true"]')`, 5000).catch(() => {});
  await sleep(50);
  const end = await held(page, selector);
  const landed = after === "control" ? end.kept : end.primary;
  return {
    ok: during.kept && during.status === busyWords && landed,
    detail: `during: ${during.on}, «${during.status}» · after: ${end.on}, «${end.status}»`,
  };
}

/** The eight clicks on `route`: each control by its role and name, in order. What was clicked, and where it ended. */
async function walk(page, harness, route, en) {
  await fresh(page, harness, route);
  const path = [
    ["link", en["setup-begin"]],
    ["link", en["setup-next"]],
    ["button", en["setup-github-recheck"]],
    ["link", en["setup-next"]],
    ["apply", null],
    ["link", en["setup-next"]],
    ["button", en["setup-probes-refuse"]],
    ["link", en["setup-finish-go"]],
  ];
  const clicked = [];
  for (const [role, name] of path) {
    const node = role === "apply" ? await applyButton(page) : await control(page, role, name);
    if (!node) break;
    await click(page, node);
    clicked.push(node.name);
    await sleep(120);
  }
  return { clicked, end: await hash(page), runs: await page.evaluate("JSON.stringify(window.harnessSetupRuns)") };
}

/** The tracker's apply, whose name holds its count: the primary button, once it offers to create. */
async function applyButton(page) {
  for (let waited = 0; waited < 5000; waited += 50) {
    const label = await page.evaluate(`document.querySelector("button[data-primary]:not([disabled])")?.innerText.trim() ?? ""`);
    if (label.startsWith("Create")) return find(page, "button", label);
    await sleep(50);
  }
  return undefined;
}

/** The rail's rows at 720 px: whether each has a link, its box, the box of the points where the
 * mouse meets its link, and how many points meet two links. */
const rows720 = (page) => page.evaluate(`(() => {
  const met = new Map();
  let shared = 0;
  const { right, bottom } = document.querySelector(".setup-side").getBoundingClientRect();
  for (let y = 0; y < bottom; y++) {
    for (let x = 0; x < right; x++) {
      const links = document.elementsFromPoint(x + 0.5, y + 0.5).filter((element) => element.matches(".rail a"));
      if (links.length > 1) shared++;
      for (const link of links) {
        const [x0, y0, x1, y1] = met.get(link) ?? [x, y, x, y];
        met.set(link, [Math.min(x0, x), Math.min(y0, y), Math.max(x1, x), Math.max(y1, y)]);
      }
    }
  }
  return { shared, rows: [...document.querySelectorAll(".rail li")].map((row) => {
    const link = row.querySelector("a");
    const box = row.getBoundingClientRect();
    const [x0, y0, x1, y1] = met.get(link) ?? [0, 0, -1, -1];
    return { linked: link !== null, box: [box.left, box.top, box.right, box.bottom], width: x1 - x0 + 1, height: y1 - y0 + 1 };
  }) };
})()`);

/** Lets the rail's links go back into the flow, as they are in a wide window, until the page's next load. How many rules. */
const unlay = (page) => page.evaluate(`(() => {
  let gone = 0;
  for (const sheet of document.styleSheets) for (const media of sheet.cssRules) {
    if (!media.media?.mediaText.includes("width")) continue;
    for (const rule of media.cssRules) {
      if (rule.selectorText !== ".rail li a" || rule.style.position !== "absolute") continue;
      rule.style.position = "static";
      gone += 1;
    }
  }
  return gone;
})()`);

/** From the step `step` at 720 px, a real click in the middle of each mark, each on a fresh page: the step it leaves
 * open. `bare` lays no link on its row. */
async function clickMarks(page, harness, step, bare) {
  const opened = [];
  for (let index = 0; index < SETUP_STEPS.length; index++) {
    await fresh(page, harness, `#/setup/${step}?data=demo&lang=en`);
    if (bare) await unlay(page);
    const { x, y } = await page.evaluate(`(() => {
      const box = document.querySelectorAll(".rail-mark")[${index}].getBoundingClientRect();
      return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
    })()`);
    for (const type of ["mousePressed", "mouseReleased"]) {
      await page.send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
    }
    await sleep(120);
    opened.push(await page.evaluate(`document.querySelector(".setup")?.dataset.step ?? null`));
  }
  return opened;
}

/** The rail's links reached with Shift+Tab from the main area at 720 px: for each, whether the pixels the focus changes
 * are a ring, unbroken on its four sides but for the corners, around the box of its row. */
async function rings(page) {
  const shot = async () => (await page.send("Page.captureScreenshot", { format: "png", clip: { x: 0, y: 0, width: 60, height: 400, scale: 1 } })).data;
  await page.evaluate(`document.querySelector("#main").focus()`);
  const plain = await shot();
  const { rows } = await rows720(page);
  const seen = [];
  for (let keys = 0; keys < 12 && seen.length < rows.length; keys++) {
    await page.press("Tab", 8);
    const index = await page.evaluate(`[...document.querySelectorAll(".rail li")].findIndex((row) => row.querySelector("a") === document.activeElement)`);
    if (index < 0) continue;
    const [x0, y0, x1, y1, whole] = await page.evaluate(`(async () => {
      const pixels = async (text) => {
        const image = await createImageBitmap(new Blob([Uint8Array.from(atob(text), (c) => c.charCodeAt(0))]));
        const canvas = new OffscreenCanvas(image.width, image.height).getContext("2d");
        canvas.drawImage(image, 0, 0);
        return canvas.getImageData(0, 0, image.width, image.height);
      };
      const [before, now] = [await pixels(${JSON.stringify(plain)}), await pixels(${JSON.stringify(await shot())})];
      const changed = (x, y) => [0, 1, 2].some((k) => before.data[(y * now.width + x) * 4 + k] !== now.data[(y * now.width + x) * 4 + k]);
      let [x0, y0, x1, y1] = [now.width, now.height, -1, -1];
      for (let y = 0; y < now.height; y++) for (let x = 0; x < now.width; x++) {
        if (changed(x, y)) [x0, y0, x1, y1] = [Math.min(x0, x), Math.min(y0, y), Math.max(x1, x), Math.max(y1, y)];
      }
      let whole = x1 >= 0;
      for (let x = x0 + 4; x <= x1 - 4; x++) whole &&= changed(x, y0) && changed(x, y1);
      for (let y = y0 + 4; y <= y1 - 4; y++) whole &&= changed(x0, y) && changed(x1, y);
      return [x0, y0, x1 + 1, y1 + 1, whole];
    })()`);
    const [left, top, right, bottom] = rows[index].box;
    seen.push({ index, ok: whole && x0 < left && y0 < top && x1 > right && y1 > bottom, size: `${x1 - x0} × ${y1 - y0}` });
  }
  return seen;
}

export const setup = {
  browser: true,
  async run({ ui, page, harness }) {
    const en = messages(ui, "en");
    const errors = page.consoleErrors.length;
    await page.send("Accessibility.enable");
    await page.send("DOM.enable");
    await page.send("DOM.getDocument", { depth: 0 });
    const results = [];
    const check = (name, ok, detail = "") => results.push([name, ok, detail]);

    // Acceptance 1: eight clicks, as the prototype counts them.
    const eight = await walk(page, harness, "#/setup/welcome?data=demo&lang=en&case=signedout&confirm=yes&programs=confirmed", en);
    check("eight clicks from the first screen to the control room", eight.clicked.length === 8 && eight.end === "#/brief", `${eight.clicked.length}: ${eight.clicked.join(" → ")} · ${eight.end}`);
    check("the eight clicks apply the plan and answer the probes, once each", eight.runs === JSON.stringify(["apply_plan", "refuse_probes"]), eight.runs);
    check("the setup turns nothing on: no action asked of the controller", (await page.evaluate("JSON.stringify(window.harnessActed ?? [])")) === "[]");
    const control8 = await walk(page, harness, "#/setup/welcome?data=demo&lang=en&case=signedout&programs=confirmed", en);

    // No gh: the tools say where to get it, and Continue waits.
    await fresh(page, harness, "#/setup/tools?data=demo&lang=en&case=nogh&programs=nogh");
    check("without gh the tools say where to get it, and Continue waits", (await text(page)).includes(en["setup-tools-gh-where"]) && (await disabled(page)), await text(page));
    await fresh(page, harness, "#/setup/tools?data=demo&lang=en&programs=confirmed");
    const cleanTools = !(await disabled(page));

    // The token without `project`: the command that adds it, and Continue waits.
    await fresh(page, harness, "#/setup/github?data=demo&lang=en&case=noscope");
    const scope = await page.evaluate(`document.querySelector(".setup-command code")?.textContent ?? ""`);
    check("the token without project: the command that adds it, said as a missing permission, and Continue waits", scope === "gh auth refresh -s project" && (await text(page)).includes(en["setup-github-run-refresh"]) && (await disabled(page)), scope);
    await fresh(page, harness, "#/setup/tracker?data=demo&lang=en");
    const lead = await page.evaluate(`document.querySelector(".setup-col p.lead")?.innerText.trim() ?? ""`);
    check("the lead counts the things to write, as the button does", lead.startsWith("9 things are missing") && lead.includes("private"), lead);

    // A tracker that has everything: only this computer's configuration to write, after the window's yes.
    await fresh(page, harness, "#/setup/tracker?data=demo&lang=en&case=existing&confirm=yes");
    const writeConfig = await control(page, "button", en["setup-tracker-apply-config"]);
    const allPresent = await page.evaluate(`[...document.querySelectorAll("tr[data-scope=tracker]")].every((row) => row.dataset.outcome === "present")`);
    if (writeConfig) await click(page, writeConfig);
    const onward = await control(page, "link", en["setup-next"]);
    check("a tracker that has everything: nothing on GitHub, the configuration written, then Continue", allPresent && writeConfig !== undefined && onward !== undefined, `${named(writeConfig)} · ${named(onward)}`);

    // The words of the app (#944): the list names each item for a person, with its v1 id only in the row's data, and
    // speaks of no command, option or document of the command line; the last step says the views the same way. The
    // control: the same reading of the row's id, in place of its name, finds the ids.
    const ofTheTerminal = (said) => /\binit\b|--|\bADR\b/.test(said);
    await fresh(page, harness, "#/setup/tracker?data=demo&lang=en");
    const rows = JSON.parse(await page.evaluate(`JSON.stringify([...document.querySelectorAll("tr[data-item]")].map((row) => ({ id: row.dataset.item, name: row.querySelector("th").textContent })))`));
    const rawIds = (key) => rows.filter((row) => row[key] === row.id || row[key].includes(row.id));
    const list = await text(page);
    await fresh(page, harness, "#/setup/tracker?data=demo&lang=en&case=desk");
    const deskList = await text(page);
    await fresh(page, harness, "#/setup/finish?data=demo&lang=en");
    const last = await text(page);
    check("the list and the last step speak the app's words: a name for each item, no command, option or document", rows.length > 0 && rawIds("name").length === 0 && last.includes(en["setup-item-views"]) && ![list, deskList, last].some(ofTheTerminal), rows.map((row) => row.name).join(", "));
    // The fixture copies the names the core takes from the catalog: a copy left behind would be read here as the app's.
    const NAMES = { gh: "github", repo: "repo", project: "project", status: "status", "skill:regia": "skill", "manuale:viste-del-project": "views" };
    // The one item left that is no label is the field of the projects: its id is a word of the format, as the core tells it.
    const nameOf = (id) => NAMES[id] ?? (id.includes(":") ? null : "project-field");
    const behind = rows.filter((row) => nameOf(row.id) && row.name !== en[`setup-item-${nameOf(row.id)}`]);
    const worded = new Set(rows.map((row) => nameOf(row.id)).filter(Boolean));
    check("the names in the fixture are the catalog's", behind.length === 0 && worded.size === Object.keys(NAMES).length + 1, behind.map((row) => row.name).join(", "));
    await fresh(page, harness, "#/setup/github?data=demo&lang=en&case=signedout");
    const missing = await text(page);
    check("what a step misses is said by the item's name", missing.includes(en["setup-item-github"]) && !missing.includes("Missing: gh."), missing);
    const wordsCaught = rawIds("id").length === rows.length && ofTheTerminal("Run `regia init apply`.");

    // What the guided setup leaves to the command line: another login, another tracker, another configuration.
    for (const [kind, step, command] of [
      ["login", "github", "regia init apply --owner example-org --repo tracker"],
      ["other", "tracker", `regia init apply --owner example --repo tracker --project-title "${en["setup-cli-title"]}"`],
      ["different", "tracker", "regia init derive --owner example --repo tracker --overwrite"],
    ]) {
      await fresh(page, harness, `#/setup/${step}?data=demo&lang=en&case=${kind}&confirm=yes`);
      const shown = await page.evaluate(`[...document.querySelectorAll(".setup-command code")].map((code) => code.textContent).join(" | ")`);
      const apply = await page.evaluate(`document.querySelector("button[data-primary]")?.innerText ?? ""`);
      check(`${kind}: the setup stops, writes nothing and names the command`, shown.includes(command) && !apply.startsWith("Create") && (await page.evaluate("JSON.stringify(window.harnessSetupRuns)")) === "[]", `${shown} · ${apply}`);
    }

    // The desk project: read without one first, then with the suggestion, which the field shows.
    await fresh(page, harness, "#/setup/tracker?data=demo&lang=en&case=desk");
    const reads = await page.evaluate("JSON.stringify(window.harnessSetupReads)");
    const field = await page.evaluate(`document.getElementById("setup-desk-id")?.value ?? null`);
    check("the desk project: read without one, then with the suggestion, shown in its field", reads === JSON.stringify([null, en["setup-desk-suggested"]]) && field === en["setup-desk-suggested"], `${reads} · ${field}`);

    // A read that fails, and gh not confirmed.
    await fresh(page, harness, "#/setup/github?data=demo&lang=en&case=error");
    check("a read that fails says so, with Read again", (await text(page)).includes(en["setup-read-failed"]) && (await find(page, "button", en["setup-retry"])) !== undefined, await text(page));
    await fresh(page, harness, "#/setup/github?data=demo&lang=en&case=unconfirmed");
    check("gh not confirmed: the setup does not start it and sends back to the tools", (await text(page)).includes(en["setup-missing-unconfirmed"]), await text(page));

    // The probes: a window that says no writes nothing, and the step stays; with its yes, on to the end.
    await fresh(page, harness, "#/setup/services?data=demo&lang=en");
    const grant = await control(page, "button", en["setup-probes-grant"]);
    if (grant) await click(page, grant);
    await sleep(150);
    const declined = await page.evaluate(`document.querySelector("[data-said]")?.dataset.said ?? null`);
    check("the probes: a window that says no writes nothing, and the step stays", declined === "declined" && (await hash(page)).startsWith("#/setup/services"), `${declined} ${await hash(page)}`);
    await fresh(page, harness, "#/setup/services?data=demo&lang=en&confirm=yes");
    const yes = await control(page, "button", en["setup-probes-grant"]);
    if (yes) await click(page, yes);
    await page.waitFor(`location.hash.startsWith("#/setup/finish")`, 3000).catch(() => {});
    check("the probes allowed: written after the window's yes, then the end", (await hash(page)).startsWith("#/setup/finish") && (await page.evaluate("JSON.stringify(window.harnessSetupRuns)")) === '["grant_probes"]', await hash(page));

    // The focus through a read or a write (#483/V2), each from the keyboard: «Check again», the desk project's field and
    // the apply button keep the step in the page while the core is at work, the status line says it, and the focus
    // stays on the control, or goes to Continue when the control is gone.
    const recheck = await through(page, harness, "#/setup/github?data=demo&lang=en&case=signedout&delay=700", "[data-again]", async () => {
      await focus(page, await find(page, "button", en["setup-github-recheck"]));
      await page.press("Enter");
    }, en["setup-reading"], "primary");
    check("«Check again» keeps the step and the focus while it reads, and says so; then the focus goes to Continue", recheck.ok, recheck.detail);
    const deskField = await through(page, harness, "#/setup/tracker?data=demo&lang=en&case=desk&delay=700", "#setup-desk-id", async () => {
      await page.evaluate(`(() => { const field = document.getElementById("setup-desk-id"); field.focus(); field.select(); return true; })()`);
      await page.send("Input.insertText", { text: "ideas" });
      await page.press("Enter");
    }, en["setup-reading"], "control");
    const deskReads = await page.evaluate("JSON.stringify(window.harnessSetupReads)");
    check("the desk project's field keeps the focus while the plan is read again with its name", deskField.ok && deskReads.endsWith('"ideas"]'), `${deskField.detail} · ${deskReads}`);
    const applying = await through(page, harness, "#/setup/tracker?data=demo&lang=en&confirm=yes&delay=700", "button[data-primary]", async () => {
      await focus(page, await applyButton(page));
      await page.press("Enter");
    }, en["setup-running"], "primary");
    check("the apply button keeps the focus while it writes, and says so; then the focus goes to Continue", applying.ok, applying.detail);

    // The way back (#483/V12): Settings › General opens the setup again at its last step, which lists the steps still
    // open, and the setup can be left again from there. A first start offers no way out until the tracker's step has
    // written the configuration, since the app does not work without it.
    await fresh(page, harness, "#/settings?data=demo&lang=en");
    const reopen = await control(page, "link", en["settings-setup-open"]);
    if (reopen) await click(page, reopen);
    await page.waitFor(`location.hash === "#/setup/finish" && document.querySelector(".setup")?.dataset.setup === "ready"`, 5000).catch(() => {});
    const openSteps = await page.evaluate(`document.querySelectorAll('.check[data-done="false"]').length`);
    const leave = await control(page, "link", en["setup-leave"]);
    if (leave) await click(page, leave);
    await page.waitFor(`location.hash === "#/brief"`, 3000).catch(() => {});
    check("Settings › General opens the setup again at its last step, which lists the open steps, and the setup can be left", reopen !== undefined && openSteps > 0 && leave !== undefined && (await hash(page)) === "#/brief", `${named(reopen)} · ${openSteps} open · ${named(leave)} · ${await hash(page)}`);
    // From the GitHub area too, where no tracker is configured (#483/V16); with one, the area has no such link.
    await fresh(page, harness, "#/settings/github?data=demo&lang=en&github=untracked");
    const fromGithub = await control(page, "link", en["settings-setup-open"]);
    if (fromGithub) await click(page, fromGithub);
    await page.waitFor(`location.hash === "#/setup/finish"`, 3000).catch(() => {});
    const opened = await hash(page);
    await fresh(page, harness, "#/settings/github?data=demo&lang=en");
    const linkWithTracker = (await find(page, "link", en["settings-setup-open"])) !== undefined;
    check("the GitHub area opens the setup where no tracker is configured, and only there", fromGithub !== undefined && opened === "#/setup/finish" && !linkWithTracker, `${named(fromGithub)} · ${opened} · with a tracker ${linkWithTracker}`);
    await fresh(page, harness, "#/setup/tracker?data=demo&lang=en&configured=no&confirm=yes");
    const before = (await find(page, "link", en["setup-leave"])) !== undefined;
    const firstApply = await applyButton(page);
    if (firstApply) await click(page, firstApply);
    const after = await control(page, "link", en["setup-leave"]);
    check("a first start offers no way out until the tracker's step has written the configuration", !before && after !== undefined, `before ${before} · after ${named(after)}`);

    // Forced colours (#993), at a step with others before it, which are links, and after it, which are not yet.
    await fresh(page, harness, "#/setup/tracker?data=demo&lang=en");
    const rail = await onlyCurrent(page, { entries: ".rail li", mark: "a", rules: ["ol.rail"] });
    check("forced colours: in the rail the only line is the current step's, in Highlight", rail.ok, rail.detail);

    // The rail in a narrow window (#995), whose names are out of sight: the current step's number has the line.
    const narrow = [];
    const laid = [];
    await page.resize(720, 900);
    try {
      for (const [step, done] of [["tracker", false], ["github", true]]) {
        for (const lamp of [true, false]) {
          await fresh(page, harness, `#/setup/${step}?data=demo&lang=en`);
          const as = await page.evaluate(`document.querySelector(".rail li.now")?.classList.contains("done")`);
          const mark = await onlyCurrent(page, { entries: ".rail li", mark: ".rail-mark", after: true, under: ".rail-mark", lamp, rules: [lamp ? ".rail li.now .rail-mark:" : "ol.rail li.now .rail-mark:"] });
          const where = `at a step ${done ? "already done" : "to do"}, ${lamp ? "in the lamp's colour" : "under forced colours in Highlight"}`;
          check(`720 px: the only line in the rail is under the current step's number, ${where}`, mark.ok && as === done, mark.detail);
          narrow.push([where, mark]);
        }
      }

      // The same rail under the mouse and the keyboard (#997): at the last step, whose others are all behind it, and at
      // one in the middle, with two still to reach.
      for (const step of ["finish", "tracker"]) {
        const last = SETUP_STEPS.indexOf(step);
        const wanted = SETUP_STEPS.map((id, index) => (index <= last ? id : step));
        await fresh(page, harness, `#/setup/${step}?data=demo&lang=en`);
        const { shared, rows } = await rows720(page);
        const linked = rows.filter((row) => row.linked);
        const opened = await clickMarks(page, harness, step, false);
        check(`720 px: at «${step}» a click on a step's mark opens it if it was reached, and does nothing if not`, opened.join() === wanted.join() && linked.length === last + 1, opened.join(", "));
        check(`720 px: at «${step}» each link takes at least 24 × 24 px, and no point has two`, shared === 0 && linked.every(({ width, height }) => width >= 24 && height >= 24), `${linked.map(({ width, height }) => `${width} × ${height}`).join(", ")}; ${shared} shared`);
      }
      const bareClicks = await clickMarks(page, harness, "finish", true);
      laid.push(["the clicks on the marks", bareClicks.every((id) => id === "finish"), bareClicks.join(", ")]);
      for (const forced of [false, true]) {
        const where = forced ? "under forced colours" : "in the lamp's colour";
        await emulate(page, forced);
        await fresh(page, harness, "#/setup/finish?data=demo&lang=en");
        const around = await rings(page);
        check(`720 px: the focus from the keyboard has its whole ring around each step's row, ${where}`, around.length === SETUP_STEPS.length && around.every(({ ok }) => ok), around.map(({ index, size }) => `${SETUP_STEPS[index]} ${size}`).join(", "));
        const gone = await unlay(page);
        const bare = await rings(page);
        laid.push([`the focus ring ${where}`, gone > 0 && bare.length === SETUP_STEPS.length && bare.every(({ ok }) => !ok), bare.map(({ index, size }) => `${SETUP_STEPS[index]} ${size}`).join(", ")]);
      }
    } finally {
      await emulate(page, false);
      await page.resize(1440, 900);
    }

    const caught = control8.end !== "#/brief" && cleanTools && wordsCaught;
    for (const [name, ok, detail] of results) console.log(`${ok ? "ok " : "NO "} ${name}${detail ? `  → ${detail}` : ""}`);
    const failed = results.filter(([, ok]) => !ok).length;
    console.log(`setup checks: ${results.length}; failed: ${failed}`);
    console.log(`negative control, the eight clicks with the window saying no, the clean tools, and the ids in place of the names: ${caught ? "caught" : "NOT CAUGHT"} (ended at ${control8.end} after ${control8.clicked.length} clicks; clean Continue ${cleanTools ? "enabled" : "disabled"})`);
    console.log(`negative control, the rail without its rules for forced colours: ${rail.caught ? "caught" : "NOT CAUGHT"} (${rail.control})`);
    for (const [where, mark] of narrow) console.log(`negative control, the narrow rail without its rule, ${where}: ${mark.caught ? "caught" : "NOT CAUGHT"} (${mark.control})`);
    for (const [what, fell, detail] of laid) console.log(`negative control, the narrow rail's links off their rows, ${what}: ${fell ? "caught" : "NOT CAUGHT"} (${detail})`);
    const newErrors = page.consoleErrors.slice(errors);
    console.log(`errors in the console: ${newErrors.length}`);
    for (const error of [...new Set(newErrors)].slice(0, 10)) console.log(`  ${error}`);
    return failed === 0 && caught && rail.caught && narrow.every(([, mark]) => mark.caught) && laid.every(([, fell]) => fell) && newErrors.length === 0;
  },
};

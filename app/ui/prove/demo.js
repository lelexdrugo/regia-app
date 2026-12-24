// The guided demo on a sample project (#845), in Chrome on the harness. It never opens by itself. Opened from
// Settings › General with real mouse clicks, its tour walks every step on the app's own screens with the sample's data:
// the Proposal approved, the Decision taken and written in «Done today», the console paused, an idea left, copying for
// a chat refused as not available, and a screen of the person's own data left out; then «Exit the demo» goes back to
// the same address, with the focus on the control that opened it. Through all of it the demo asks the core for nothing
// (Tauri's `invoke`, which the harness writes down) and calls none of the harness's own sources. Opened from the guided
// setup's last step, once the setup is done, it walks to the end and goes back there. In Italian it speaks the sample's
// Italian. Last the keyboard: Tab and Enter open it, walk it, take the Decision with its keys and leave it, the focus
// on each new step's words with a ring on every stop. The controls: a demo whose decision asks the core once
// (`demo=leak`), a walk that leaves by the sidebar instead of the exit, and a tour that leaves the focus where it was
// (`tourfocus=off`).
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { format, messages } from "./messages.js";
import { find, focused, named } from "./roles.js";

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

/** A click of the mouse in the middle of the node, as a person makes it. */
async function clickNode(page, backendNodeId) {
  await page.send("DOM.scrollIntoViewIfNeeded", { backendNodeId });
  const { model } = await page.send("DOM.getBoxModel", { backendNodeId });
  const [a, b, , , c, d] = model.content;
  const at = { x: (a + c) / 2, y: (b + d) / 2 };
  for (const type of ["mousePressed", "mouseReleased"]) {
    await page.send("Input.dispatchMouseEvent", { type, x: at.x, y: at.y, button: "left", clickCount: 1 });
  }
}

/** Clicks the control `role` named `name`; false when it is not there. */
async function click(page, role, name) {
  const node = await control(page, role, name);
  if (!node) return false;
  await clickNode(page, node.backendNodeId);
  await sleep(80);
  return true;
}

/** Clicks the first element `selector` matches; false when none does. */
async function clickSelector(page, selector) {
  const { root } = await page.send("DOM.getDocument", { depth: 0 });
  const { nodeId } = await page.send("DOM.querySelector", { nodeId: root.nodeId, selector });
  if (!nodeId) return false;
  const { node } = await page.send("DOM.describeNode", { nodeId });
  await clickNode(page, node.backendNodeId);
  await sleep(80);
  return true;
}

const until = (page, expression, ms = 5000) => page.waitFor(expression, ms).then(() => true, () => false);
const hash = (page) => page.evaluate("location.hash");
const step = (page) => page.evaluate(`document.querySelector("[data-demo-bar]")?.dataset.step ?? null`);
const counts = (page) => page.evaluate("({ invoked: [...(window.harnessInvoked ?? [])], outer: (window.harnessOuter ?? []).length })");
const toast = (page) => page.evaluate(`[...document.querySelectorAll(".toast, [role=status]")].map((node) => node.textContent.trim()).join(" | ")`);

/** Each step's screen, as it says it has drawn its sample. */
const READY = {
  brief: `document.querySelector("[data-brief]")?.dataset.brief === "ready" && !!document.querySelector('[data-number="7"]')`,
  proposal: `document.querySelector('[data-memo="ready"][data-number="8"]') !== null`,
  decision: `document.querySelector('[data-memo="ready"][data-number="7"]') !== null`,
  daily: `document.querySelector("[data-daily]")?.dataset.daily === "ready"`,
  moviola: `document.querySelector("[data-moviola]")?.dataset.moviola === "ready"`,
  console: `document.querySelector("[data-console]")?.dataset.console === "ready"`,
  idea: `document.querySelector("[data-idea]")?.dataset.idea === "ready"`,
};
const STEPS = Object.keys(READY);

/** Waits for the tour's step `id` and its screen's sample. */
async function reached(page, id) {
  return until(page, `document.querySelector("[data-demo-bar]")?.dataset.step === ${JSON.stringify(id)} && (${READY[id]})`, 6000);
}

/**
 * The whole tour from `route` with the mouse: open, every step with its action, then the way out (`leave`: the exit, or
 * the sidebar's brief for the control). What it saw at each step, and what the core and the harness's sources heard.
 */
async function walk(page, harness, route, en, sample, { leave = "exit", act = true } = {}) {
  await fresh(page, harness, route);
  const seen = { opened: false, steps: [], copy: "", decided: null, paused: null, idea: "", aside: false };
  const start = await counts(page);
  seen.opened = await click(page, "button", en["demo-open"]);
  const stopped = async (id, why) => {
    seen.stop = `${why} at ${id}: ${await hash(page)}, step ${await step(page)}, ${await page.evaluate(`[...document.querySelectorAll("[data-memo],[data-brief],[data-daily],[data-moviola],[data-console],[data-idea]")].map((node) => node.outerHTML.slice(0, 60)).join(" ")`)}`;
  };
  for (const id of STEPS) {
    if (id !== "brief" && !(await click(page, "button", en["demo-next"]))) {
      await stopped(id, "no Next");
      break;
    }
    if (!(await reached(page, id))) {
      await stopped(id, "not reached");
      break;
    }
    seen.steps.push(id);
    if (id === "brief") {
      seen.row =await page.evaluate(`document.querySelector('[data-number="7"] .qrow-title')?.textContent.trim() ?? ""`);
      seen.rowExpected = sample.text["task-7"].en;
      seen.heading = named(await focused(page));
    }
    if (!act) continue;
    if (id === "proposal") {
      await click(page, "button", en["memo-copy"]);
      await sleep(150);
      seen.copy = await toast(page);
      await click(page, "button", en["proposal-approve"]);
      // During the tour a decision lands back on the brief, where «Done today» shows it.
      seen.approved = await until(page, `location.hash === "#/brief" && document.querySelector('[data-done="8"]') !== null`, 3000);
    } else if (id === "decision") {
      await clickSelector(page, 'input[name="memo-choice"][value="B"]');
      await click(page, "button", format(en["memo-confirm"], { choice: "B" }));
      seen.landed = await until(page, `location.hash === "#/brief" && document.querySelector('[data-done="7"]') !== null`, 3000);
      // Written only after its eight seconds: the source's answer is what this waits for.
      await until(page, `document.querySelector('[data-done="7"]')?.dataset.state === "written"`, 12_000);
      seen.decided = await page.evaluate(`document.querySelector('[data-done="7"]')?.dataset.state ?? null`);
    } else if (id === "daily") {
      // Closing writes a note in the person's own folder: the demo refuses it, and says why.
      await click(page, "button", en["daily-close"]);
      await until(page, `document.querySelector(".daily-close")?.textContent.includes(${JSON.stringify(en["demo-unavailable"])}) === true`, 3000);
      seen.close = await page.evaluate(`document.querySelector(".daily-close")?.textContent.replace(/\\s+/g, " ").trim() ?? ""`);
    } else if (id === "console") {
      await clickSelector(page, '[data-action="pause"]');
      await until(page, `document.querySelector(".pill[data-state]")?.dataset.state === "paused"`, 3000);
      seen.paused = await page.evaluate(`document.querySelector(".pill[data-state]")?.dataset.state ?? null`);
      // A screen of the person's own data, from the sidebar: the demo leaves it out.
      await click(page, "link", en["nav-settings"]);
      seen.aside = await until(page, `document.querySelector("[data-demo-aside]") !== null`, 3000);
      await click(page, "button", en["demo-back"]);
      await click(page, "button", en["demo-next"]);
      await reached(page, "console");
    } else if (id === "idea") {
      // The person's own draft is not the demo's: the field starts empty.
      seen.draftShown = await page.evaluate(`document.getElementById("idea-text")?.value ?? null`);
      await page.evaluate(`document.getElementById("idea-text")?.focus()`);
      await page.send("Input.insertText", { text: "A stall for the garden's honey" });
      await click(page, "button", en["idea-submit"]);
      await until(page, `document.getElementById("idea-outcome") !== null`, 3000);
      seen.idea = await page.evaluate(`document.getElementById("idea-outcome")?.textContent.trim() ?? ""`);
    }
  }
  const during = await counts(page);
  seen.invoked = during.invoked.slice(start.invoked.length);
  seen.outer = during.outer - start.outer;
  if (leave === "exit") {
    await click(page, "button", en["demo-exit"]);
  } else {
    await click(page, "link", en["nav-brief"]);
  }
  await until(page, `location.hash === ${JSON.stringify(route)} && !document.querySelector("[data-demo-bar]")`, 3000);
  await sleep(200);
  seen.back = await hash(page);
  seen.bar = await page.evaluate(`!!document.querySelector("[data-demo-bar]")`);
  seen.focus = named(await focused(page));
  return seen;
}

/** Whether the element with the focus shows a ring: the outline `:focus-visible` draws. */
const ring = (page) => page.evaluate(`(() => { const el = document.activeElement; if (!el || el === document.body) return false; const style = getComputedStyle(el); return style.outlineStyle !== "none" && parseFloat(style.outlineWidth) > 0; })()`);

/** Presses Tab until the focus is on the control `role` named `name`, then Shift+Tab from where the walk was left if Tab
 * did not reach it (the bar is above the screen, before it in the page's order): how many presses, or none. */
async function tabTo(page, role, name, most = 40) {
  for (const shift of [0, 8]) {
    for (let presses = 1; presses <= most; presses++) {
      await page.press("Tab", shift);
      const node = await focused(page);
      if (node && node.role === role && node.name === name) return presses;
    }
  }
  return null;
}

/** The tour by the keyboard alone from `route`: what held the focus after each Enter, and whether each stop had a ring. */
async function keys(page, harness, route, en) {
  await fresh(page, harness, route);
  const stops = [];
  const rings = [];
  const opener = await tabTo(page, "button", en["demo-open"], 60);
  rings.push(await ring(page));
  if (opener === null) return { stops, rings, opener, end: await hash(page), focus: "nothing" };
  await page.press("Enter");
  await sleep(150);
  stops.push(named(await focused(page)));
  for (let index = 1; index < STEPS.length; index++) {
    const presses = await tabTo(page, "button", en["demo-next"]);
    rings.push(await ring(page));
    if (presses === null) break;
    await page.press("Enter");
    await reached(page, STEPS[index]);
    await sleep(100);
    stops.push(named(await focused(page)));
    rings.push(await ring(page));
    if (STEPS[index] === "decision") {
      // The memo's own keys: a digit chooses, Enter confirms, and the tour's brief shows it in «Done today».
      await page.press("2");
      await page.press("Enter");
      const landed = await until(page, `location.hash === "#/brief" && document.querySelector('[data-done="7"]') !== null`, 3000);
      stops.push(landed ? "decided" : `not decided, at ${await hash(page)}`);
    }
  }
  const exit = await tabTo(page, "button", en["demo-exit"]);
  rings.push(await ring(page));
  if (exit !== null) {
    await page.press("Enter");
    await until(page, `location.hash === ${JSON.stringify(route)}`, 3000);
    await sleep(200);
  }
  return { stops, rings, opener, end: await hash(page), focus: named(await focused(page)) };
}

export const demo = {
  browser: true,
  async run({ ui, page, harness }) {
    const en = messages(ui, "en");
    const sample = JSON.parse(readFileSync(join(ui, "src/lib/demo/sample.json"), "utf8"));
    const errors = page.consoleErrors.length;
    await page.send("Accessibility.enable");
    await page.send("DOM.enable");
    await page.send("DOM.getDocument", { depth: 0 });
    const results = [];
    const check = (name, ok, detail = "") => results.push([name, ok, detail]);
    const stepName = (index, id) => `heading ${JSON.stringify(format(en["demo-step"], { n: index + 1, total: STEPS.length, title: en[`demo-step-${id}`] }))}`;

    // Never by itself: neither Settings nor the setup's last step shows the demo until it is asked for.
    await fresh(page, harness, "#/settings?data=demo&lang=en");
    const quietSettings = !(await page.evaluate(`!!document.querySelector("[data-demo-bar]")`));
    await fresh(page, harness, "#/setup/finish?data=demo&lang=en&case=existing");
    const quietSetup = !(await page.evaluate(`!!document.querySelector("[data-demo-bar]")`));
    check("the demo never opens by itself, on Settings nor on the setup's last step", quietSettings && quietSetup);

    // Acceptance 1 and 2, from Settings › General, with a draft of the person's own idea on this computer, which the
    // demo must neither show nor replace.
    const settings = "#/settings?data=demo&lang=en";
    const draft = JSON.stringify({ project: "alpha", text: "My own idea, not the demo's", discuss: false });
    await page.evaluate(`localStorage.setItem("idea-draft", ${JSON.stringify(draft)})`);
    const walked = await walk(page, harness, settings, en, sample);
    const draftAfter = await page.evaluate(`localStorage.getItem("idea-draft")`);
    await page.evaluate(`localStorage.removeItem("idea-draft")`);
    check("Settings › General opens the demo, at its first step on the brief, with the focus on the step's words", walked.opened && walked.steps[0] === "brief" && walked.heading === stepName(0, "brief"), `${walked.opened} · ${walked.steps[0]} · ${walked.heading}`);
    check("the brief shows the sample project, not the harness's fixtures", walked.row === walked.rowExpected, `${walked.row}`);
    check("every step of the tour is reached, each on its screen with the sample's data", walked.steps.join(",") === STEPS.join(","), `${walked.steps.join(" → ")}${walked.stop ? ` · ${walked.stop}` : ""}`);
    check("copying for a chat says it is not available in the demo", walked.copy.includes(en["demo-unavailable"]), walked.copy);
    check("during the tour the Proposal approved and the Decision confirmed each land on the brief, in «Done today»", walked.approved === true && walked.landed === true, `${walked.approved} · ${walked.landed}`);
    check("the Decision taken in the demo is written in «Done today», after its seconds", walked.decided === "written", String(walked.decided));
    check("closing the dailies, which writes a note, says it is not available in the demo", (walked.close ?? "").includes(en["daily-close-failed"]) && (walked.close ?? "").includes(en["demo-unavailable"]), walked.close ?? "");
    check("the console's pause changes the demo's own state", walked.paused === "paused", String(walked.paused));
    check("Settings, during the demo, says it is not part of it", walked.aside === true);
    check("an idea left in the demo goes to the sample's Inbox, as the next number", walked.idea.includes("#17"), walked.idea);
    check("the person's own draft of an idea is neither shown in the demo nor replaced by it", walked.draftShown === "" && draftAfter === draft, `${JSON.stringify(walked.draftShown)} · ${draftAfter === draft ? "kept" : draftAfter}`);
    check("through the whole tour the demo asks the core for nothing, the Decision included", walked.invoked.length === 0, walked.invoked.join(", ") || "none");
    check("through the whole tour the demo calls none of the harness's own sources", walked.outer === 0, String(walked.outer));
    check("«Exit the demo» goes back to the same address, the bar gone, the focus on the control that opened it", walked.back === settings && !walked.bar && walked.focus === `button ${JSON.stringify(en["demo-open"])}`, `${walked.back} · bar ${walked.bar} · ${walked.focus}`);

    // From the guided setup's last step, once the setup is done: the probes answered, then the demo and back.
    await fresh(page, harness, "#/setup/tracker?data=demo&lang=en&confirm=yes&programs=confirmed");
    await until(page, `document.querySelector("button[data-primary]:not([disabled])")?.innerText.trim().startsWith("Create") === true`, 5000);
    await clickSelector(page, "button[data-primary]:not([disabled])");
    await click(page, "link", en["setup-next"]);
    await click(page, "button", en["setup-probes-refuse"]);
    await until(page, `location.hash === "#/setup/finish" && document.querySelector(".setup")?.dataset.setup === "ready"`, 5000);
    const done = await page.evaluate(`document.querySelectorAll('.check[data-done="false"]').length === 0 && document.querySelectorAll('.check[data-done="true"]').length > 0`);
    const fromSetup = { opened: await click(page, "button", en["demo-open"]), steps: [] };
    for (const id of STEPS) {
      if (id !== "brief" && !(await click(page, "button", en["demo-next"]))) break;
      if (!(await reached(page, id))) break;
      fromSetup.steps.push(id);
    }
    await click(page, "button", en["demo-exit"]);
    await until(page, `location.hash === "#/setup/finish" && document.querySelector(".setup")?.dataset.setup === "ready"`, 5000);
    await until(page, `document.activeElement?.hasAttribute("data-demo-open") === true`, 3000);
    const setupFocus = named(await focused(page));
    check("the setup's last step, the setup done, opens the demo, walks it whole and goes back there, the focus on its control", done && fromSetup.opened && fromSetup.steps.length === STEPS.length && (await hash(page)) === "#/setup/finish" && setupFocus === `button ${JSON.stringify(en["demo-open"])}`, `${done} · ${fromSetup.steps.join(" → ")} · ${await hash(page)} · ${setupFocus}`);

    // In Italian, the sample speaks Italian.
    await fresh(page, harness, "#/settings?data=demo&lang=it");
    await click(page, "button", messages(ui, "it")["demo-open"]);
    await reached(page, "brief");
    const italian = await page.evaluate(`document.querySelector('[data-number="7"] .qrow-title')?.textContent.trim() ?? ""`);
    check("in Italian the sample's texts are its Italian ones", italian === sample.text["task-7"].it, italian);

    // Acceptance 3: the keyboard alone.
    const typed = await keys(page, harness, settings, en);
    const expected = [stepName(0, "brief"), ...STEPS.slice(1).map((id, index) => stepName(index + 1, id))];
    const headings = typed.stops.filter((stop) => stop.startsWith("heading"));
    check("Tab and Enter open the demo, walk every step with the focus on each new step's words, and leave it", typed.opener !== null && headings.join(" | ") === expected.join(" | ") && typed.end === settings && typed.focus === `button ${JSON.stringify(en["demo-open"])}`, `${typed.stops.join(" → ")} · ${typed.end} · ${typed.focus}`);
    check("the Decision is taken from the keyboard with a digit and Enter", typed.stops.includes("decided"), typed.stops.find((stop) => stop.includes("decided")) ?? "no decision");
    check("a ring on every stop of the keyboard's walk", typed.rings.length > STEPS.length && typed.rings.every(Boolean), typed.rings.map((on) => (on ? "1" : "0")).join(""));

    // The controls.
    const leak = await walk(page, harness, "#/settings?data=demo&lang=en&demo=leak", en, sample, { act: true });
    const stray = await walk(page, harness, settings, en, sample, { leave: "sidebar", act: false });
    const stuck = await keys(page, harness, "#/settings?data=demo&lang=en&tourfocus=off", en);
    const stuckHeadings = stuck.stops.filter((stop) => stop.startsWith("heading"));
    const caught = {
      leak: leak.invoked.length > 0,
      stray: !(stray.back === settings && !stray.bar),
      focus: stuckHeadings.join(" | ") !== expected.join(" | "),
    };

    for (const [name, ok, detail] of results) console.log(`${ok ? "ok " : "NO "} ${name}${detail ? `  → ${detail}` : ""}`);
    const failed = results.filter(([, ok]) => !ok).length;
    console.log(`demo checks: ${results.length}; failed: ${failed}`);
    console.log(`negative control, a demo whose decision asks the core once: ${caught.leak ? "caught" : "NOT CAUGHT"} (${leak.invoked.join(", ") || "nothing asked"})`);
    console.log(`negative control, a walk that leaves by the sidebar: ${caught.stray ? "caught" : "NOT CAUGHT"} (at ${stray.back}, bar ${stray.bar})`);
    console.log(`negative control, a tour that leaves the focus where it was: ${caught.focus ? "caught" : "NOT CAUGHT"} (${stuck.stops.slice(0, 3).join(" → ")})`);
    const newErrors = page.consoleErrors.slice(errors).filter((error) => !error.includes("the harness has no core"));
    console.log(`errors in the console: ${newErrors.length}`);
    for (const error of [...new Set(newErrors)].slice(0, 10)) console.log(`  ${error}`);
    return failed === 0 && caught.leak && caught.stray && caught.focus && newErrors.length === 0;
  },
};


// The settings' finishing touches, each with a negative control of its own:
// - the budget: with a timed change of the policy in use, choosing only a new duration turns «Save» on, and the
//   request sent carries the duration and none of the values, which stay as they were; with no change in use, a
//   duration alone leaves «Save» off;
// - the time: with a time zone fixed far from UTC (Honolulu, ten hours behind), the dailies' last chat, a program's
//   refused start and the end of the budget's change read in that zone's time, in both languages, never as the core's
//   UTC instant; in UTC the same pages read another day and hour, so the zone is what moved them;
// - the GitHub area: each case of the account has its own sentence, and the tracker its own;
// - the dailies' configuration file: the line that says it is not committed shows only when it is not;
// - the console: the starts the check refused show, with the link to the area of the programs, and none shows none;
// - the keyboard alone on what these touches added: the GitHub area's link and «Read again», the console's link, and
//   the budget's new duration chosen with the arrows;
// - the current entry (#993): under the area open, and under no other, a line of 1 px in the lamp's colour, as wide as
//   the name, and no name moves from one area to the next; under forced colours, there and in the sidebar, a line in the
//   system's highlight under the current entry alone;
// - the sidebar folded to its icons (#995), in a window 720 px wide under forced colours: in three sections, the line is
//   under the current entry's icon alone, as wide as the icon, and no icon moves from one section to the next.
import { emulate, onlyCurrent, sameColour } from "./forced.js";
import { messages } from "./messages.js";
import { find, focus, focused, named } from "./roles.js";
import { open, show } from "./views.js";

const HONOLULU = "Pacific/Honolulu";

async function zone(page, timezoneId) {
  await page.send("Emulation.setTimezoneOverride", { timezoneId });
}

const text = (selector) => `document.querySelector(${JSON.stringify(selector)})?.textContent ?? ""`;

async function budget(page, harness) {
  const results = [];
  const save = `[...document.querySelectorAll(".lever-actions button")][0]`;
  await open(page, harness, "#/settings/budget?data=demo&levers=override");
  results.push(["budget: «Save» is off before any change", await page.evaluate(`${save}.disabled`)]);
  await page.evaluate(`document.querySelector('input[name="budget-expiry"][value="3d"]').click(); true`);
  await page.waitFor(`!${save}.disabled`, 3000).catch(() => {});
  results.push(["budget: a new duration alone turns «Save» on", !(await page.evaluate(`${save}.disabled`))]);
  await page.evaluate(`window.harnessBudget = []; ${save}.click(); true`);
  await page.waitFor(`(window.harnessBudget ?? []).length === 1`, 3000).catch(() => {});
  const sent = await page.evaluate(`JSON.stringify((window.harnessBudget ?? [])[0] ?? null)`);
  const request = JSON.parse(sent);
  const values = ["automatic_max_pct", "backfill_max_pct", "open_per_project", "new_per_week", "proposal_caps", "backfill"];
  results.push([
    `budget: the request is the duration alone ${sent}`,
    request !== null && request.expiry === "until" && request.until === "3d" && values.every((key) => !(key in request)),
  ]);
  const automatic = await page.evaluate(`document.querySelector('#setting-budget-automatic')?.closest("section")?.querySelector("input")?.value ?? ""`);
  results.push([`budget: the values in use stay (${automatic})`, automatic === "90"]);

  // The control: with no change of the policy in use, a duration alone has nothing to time.
  await open(page, harness, "#/settings/budget?data=demo&levers=off");
  await page.evaluate(`document.querySelector('input[name="budget-expiry"][value="3d"]').click(); true`);
  const controlOff = await page.evaluate(`${save}.disabled`);
  return { results, control: controlOff };
}

/** The pages with an instant of the core, and what each must read in Honolulu and in UTC, in each language. The
 * hours are matched alone: ICU puts its own spaces around them. */
const INSTANTS = [
  {
    route: "#/settings/dailies?data=demo&dailies=open",
    selector: ".lever-body .warning",
    core: "2026-12-22T08:10:21Z",
    honolulu: { en: ["Dec 21, 2026", "10:10"], it: ["21 dic 2026", "22:10"] },
    utc: { en: ["Dec 22, 2026", "8:10"], it: ["22 dic 2026", "08:10"] },
  },
  {
    route: "#/settings/programs?data=demo&programs=mixed",
    selector: "tr[data-program] .warning",
    core: "2026-12-23T08:15:00Z",
    honolulu: { en: ["Dec 22, 2026", "10:15"], it: ["22 dic 2026", "22:15"] },
    utc: { en: ["Dec 23, 2026", "8:15"], it: ["23 dic 2026", "08:15"] },
  },
  {
    route: "#/settings/budget?data=demo&levers=override",
    selector: ".lever-body",
    core: "2026-12-30T22:59:00Z",
    honolulu: { en: ["Dec 30, 2026", "12:59"], it: ["30 dic 2026", "12:59"] },
    utc: { en: ["Dec 30, 2026", "10:59"], it: ["30 dic 2026", "22:59"] },
  },
];

async function instants(page, harness, zoneId, expect) {
  const results = [];
  await zone(page, zoneId);
  for (const language of ["en", "it"]) {
    for (const item of INSTANTS) {
      await open(page, harness, `${item.route}&lang=${language}`);
      const shown = await page.evaluate(text(item.selector));
      const wanted = item[expect][language];
      results.push([`${zoneId} ${language} ${item.route}: ${wanted.join(" ")} in «${shown.slice(0, 120)}»`, wanted.every((part) => shown.includes(part)) && !shown.includes(item.core)]);
    }
  }
  await zone(page, "");
  return results;
}

/** The GitHub area's sentence of each case, in English: the account's, then the tracker's. */
async function github(page, harness, catalog) {
  const results = [];
  const cases = [
    ["in", "settings-github-signed-in"],
    ["out", "settings-github-signed-out"],
    ["refused", "settings-github-refused"],
    ["missing", "settings-github-missing"],
    ["unconfirmed", "settings-github-unconfirmed"],
    ["late", "settings-github-late"],
    ["failed", "settings-github-failed"],
  ];
  const seen = new Set();
  for (const [state, id] of cases) {
    await open(page, harness, `#/settings/github?data=demo&github=${state}`);
    const shown = await page.evaluate(text("[data-account]"));
    const head = catalog[id].split("{")[0].trim();
    seen.add(shown);
    results.push([`github ${state}: «${shown}»`, shown.startsWith(head) && !/gh[opsu]_|token/i.test(shown)]);
  }
  results.push(["github: a sentence of its own for each case", seen.size === cases.length]);
  for (const [state, marker, id] of [
    ["in", "configured", "settings-github-repo"],
    ["untracked", "not_configured", "settings-github-not-configured"],
    ["unreadable", "unreadable", "settings-github-unreadable"],
  ]) {
    await open(page, harness, `#/settings/github?data=demo&github=${state}`);
    const shown = await page.evaluate(text(`[data-tracker="${marker}"]`));
    results.push([`github tracker ${state}: «${shown.slice(0, 100)}»`, shown.startsWith(catalog[id].split("{")[0].trim())]);
  }
  await open(page, harness, "#/settings/github?data=demo&github=unconfirmed");
  results.push(["github: not confirmed links to the programs", await page.evaluate(`!!document.querySelector('.lever-body a[href="#/settings/programs"]')`)]);
  return results;
}

async function uncommitted(page, harness) {
  const results = [];
  const line = `!!document.querySelector('[data-file="uncommitted"]')`;
  await open(page, harness, "#/settings/dailies?data=demo&dailiesfile=uncommitted");
  const shown = await page.evaluate(text('[data-file="uncommitted"]'));
  results.push([`dailies: the line for the file not committed «${shown.slice(0, 80)}»`, shown.includes("config/controller.json")]);
  for (const state of ["clean", "norepo", "unknown"]) {
    await open(page, harness, `#/settings/dailies?data=demo&dailiesfile=${state}`);
    results.push([`dailies: no line when the file is ${state}`, !(await page.evaluate(line))]);
  }
  return results;
}

async function refused(page, harness) {
  const results = [];
  await open(page, harness, "#/console?data=demo&refused=1");
  const rows = await page.evaluate(`[...document.querySelectorAll("[data-refused] li")].map((li) => li.dataset.program)`);
  results.push([`console: the refused starts show (${rows.join(", ")})`, rows.length === 2 && rows.includes("git") && rows.includes("orca")]);
  results.push(["console: they link to the programs", await page.evaluate(`!!document.querySelector('[data-refused] a[href="#/settings/programs"]')`)]);
  await open(page, harness, "#/console?data=demo");
  results.push(["console: none refused, no section", !(await page.evaluate(`!!document.querySelector("[data-refused]")`))]);
  return results;
}

/** The keyboard alone: Tab, Enter and the arrows, on the controls these touches added. */
async function keys(page, harness, catalog) {
  const results = [];
  const hash = () => page.evaluate("location.hash");
  const reads = () => page.evaluate("window.harnessGithubReads ?? 0");
  // GitHub, gh not confirmed: Tab goes from the link to «Read again», Enter there reads gh once more, and Enter on
  // the link opens the area of the programs.
  await open(page, harness, "#/settings/github?data=demo&github=unconfirmed");
  const link = await find(page, "link", catalog["settings-github-programs"]);
  const retry = await find(page, "button", catalog["settings-github-retry"]);
  results.push([`keys: the GitHub area's link and «Read again» (${named(link)}, ${named(retry)})`, link !== undefined && retry !== undefined]);
  if (link && retry) {
    await focus(page, link);
    await page.press("Tab");
    const next = await focused(page);
    results.push([`keys: Tab goes from the link to «Read again» (${named(next)})`, next?.backendNodeId === retry.backendNodeId]);
    // The harness keeps its page from one route to the next, so the reads are counted from here.
    const first = await reads();
    await page.press("Enter");
    await page.waitFor(`window.harnessGithubReads === ${first + 1}`, 3000).catch(() => {});
    const then = await reads();
    results.push([`keys: Enter on «Read again» reads gh once more (${first} → ${then})`, then === first + 1]);
    const again = await find(page, "link", catalog["settings-github-programs"]);
    if (again) {
      await focus(page, again);
      await page.press("Enter");
      await page.waitFor(`location.hash.startsWith("#/settings/programs")`, 3000).catch(() => {});
    }
    results.push([`keys: Enter on the link opens the programs (${await hash()})`, (await hash()).startsWith("#/settings/programs")]);
  }
  // The console: the link from the refused starts opens the area of the programs with Enter.
  await open(page, harness, "#/console?data=demo&refused=1");
  const programs = await find(page, "link", catalog["console-refused-programs"]);
  if (programs) {
    await focus(page, programs);
    await page.press("Enter");
    await page.waitFor(`location.hash.startsWith("#/settings/programs")`, 3000).catch(() => {});
  }
  results.push([`keys: the console's link opens the programs with Enter (${named(programs)} → ${await hash()})`, programs !== undefined && (await hash()).startsWith("#/settings/programs")]);
  // The budget, a timed change in use: two arrows from «keep» go past «never» to the first duration, which alone
  // turns «Save» on.
  await open(page, harness, "#/settings/budget?data=demo&levers=override");
  const save = `[...document.querySelectorAll(".lever-actions button")][0]`;
  const checked = `document.querySelector('input[name="budget-expiry"]:checked')`;
  const before = await page.evaluate(`${checked}?.value ?? ""`);
  await page.evaluate(`${checked}?.focus(); true`);
  await page.press("ArrowDown");
  await page.press("ArrowDown");
  await page.waitFor(`!${save}.disabled`, 3000).catch(() => {});
  const after = await page.evaluate(`${checked}?.value ?? ""`);
  results.push([
    `keys: the arrows choose a duration (${before} → ${after}), which alone turns «Save» on`,
    before === "keep" && after === "12h" && !(await page.evaluate(`${save}.disabled`)),
  ]);
  return results;
}

const AREAS = ["general", "services", "projects", "budget", "dailies", "programs", "github"];

/** The settings' areas opened in turn in one page of their own, named `load`, with `rules` after the page's own: what is
 * wrong with the line of the current one, and the names that moved from where the first area had them. */
async function areas(page, harness, load, rules = []) {
  const wrong = [];
  const moved = [];
  let first;
  for (const area of AREAS) {
    const route = `#/settings/${area}?data=demo&lang=en`;
    if (first) {
      await show(page, route);
    } else {
      await open(page, `${harness}?load=${load}`, route);
      await page.evaluate(`document.fonts.ready.then(() => { const sheet = document.styleSheets[0]; for (const rule of ${JSON.stringify(rules)}) sheet.insertRule(rule, sheet.cssRules.length); return true; })`);
    }
    const { lamp, links } = await page.evaluate(`(() => {
      const probe = document.createElement("span");
      probe.style.color = "var(--accent)";
      document.body.append(probe);
      const lamp = getComputedStyle(probe).color;
      probe.remove();
      const links = [...document.querySelectorAll(".settings-nav a")].map((link) => {
        const range = document.createRange();
        range.selectNodeContents(link);
        const [name, box, style] = [range.getBoundingClientRect(), link.getBoundingClientRect(), getComputedStyle(link)];
        return {
          name: link.textContent.trim(),
          current: link.getAttribute("aria-current") === "page",
          at: [name.left, name.top],
          line: [Number.parseFloat(style.borderBottomWidth), style.borderBottomColor],
          under: box.bottom >= name.bottom,
          off: Math.max(Math.abs(box.left - name.left), Math.abs(box.right - name.right)),
        };
      });
      return { lamp, links };
    })()`);
    const current = links.filter((link) => link.current);
    if (links.length !== AREAS.length || current.length !== 1) wrong.push(`${area}: ${current.length} current of ${links.length}`);
    for (const { name, current: on, line: [width, colour], under, off } of links) {
      if (on && !(width === 1 && sameColour(colour, lamp) && under && off <= 1)) wrong.push(`${area}: «${name}» ${width}px ${colour}, ${off.toFixed(2)} px off the name`);
      if (!on && !sameColour(colour, "rgba(0, 0, 0, 0)")) wrong.push(`${area}: «${name}» ${colour}`);
    }
    first ??= links;
    for (const [i, { name, at }] of links.entries()) {
      if (at.some((value, axis) => Math.abs(value - first[i].at[axis]) > 0.01)) moved.push(`${area}: «${name}»`);
    }
  }
  return { wrong, moved };
}

/** The current entry (#993): the settings' areas, then forced colours there and in the sidebar, each with its controls. */
async function current(page, harness) {
  const shown = await areas(page, harness, "areas");
  const thick = await areas(page, harness, "areas-thick", [".settings-nav a { border-bottom-width: 2px; }"]);
  const roomless = await areas(page, harness, "areas-roomless", [".settings-nav a:not([aria-current]) { border-bottom-width: 0; }"]);
  const results = [
    [`areas: a line of 1 px in the lamp's colour under the current one alone, as wide as its name ${shown.wrong.join("; ")}`, shown.wrong.length === 0],
    [`areas: no name moves from one area to the next ${shown.moved.join("; ")}`, shown.moved.length === 0],
  ];
  const controls = [
    ["the areas with the line of 2 px they had", thick.wrong.length === AREAS.length, `${thick.wrong.length} of ${AREAS.length} areas wrong`],
    ["a line that takes its room only under the current area", roomless.moved.length > 0, `${roomless.moved.length} names moved`],
  ];
  // The rule under all the areas counts as one more entry: it touches their lines, and must not be seen as theirs.
  for (const [load, name, place] of [
    ["forced-areas", "the settings' areas", { entries: ".settings-nav, .settings-nav a", rules: ["nav.settings-nav"] }],
    ["forced-sidebar", "the sidebar", { entries: ".sidebar .nav-item", mark: ".nav-text", rules: [".nav-"] }],
  ]) {
    await open(page, `${harness}?load=${load}`, "#/settings/budget?data=demo&lang=en&levers=on");
    const forced = await onlyCurrent(page, place);
    results.push([`forced colours: in ${name} the only line is the current entry's, in Highlight  → ${forced.detail}`, forced.ok]);
    controls.push([`${name} without their rules for forced colours`, forced.caught, forced.control]);
  }
  return { results, controls };
}

/** The sidebar folded to its icons (#995), under forced colours, in three sections: the line of the current one, and
 * where the icons are, which a line that takes its room would move. */
async function folded(page, harness) {
  const results = [];
  const controls = [];
  const icons = () => page.evaluate(`[...document.querySelectorAll(".nav-item .icon")].map((icon) => { const { left, top } = icon.getBoundingClientRect(); return [left, top]; })`);
  const place = { entries: ".sidebar .nav-item", after: true, under: ".icon", rules: [".nav-item.on:"] };
  let first;
  let widest = 0;
  const unmoved = [];
  await page.resize(720, 900);
  try {
    for (const section of ["brief", "console", "settings"]) {
      await open(page, `${harness}?load=folded-${section}`, `#/${section}?data=demo&lang=en`);
      await emulate(page, true);
      const at = await icons();
      first ??= at;
      const far = (places) => (places.length === first.length ? Math.max(...places.flat().map((value, i) => Math.abs(value - first.flat()[i]))) : Number.POSITIVE_INFINITY);
      widest = Math.max(widest, far(at));
      await page.evaluate(`(() => { const sheet = document.styleSheets[0]; sheet.insertRule(".nav-item.on::after { position: static !important; }", sheet.cssRules.length); return true; })()`);
      if (far(await icons()) === 0) unmoved.push(section);
      await page.evaluate(`(() => { const sheet = document.styleSheets[0]; sheet.deleteRule(sheet.cssRules.length - 1); return true; })()`);
      const forced = await onlyCurrent(page, place);
      results.push([`forced colours, 720 px: in the sidebar's icons, at ${section}, the only line is under the current one, in Highlight, as wide as it  → ${forced.detail}`, forced.ok]);
      controls.push([`the sidebar's icons at ${section} without their rule for forced colours`, forced.caught, forced.control]);
    }
  } finally {
    await emulate(page, false);
    await page.resize(1440, 900);
  }
  results.push([`720 px: no icon of the sidebar moves from one section to the next (${first.length} icons, ${widest} px)`, first.length > 0 && widest === 0]);
  controls.push(["a line that takes its room beside the current icon", unmoved.length === 0, unmoved.length ? `no icon moved at ${unmoved.join(", ")}` : "the icon moved in every section"]);
  return { results, controls };
}

export const settings = {
  browser: true,
  async run({ ui, page, harness }) {
    const errors = page.consoleErrors.length;
    const catalog = messages(ui, "en");
    const shown = await budget(page, harness);
    const marked = await current(page, harness);
    const narrow = await folded(page, harness);
    const results = [
      ...shown.results,
      ...(await instants(page, harness, HONOLULU, "honolulu")),
      ...(await github(page, harness, catalog)),
      ...(await uncommitted(page, harness)),
      ...(await refused(page, harness)),
      ...(await keys(page, harness, catalog)),
      ...marked.results,
      ...narrow.results,
    ];
    // The control of the time: the same pages in UTC read the core's day and hour, which Honolulu moved.
    const utc = await instants(page, harness, "UTC", "utc");
    const zoneMoved = utc.every(([, ok]) => ok);
    for (const [name, ok] of results) console.log(`${ok ? "ok " : "NO "} ${name}`);
    for (const [name, ok] of utc) console.log(`${ok ? "ok " : "NO "} control: ${name}`);
    const failed = results.filter(([, ok]) => !ok).length;
    console.log(`checks: ${results.length}; failed: ${failed}`);
    console.log(`negative control, a duration alone with no change in use: ${shown.control ? "caught (Save stays off)" : "NOT CAUGHT"}`);
    console.log(`negative control, the same instants in UTC: ${zoneMoved ? "caught (another day and hour)" : "NOT CAUGHT"}`);
    const controls = [...marked.controls, ...narrow.controls];
    for (const [name, caught, detail] of controls) console.log(`negative control, ${name}: ${caught ? "caught" : "NOT CAUGHT"} (${detail})`);
    const newErrors = page.consoleErrors.slice(errors);
    console.log(`errors in the console: ${newErrors.length}`);
    for (const error of [...new Set(newErrors)].slice(0, 10)) console.log(`  ${error}`);
    return failed === 0 && shown.control && zoneMoved && controls.every(([, caught]) => caught) && newErrors.length === 0;
  },
};

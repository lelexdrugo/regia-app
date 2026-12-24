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
//   the budget's new duration chosen with the arrows.
import { messages } from "./messages.js";
import { find, focus, focused, named } from "./roles.js";
import { open } from "./views.js";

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

export const settings = {
  browser: true,
  async run({ ui, page, harness }) {
    const errors = page.consoleErrors.length;
    const catalog = messages(ui, "en");
    const shown = await budget(page, harness);
    const results = [
      ...shown.results,
      ...(await instants(page, harness, HONOLULU, "honolulu")),
      ...(await github(page, harness, catalog)),
      ...(await uncommitted(page, harness)),
      ...(await refused(page, harness)),
      ...(await keys(page, harness, catalog)),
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
    const newErrors = page.consoleErrors.slice(errors);
    console.log(`errors in the console: ${newErrors.length}`);
    for (const error of [...new Set(newErrors)].slice(0, 10)) console.log(`  ${error}`);
    return failed === 0 && shown.control && zoneMoved && newErrors.length === 0;
  },
};

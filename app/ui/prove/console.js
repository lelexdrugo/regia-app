// The console (#481): what it shows of the core's feed, read on the page against harness/console.json. The log is
// the rounds and the owner's actions newest first, in the order they happened, each saying who did it: a new entry
// goes on top and nothing else moves, and a filter keeps one or the other (N19); the count of failures shows only
// them, at one click (N20); a round says what it did and why in the catalog's words, and a word the catalog does not
// know as the controller wrote it (N21), a step's state too (#949); why the precheck failed stands whole in the round's
// details, on its lines (#768); under «Agents at work» only the steps not finished, with their count, and the finished ones counted apart in a closed list (#932); the quota says what is left and when it resets,
// and «not measured» when the probes are refused, never a missing value (N11); a project's card shows its dossier
// (N1), with the files not committed, and says «all in order» only when it was read and is (#819); the warnings are the
// brief's, with the same causes (#476/V11); the agent named is the one the controller started with, and beside it the one
// the settings name since, with what to do about it (#954); a start that waits for the run under way is said, with what
// calls it off (#958), one run alone by a button of its own (#960); the owner's actions say what happened, a run called off
// as called off, and another version's word as it was written (#961); after each button pressed by keys the focus is on a
// button of the console, and Tab goes on to the others, the new ones too (#961); what is in use says by whom and until when, and the
// console has none of the words the demo's tour uses for its own steps (#952); a session to resume by hand is let go from the
// brief and from the console, after reading what happens, and stays let go once the app is opened again (#992); each state has its buttons, and an
// action goes through the system's window, whose no starts nothing; hostile text stays text. Each check has its
// negative control: the same check on a page that must fail it.
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { format, messages, speaker } from "./messages.js";
import { open, show } from "./views.js";

const READ = `(() => {
  const text = (node) => (node?.textContent ?? "").replace(/\\s+/g, " ").trim();
  const console_ = document.querySelector("[data-console]");
  const inside = (selector) => [...(console_?.querySelectorAll(selector) ?? [])];
  return {
    marker: console_?.dataset.console ?? null,
    state: console_?.querySelector(".qgroup-head [data-state]")?.dataset.state ?? null,
    stateSaid: [".titlerow-sub", ".qgroup-head [data-state]"].map((where) => text(console_?.querySelector(where))),
    actions: inside("button[data-action]").map((button) => button.dataset.action),
    offered: inside("button[data-action]").map((button) => [button.dataset.action, text(button)]),
    entries: inside("li[data-by]").map((entry) => ({
      key: entry.dataset.key,
      by: entry.dataset.by,
      failure: entry.dataset.failure === "true",
      round: entry.dataset.round ? Number(entry.dataset.round) : null,
      outcome: entry.dataset.outcome ?? null,
      text: text(entry),
    })),
    failures: console_?.querySelector("button[data-failures]")?.dataset.failures ?? null,
    steps: inside("[data-step-state]").map(text),
    atWork: {
      heading: text(console_?.querySelector("#console-steps")),
      count: text(console_?.querySelector("[data-steps] .count")),
      rows: inside("[data-step-state]").length,
      ended: console_?.querySelector("[data-ended]") ? {
        said: text(console_.querySelector("[data-ended] summary")),
        open: console_.querySelector("[data-ended]").open,
        rows: [...console_.querySelectorAll("[data-ended] li time")].map((time) => time.getAttribute("datetime")),
        more: text(console_.querySelector("[data-ended] .more-line")),
      } : null,
    },
    warnings: inside("[data-warnings] .alert").map(text),
    briefWarnings: console_ ? [] : [...document.querySelectorAll(".alert")].map(text),
    providers: inside("li[data-provider]").map((provider) => ({
      name: provider.dataset.provider,
      usage: provider.dataset.usage,
      meters: [...provider.querySelectorAll("meter")].map((meter) => Number(meter.value)),
      text: text(provider),
    })),
    cards: Object.fromEntries(inside("li[data-project]").map((card) => [card.dataset.project, {
      problems: [...card.querySelectorAll("[data-dossier]")].map((line) => line.dataset.dossier),
      uncommitted: [...card.querySelectorAll("[data-uncommitted]")].map((line) => [line.dataset.uncommitted, text(line)]),
      text: text(card),
    }])),
    places: inside("li[data-lock]").map(text),
    agents: inside("[data-agent]").map((line) => [line.dataset.agent, text(line)]),
    bar: document.querySelector("[data-demo-bar]")?.innerText ?? "",
    status: text(console_?.querySelector("[role=status]")),
    alert: text(console_?.querySelector("[role=alert]")),
    buttons: inside("button").map(text),
    pwned: window.__pwned ?? null,
    markup: inside("img, script, svg, iframe, object, embed").length,
    all: console_?.innerText ?? "",
    acted: window.harnessActed ?? null,
  };
})()`;

/** The variants of a select message of the console's catalog, by key. */
function variants(ui, language, id) {
  const source = readFileSync(join(ui, "../../crates/regia-i18n/locales", language, "console.ftl"), "utf8");
  const block = source.split(`\n${id} = `)[1]?.split(/\n(?=\S)/)[0] ?? "";
  return Object.fromEntries([...block.matchAll(/\*?\[([\w-]+)\] (.+)/g)].map((match) => [match[1], match[2].trim()]));
}

function same(a, b, name) {
  return JSON.stringify(a) === JSON.stringify(b) ? [] : [`${name}: ${JSON.stringify(a)?.slice(0, 160)} for ${JSON.stringify(b)?.slice(0, 160)}`];
}

/** The order the console must show, written again here: newest first; a round without its time at the place of the
 * round before it; at the same moment a round before an action; within one source, the later first. */
function expected(feed) {
  const time = (value) => (value && !Number.isNaN(Date.parse(value)) ? Date.parse(value) : -Infinity);
  let last = -Infinity;
  const entries = feed.rounds.map((round, index) => {
    const at = time(round.t);
    last = at === -Infinity ? last : at;
    return { key: `controller-${index}`, at: last, by: 0, index };
  });
  feed.journal.forEach((action, index) => entries.push({ key: `you-${index}`, at: time(action.t), by: 1, index }));
  entries.sort((a, b) => (a.at !== b.at ? (a.at > b.at ? -1 : 1) : a.by !== b.by ? a.by - b.by : b.index - a.index));
  return entries.map((entry) => entry.key);
}

/** N19: the rows in the order they happened. */
function inOrder(page, feed) {
  return same(page.entries.map((entry) => entry.key), expected(feed), "order");
}

/** N19: after an action, the new entry on top and the others where they were. */
function stable(before, after) {
  const kept = after.entries.map((entry) => entry.key).filter((key) => before.entries.some((entry) => entry.key === key));
  return [
    ...same(kept, before.entries.map((entry) => entry.key), "the entries that were there"),
    ...(after.entries[0]?.by === "you" && !before.entries.some((entry) => entry.key === after.entries[0]?.key) ? [] : ["the new action is not on top"]),
  ];
}

/** N20: only failures, as many as the count says. */
function onlyFailures(page, count) {
  return [
    ...(page.entries.length === count ? [] : [`${page.entries.length} entries for ${count} failures`]),
    ...page.entries.filter((entry) => !entry.failure).map((entry) => `not a failure: ${entry.key}`),
  ];
}

/** N21: each round in the catalog's words, a word it does not know as the controller wrote it. */
function inWords(ui, language, page, demo) {
  const words = messages(ui, language);
  const decisions = variants(ui, language, "console-decision");
  const reasons = variants(ui, language, "console-reason");
  const actions = variants(ui, language, "console-row-action");
  const round = (number) => demo.rounds.find((entry) => entry.round === number);
  const shown = Object.fromEntries(page.entries.filter((entry) => entry.round !== null).map((entry) => [entry.round, entry.text]));
  const wanted = [
    [41, decisions["no_launch"]],
    [41, reasons["idle-wip_limit"]],
    [42, decisions["launch"]],
    [42, reasons["new_activity-ready"]],
    [42, actions["launched"]],
    [42, actions["skipped_alive"]],
    [43, decisions["error"]],
    [43, reasons["error-tracker"]],
    [44, words["console-round-failed"]],
    [44, round(44)?.error],
    [45, words["console-round-wakeup"]],
    [46, actions["launch_error"]],
    [47, decisions["other"]],
    [47, round(47)?.decision?.word],
    [47, round(47)?.precheck?.reason?.word],
    [48, words["console-round-budget"]],
    [48, reasons["idle-budget"]],
  ];
  return wanted.filter(([number, text]) => !text || !shown[number]?.includes(text)).map(([number, text]) => `round ${number} lacks "${text}"`);
}

/** #768: why the precheck failed, whole, in the round's details and on the lines the controller wrote it on. */
function whyItFailed(shown, error) {
  return [
    ...(error?.includes("\n") ? [] : ["the fixture's sentence stands on one line"]),
    ...(shown.includes(error) ? [] : [`${JSON.stringify(shown)} lacks ${JSON.stringify(error)}`]),
  ];
}

/** #949: each step's state in the catalog's words, one it does not know as the controller wrote it; and a word of the
 * catalog for every state the controller's format has. */
function stepsInWords(ui, language, page, demo) {
  const words = variants(ui, language, "console-step-state");
  const format_ = readFileSync(join(ui, "../../crates/regia-controller/formats/controller_v1.toml"), "utf8");
  const states = [...(format_.split("[registry.states]")[1]?.split("\n[")[0] ?? "").matchAll(/^(\w+) = "/gm)].map((match) => match[1]);
  return [
    ...(states.length > 0 ? [] : ["no state in the controller's format"]),
    ...states.filter((name) => !words[name]).map((name) => `no word for «${name}»`),
    ...same(page.steps, demo.steps.filter((step) => !step.finished).map(({ state }) => (state.name ? words[state.name] : `${words["other"]} ${state.word}`)), "the steps' states"),
  ];
}

/** #932: the count and the rows of «Agents at work» are the steps not finished; the finished ones are counted apart, in a
 * list that is closed, the last to end first, twenty at most and how many more. */
function atWork(page, feed, say) {
  const open = feed.steps.filter((step) => !step.finished).length;
  const ended = feed.steps.filter((step) => step.finished).map((step) => step.updated).sort().reverse();
  const shown = page.atWork;
  return [
    ...same(shown.heading, say("console-workers"), "the heading"),
    ...same([shown.count, shown.rows], [open > 0 ? String(open) : "", open], "the agents at work"),
    ...(open > 0 || page.all.includes(say("console-workers-empty")) ? [] : ["nobody at work is not said"]),
    ...same(shown.ended?.said ?? null, ended.length > 0 ? say("console-steps-ended", { n: ended.length }) : null, "the finished ones"),
    ...(ended.length === 0 ? [] : [
      ...same(shown.ended?.open, false, "the list open"),
      ...same(shown.ended?.rows, ended.slice(0, 20), "the list"),
      ...same(shown.ended?.more, ended.length > 20 ? say("console-steps-ended-more", { n: ended.length - 20 }) : "", "how many more"),
    ]),
  ];
}

/** #952: why one alone uses it, then each lock that is not free as a person says it: what is in use, by whom, until when. */
function places(page, feed, say) {
  const wanted = feed.locks.filter((lock) => lock.state !== "free");
  return [
    ...(page.all.includes(say("console-locks-note")) ? [] : ["it does not say why there is one alone"]),
    ...same(page.places.length, wanted.length, "what is in use"),
    ...wanted.flatMap((lock, index) => {
      const place = lock.controller ? say("console-lock-controller") : `${say("console-lock-project")} ${lock.project}`;
      // The controller this app runs is its own; a project's is an agent's, with its name.
      const own = lock.controller && (feed.status.state === "on" || feed.status.round || feed.status.stopping);
      const state = lock.state !== "held" ? lock.state : own ? "own" : lock.controller ? "held" : "agent";
      const who = `${place} ${say("console-lock-state", { state })} ${own ? "" : (lock.holder ?? "")}`.trim();
      const until = lock.state !== "held" ? [] : own ? [say("console-lock-own")] : say("console-lock-expires", { in: "§" }).split("§");
      return [who, ...until].filter((part) => !page.places[index]?.includes(part.trim())).map((part) => `"${page.places[index]}" lacks "${part}"`);
    }),
  ];
}

/** #954: the agent the controller at work started with, the one the settings name for the next start, and, on with both,
 * what makes the new one take effect: each on its own line, and no other. */
function agentsSaid(page, { state, waiting = null, agent, next_agent: next }, say) {
  const named = (of) => [of.service, of.model, of.effort].filter(Boolean).join(" · ");
  const on = state === "on" && waiting === null;
  const changed = next !== null && on;
  const when = waiting === "controller" ? "waiting" : (waiting ?? state);
  return same(page.agents, [
    ...(agent ? [["now", `${say(on ? "console-agent" : "console-agent-round")} ${named(agent)}`]] : []),
    ...(next ? [["next", `${changed ? say("console-agent-chosen") : say("console-agent-next", { state: when })} ${named(next)}`]] : []),
    ...(changed ? [["how", say("console-agent-apply")]] : []),
  ], "the agents");
}

/** #958: what the run under way ends with, said once and with nothing false beside it: the controller that starts again,
 * where the state is; one run, on its line; or, with nothing that waits, the stop. */
function waitsSaid(page, { state, stopping, waiting, minutes }, say) {
  const again = say("console-state", { state: "waiting" });
  const lines = { controller: again, round: say("console-round-waiting"), stop: say("console-stopping") };
  const said = Object.keys(lines).filter((name) => page.all.includes(lines[name]));
  const states = say("console-state", { state: waiting === "controller" ? "waiting" : state, minutes });
  return [
    ...same(said, waiting ? [waiting] : stopping ? ["stop"] : [], "what the run under way ends with"),
    ...same(page.stateSaid, [states, states], "the state"),
  ];
}

/** #960: the controller's buttons, each with its words. One run that waits is called off alone, by the core's pause under
 * words of its own; the stop is beside it only where it does more, on a controller that is paused. */
function buttonsSaid(page, { state, waiting }, say) {
  const named = (action, id = `console-${action}`) => [action, say(id)];
  const cancel = named("pause", "console-round-cancel");
  const wanted = {
    on: [named("pause"), named("stop")],
    off: waiting === "round" ? [cancel] : [named("start"), named("round")],
    paused: waiting === "round" ? [cancel, named("stop")] : [named("resume"), named("stop"), named("round")],
  };
  return same(page.offered, wanted[state], "the buttons");
}

/** #961: each of the owner's actions as the journal has it, what they did and how it ended; a word of another version as it
 * was written, beside a sentence that says so, never as an action or an end this version knows. */
function journalSaid(page, journal, say) {
  const squeeze = (text) => text.replace(/\s+/g, " ").trim();
  return journal.flatMap((entry, index) => {
    const shown = page.entries.find((seen) => seen.key === `you-${index}`)?.text ?? "";
    const said = [
      say("console-journal", { action: entry.action }),
      ...(entry.action_word ? [`${entry.action_word}.`] : []),
      say("console-journal-outcome", { outcome: entry.outcome }),
      ...(entry.outcome_word ? [entry.outcome_word] : []),
      ...(entry.detail ? [entry.detail] : []),
    ].join(" ");
    return shown.includes(squeeze(said)) ? [] : [`«${shown.slice(0, 120)}» lacks «${said.slice(0, 120)}»`];
  });
}

/** A button by what it does where its words follow its state, else by its words. */
const NAMED = `((button) => ["failures", "older"].find((kind) => kind in button.dataset) ?? (button.textContent ?? "").replace(/\\s+/g, " ").trim().slice(0, 60))`;

/** What holds the focus, and the row of the controller's buttons. */
const FOCUS = `(() => {
  const held = document.activeElement;
  const row = [...document.querySelectorAll("[data-console] button[data-action]")];
  const { outlineStyle, outlineWidth } = getComputedStyle(held);
  return {
    button: held.matches("[data-console] button"),
    name: ${NAMED}(held),
    at: row.indexOf(held),
    row: row.map((button) => button.dataset.action),
    ring: outlineStyle !== "none" && parseFloat(outlineWidth) >= 1,
  };
})()`;

/** #961: where the focus is after a press of a button, `after`, with the controller's buttons as they were, `before`: on a
 * button of the console that shows it, the one pressed or the first of the controller's now. `reached` are the controller's
 * buttons that Tab alone goes on to from there. */
function keepsThePlace(after, pressed, before, reached) {
  const fresh = after.row.filter((action) => !before.includes(action));
  return [
    ...(after.button ? [] : [`the focus is on «${after.name}», no button of the console`]),
    ...(after.ring ? [] : ["it does not show"]),
    ...(after.name === pressed || after.at === 0 ? [] : [`it went to «${after.name}»`]),
    ...fresh.filter((action) => !reached.includes(action)).map((action) => `Tab does not reach the new «${action}»`),
  ];
}

/** #952: the words the demo's tour has for its steps and for itself, which stand for nothing else in the console: read in
 * the whole catalog of the console, the system's window included. */
function ofTheTour(ui, language, text) {
  const words = messages(ui, language);
  const own = [words["demo-step"].split(" ")[0], words["demo-skip"].split(" ").at(-1)];
  return own.filter((word) => new RegExp(`(?<!\\p{L})${word}s?(?!\\p{L})`, "iu").test(text)).map((word) => `says «${word}»`);
}

/** The console's catalog in `language`, without its comments. */
function spokenBy(ui, language) {
  const source = readFileSync(join(ui, "../../crates/regia-i18n/locales", language, "console.ftl"), "utf8");
  return source.split("\n").filter((line) => !line.startsWith("#")).map((line) => line.replace(/^[a-z][\w-]* = /, "")).join("\n");
}

/** N11: the 5-hour window says what is left and when it resets, with its meter; the week not open says so. */
function leftAndReset(page, en) {
  const claude = page.providers.find((provider) => provider.name === "claude");
  const reset = en["console-budget-reset-in"]?.split("{")[0] ?? "";
  return [
    ...(claude?.meters.includes(62) ? [] : [`meters ${JSON.stringify(claude?.meters)}`]),
    ...(claude?.text.includes(format(en["console-budget-left"], { left: 62 })) ? [] : ["no «62 % left»"]),
    ...(reset && claude?.text.includes(reset) ? [] : ["no reset"]),
    ...(claude?.text.includes(en["console-budget-not-open"]) ? [] : ["the week not open is not said"]),
  ];
}

/** N11: refused probes read as not measured, with no meter and no missing value. */
function notMeasured(page, en) {
  return [
    ...(page.providers.length > 0 ? [] : ["no service"]),
    ...page.providers
      .filter((provider) => provider.usage !== "probe_off" || !provider.text.includes(en["console-budget-not-measured"]) || provider.meters.length > 0)
      .map((provider) => `${provider.name}: ${provider.text.slice(0, 80)}`),
    ...["null", "undefined", "NaN"].filter((raw) => page.all.includes(raw)).map((raw) => `«${raw}» on screen`),
  ];
}

/** N1: each card with its dossier, from the brief's source. */
function dossiers(page, en) {
  return [
    ...same(page.cards.alpha?.problems, ["not_pushed", "branch_not_pushed"], "alpha"),
    ...(page.cards.alpha?.text.includes(en["dossier-branch-not-pushed"]) ? [] : ["alpha: the branch not pushed is not said"]),
    ...(page.cards.beta?.text.includes(en["console-dossier-ok"]) ? [] : ["beta: not in order"]),
    ...same(page.cards.gamma?.problems, ["folder_missing"], "gamma"),
  ];
}

/** #819: each card with the line of its files not committed when there are any, and «all in order» only with a zero that
 * was read and no warning: not on a count git did not give, nor on a project seen only in a round. */
function uncommitted(page, feed, say) {
  const ok = say("console-dossier-ok");
  return feed.projects.cards.flatMap((card) => {
    const shown = page.cards[card.project];
    const inOrder = card.dossier.length === 0 && card.uncommitted === 0;
    return [
      ...same(shown?.uncommitted, card.uncommitted ? [[String(card.uncommitted), say("console-dossier-uncommitted", { n: card.uncommitted })]] : [], "the files not committed"),
      ...same(shown?.text.includes(ok), inOrder, `«${ok}»`),
      ...same(shown?.problems, card.dossier.map((warning) => warning.problem), "the warnings"),
      ...same(shown?.text.includes(say("dossier-git-failed")), card.dossier.some((warning) => warning.problem === "git_failed"), "git did not answer"),
    ].map((problem) => `${card.project.slice(0, 20)}: ${problem}`);
  });
}

/** #476/V11: the console's warnings are the brief's, with the same causes, in the same order. */
function parity(briefPage, consolePage) {
  return briefPage.briefWarnings.length === 0 ? ["the brief shows no warning"] : same(consolePage.warnings, briefPage.briefWarnings, "the console's warnings");
}

/** The buttons of the console that `pressByKeys` found and the ones it pressed. */
const met = new Set();
const pressedOnes = new Set();

/** #961: from the console's heading, Tab goes to the button `selector` and `key` presses it twice, as an impatient person
 * does: while the console waits it stays there, and the second press does nothing. Once `until` holds, what is wrong with
 * the place of the focus. */
async function pressByKeys(page, selector, key, until) {
  // The buttons of a stopped session are pressed by `lettingGo`.
  for (const name of await page.evaluate(`[...document.querySelectorAll("[data-console] button")].filter((button) => !button.closest("[data-stopped]")).map(${NAMED})`)) met.add(name);
  await page.evaluate(`document.querySelector("[data-console] h1").focus()`);
  const there = `document.activeElement.matches(${JSON.stringify(`[data-console] ${selector}`)})`;
  for (let tabs = 0; tabs < 200 && !(await page.evaluate(there)); tabs++) await page.press("Tab");
  if (!(await page.evaluate(there))) return [`Tab never reaches ${selector}`];
  const before = await page.evaluate(FOCUS);
  pressedOnes.add(before.name);
  const asked = await page.evaluate("window.harnessActed.length");
  await page.press(key);
  const waiting = await page.evaluate(FOCUS);
  const once = before.at >= 0;
  if (once) await page.press(key);
  const done = await page.waitFor(until, 9_000).then(() => true, () => false);
  await sleep(40);
  const after = await page.evaluate(FOCUS);
  const acted = (await page.evaluate("window.harnessActed.length")) - asked;
  const reached = after.at >= 0 ? [after.row[after.at]] : [];
  for (let tabs = 0; tabs < after.row.length; tabs++) {
    await page.press("Tab");
    const at = await page.evaluate(FOCUS);
    if (at.at >= 0) reached.push(at.row[at.at]);
  }
  return [
    ...(done ? [] : ["nothing came of it"]),
    ...(waiting.button && (!once || waiting.name === before.name) ? [] : [`while it waits the focus is on «${waiting.name}»`]),
    ...(once && acted !== 1 ? [`${acted} actions for one`] : []),
    ...keepsThePlace(after, before.name, before.row, reached),
  ].map((problem) => `${before.name}: ${problem}`);
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** Clicks the button of `action`, and waits until `until` holds; false if it never does. */
async function click(page, action, until) {
  await page.evaluate(`document.querySelector('[data-console] button[data-action="${action}"]')?.click()`);
  return page.waitFor(until, 3000).then(
    () => true,
    () => false,
  );
}

const stateIs = (state) => `document.querySelector("[data-console] .qgroup-head [data-state]")?.dataset.state === ${JSON.stringify(state)}`;

/** The sessions to resume by hand, on the brief or on the console (#992): the buttons of each, whether it was let go, what
 * it says, and what has the focus in it. */
const STOPPED = `[...document.querySelectorAll("[data-stopped]")].map((row) => {
  const text = (node) => node.textContent.replace(/\\s+/g, " ").trim();
  return {
    session: row.dataset.stopped,
    gone: row.dataset.released === "true",
    buttons: [...row.querySelectorAll("button")].map(text),
    text: text(row),
    focus: row.contains(document.activeElement) ? text(document.activeElement) : null,
  };
})`;

/** #992: the way out beside a stopped session, by keys, on the two screens and in both languages. */
async function lettingGo({ ui, page, read, check, control, journal }) {
  const rows = () => page.evaluate(STOPPED);
  const asked = () => page.evaluate("window.harnessLetGo");
  const until = (expression) => page.waitFor(expression, 3000).then(() => sleep(40), () => {});
  const lacks = (row, sentence) => (row?.text.includes(sentence) ? [] : [`does not say "${sentence}"`]);
  for (const language of ["en", "it"]) {
    const say = speaker(ui, language);
    const [button, confirm, cancel, failed] = ["", "-confirm", "-cancel", "-failed"].map((end) => say(`brief-controller-release${end}`));
    const what = (others) => say("brief-controller-release-what", { others });
    const gone = (state) => say("brief-controller-released", { state });
    for (const screen of ["brief", "console"]) {
      const name = `${language}, ${screen}`;
      const route = (more) => `#/${screen}?data=demo&lang=${language}${more}`;
      const opened = async (more) => {
        await read(route(more));
        await until(`document.querySelector("[data-stopped] :is(button, [data-gone])") !== null`);
      };
      await opened("&delay=120");
      const [before] = await rows();
      await page.evaluate(`document.querySelector("[data-stopped] button")?.focus()`);
      await page.press("Enter");
      const [asking] = await rows();
      await page.press("Tab");
      await page.press("Tab");
      await page.press("Enter");
      const [left] = await rows();
      check(`${name}: a stopped session has its button, which says what happens before the confirmation; cancelled, nothing changes`, [
        ...same(before?.buttons, [button], "buttons"),
        ...lacks(asking, what("no")),
        ...same(asking?.buttons, [button, confirm, cancel], "asking"),
        ...same(left, { ...before, focus: button }, "cancelled"),
        ...same(await asked(), [], "asked"),
      ]);
      await page.press("Enter");
      await page.press("Tab");
      await page.press("Enter");
      await page.press("Enter");
      await until(`document.querySelector("[data-gone]") !== null`);
      const [after] = await rows();
      check(`${name}: confirmed by keys, twice in a row, it is asked once, and stays in the list without the button, the focus on what comes of it`, [
        ...same(await asked(), [before?.session], "asked"),
        ...same([after?.gone, after?.buttons, after?.focus], [true, [], gone("on")], "after"),
      ]);
      if (screen === "console") {
        await until(`document.querySelectorAll("[data-console] li[data-by=you]").length === ${journal + 1}`);
        const mine = (await page.evaluate(READ)).entries.filter((entry) => entry.by === "you");
        const told = (entry) => [say("console-journal", { action: "release_session" }), before?.session].flatMap((part) => lacks(entry, part));
        check(`${name}: the log has the gesture, with the session`, [...same(mine.length, journal + 1, "the owner's actions"), ...told(mine[0])]);
        control(`${name}: the action before it taken for it`, told(mine[1]));
      }
      for (const [state, says] of [["on", "on"], ["blocked", "on"], ["off", "off"], ["failed", "off"], ["paused", "paused"]]) {
        await opened(`&letgo=1&controller=${state}`);
        const [again] = await rows();
        check(`${name}: opened again with the controller ${state}, it is still let go, and says from when`, [...same(again?.buttons, [], "buttons"), ...lacks(again, gone(says))]);
        control(`${name}: with the controller ${state}, the sentence of another state`, lacks(again, gone(says === "on" ? "off" : "on")));
      }
      control(`${name}: a session let go taken for one to decide on`, same((await rows())[0]?.buttons, [button], "buttons"));
      await opened("&letgo=refused");
      await page.evaluate(`document.querySelector("[data-stopped] button")?.click()`);
      await until(`document.querySelectorAll("[data-stopped] button").length === 3`);
      await page.evaluate(`document.querySelectorAll("[data-stopped] button")[1]?.click()`);
      await until(`document.querySelector("[data-stopped] [data-raw].warning, [data-stopped] .warning") !== null`);
      const [no] = await rows();
      check(`${name}: refused, it says that nothing changed and why, and can be asked again`, [...lacks(no, failed), ...lacks(no, "the disk is full"), ...same([no?.gone, no?.buttons.length], [false, 3], "after")]);
    }
    await read(`#/brief?data=worst&lang=${language}`);
    await until(`document.querySelector("[data-stopped] button") !== null`);
    await page.evaluate(`document.querySelector("[data-stopped] button")?.click()`);
    await until(`document.querySelectorAll("[data-stopped] button").length === 3`);
    const worst = await rows();
    check(`${language}, worst: beside another one it says that the controller still waits, and one without an id has no button`, [...lacks(worst[0], what("yes")), ...same(worst[1]?.buttons, [], "buttons")]);
    control(`${language}, worst: the sentence of the only one`, lacks(worst[0], what("no")));
  }
  // Of two, the one confirmed and no other; and once a round took it out of the list, the focus is on the console's buttons.
  const letGo = async (route, at) => {
    const row = `document.querySelectorAll("[data-stopped]")[${at}]`;
    await read(route);
    await until(`${row}?.querySelector("button") != null`);
    const before = await rows();
    await page.evaluate(`${row}?.querySelector("button")?.click()`);
    await until(`${row}?.querySelectorAll("button").length === 3`);
    await page.evaluate(`${row}?.querySelectorAll("button")[1]?.click()`);
    await until(`${row}?.dataset.released === "true"`);
    return before;
  };
  const [first, second] = await letGo("#/console?data=demo&lang=en&stopped=two", 1);
  const [kept] = await rows();
  check("en, console: of two stopped sessions the second is let go, and the first stays as it was", [...same(await asked(), [second?.session], "asked"), ...same(kept, first, "the first")]);
  control("en, console: the first of two taken for the one let go", same(await asked(), [first?.session], "asked"));
  await letGo("#/console?data=demo&lang=en&letgo=applied", 0);
  await page.waitFor(`document.querySelector("[data-stopped]") === null`, 9_000).then(() => sleep(60), () => {});
  const focused = () => page.evaluate("document.activeElement?.dataset?.action ?? null");
  check("en, console: once a round took it out of the list, the focus is on the controller's first button", [...same((await rows()).length, 0, "sessions"), ...same(await focused(), "pause", "focus")]);
  await page.evaluate("document.activeElement.blur()");
  control("en, console: the focus lost with the session's row", same(await focused(), "pause", "focus"));
}

export const console_ = {
  browser: true,
  async run({ ui, page, harness }) {
    const fixtures = JSON.parse(readFileSync(join(ui, "harness/console.json"), "utf8"));
    const demo = fixtures.demo;
    const en = messages(ui, "en");
    const errors = page.consoleErrors.length;
    const results = [];
    const controls = [];
    const check = (name, problems) => results.push([name, problems]);
    const control = (name, problems) => controls.push([name, problems]);
    const read = async (route) => {
      await show(page, route);
      return page.evaluate(READ);
    };
    await open(page, harness, "#/console?data=demo&lang=en");
    const first = await page.evaluate(READ);

    // N19: the order they happened in, newest first, the same once drawn again; a new action on top, nothing moves.
    check("demo: the rounds and the actions newest first, in the order they happened", inOrder(first, demo));
    control("the order of the rows read backwards", inOrder({ entries: [...first.entries].reverse() }, demo));
    await read("#/console?data=demo&lang=it");
    check("demo: the same order drawn again", same((await read("#/console?data=demo&lang=en")).entries.map((entry) => entry.key), first.entries.map((entry) => entry.key), "order"));
    const before = await read("#/console?data=demo&confirm=yes&lang=en");
    const paused = await click(page, "pause", `${stateIs("paused")} && document.querySelectorAll("[data-console] li[data-by=you]").length === ${demo.journal.length + 1}`);
    const after = await page.evaluate(READ);
    check("demo: a new action goes on top, and nothing else moves", [...(paused ? [] : ["the pause did not show"]), ...stable(before, after)]);
    control("an order that moves", stable(before, { entries: [...after.entries].reverse() }));

    // N19: the filter keeps who did it; N20: the count of failures, and at one click only them.
    await read("#/console?data=demo&lang=en");
    for (const [filter, count] of [["controller", demo.rounds.length], ["you", demo.journal.length]]) {
      await page.evaluate(`document.querySelector('[data-console] input[name="console-log-filter"][value="${filter}"]').click()`);
      const filtered = await page.evaluate(READ);
      check(`demo: the filter «${filter}» keeps only its entries`, [
        ...filtered.entries.filter((entry) => entry.by !== filter).map((entry) => `another's entry: ${entry.key}`),
        ...(filtered.entries.length === count ? [] : [`${filtered.entries.length} entries for ${count}`]),
      ]);
    }
    await page.evaluate(`document.querySelector('[data-console] input[name="console-log-filter"][value="all"]').click()`);
    const failures = demo.rounds.filter((round) => round.failure).length + demo.journal.filter((action) => action.outcome === "failed").length;
    await page.evaluate(`document.querySelector("[data-console] button[data-failures]")?.click()`);
    const failedOnly = await page.evaluate(READ);
    check("demo: the count of failures, and only them at one click", [
      ...same(Number(first.failures), failures, "the count"),
      ...onlyFailures(failedOnly, failures),
    ]);
    control("every entry taken for the failures", onlyFailures(first, failures));

    // N21: what a round did and why, in the catalog's words; a word it does not know, as the controller wrote it.
    check("demo, en: each round in the catalog's words, an unknown word as written", inWords(ui, "en", first, demo));
    const italian = await read("#/console?data=demo&lang=it");
    check("demo, it: each round in the catalog's words, an unknown word as written", inWords(ui, "it", italian, demo));
    control("the rounds of the English page in the Italian words", inWords(ui, "it", first, demo));

    // #768: why the precheck failed, read as the page draws it, once the round's details are open.
    const why = demo.rounds.find((round) => round.round === 43).precheck.error;
    const DETAILS = `(() => {
      const details = document.querySelector('[data-console] li[data-round="43"] details');
      if (details) details.open = true;
      return [...(details?.querySelectorAll("p") ?? [])].map((line) => line.innerText);
    })()`;
    for (const language of ["en", "it"]) {
      await read(`#/console?data=demo&lang=${language}`);
      const lines = await page.evaluate(DETAILS);
      check(`demo, ${language}: the details say why the precheck failed, on its lines`, whyItFailed(lines, why));
      control(`${language}: the sentence run together on one line`, whyItFailed(lines.map((line) => line.replace(/\s+/g, " ")), why));
    }
    check("demo, en: each step's state in the catalog's words, an unknown word as written", stepsInWords(ui, "en", first, demo));
    check("demo, it: each step's state in the catalog's words, an unknown word as written", stepsInWords(ui, "it", italian, demo));
    control("the format's own word for a step's state", stepsInWords(ui, "en", { steps: demo.steps.map(({ state }) => state.word) }, demo));

    // #932: who is at work, and the steps that ended apart.
    check("demo, en: only the steps not finished are at work, the finished ones counted apart", atWork(first, demo, speaker(ui, "en")));
    check("demo, it: only the steps not finished are at work, the finished ones counted apart", atWork(italian, demo, speaker(ui, "it")));
    control("a console that counts every step of the registry", atWork(first, { steps: demo.steps.map((step) => ({ ...step, finished: false })) }, speaker(ui, "en")));

    // #952: what is in use, by whom and until when, and no word of the demo's tour.
    check("demo, en: what is in use, by whom and until when", places(first, demo, speaker(ui, "en")));
    check("demo, it: what is in use, by whom and until when", places(italian, demo, speaker(ui, "it")));
    check("waiting: the controller is still in use by this app", places(await read("#/console?data=waiting&lang=en"), fixtures.waiting, speaker(ui, "en")));
    check("blocked: the controller in use by another says whose it is", places(await read("#/console?data=blocked&lang=en"), fixtures.blocked, speaker(ui, "en")));
    control("a lock as the console said it before, a state beside an id", places({ ...first, places: demo.locks.filter((lock) => lock.state !== "free").map((lock) => `${lock.project} ${lock.state} ${lock.holder}`) }, demo, speaker(ui, "en")));
    for (const language of ["en", "it"]) {
      const toured = await read(`#/console?data=demo&tour=console&lang=${language}`);
      check(`${language}: the console has none of the tour's words, the system's window included`, ofTheTour(ui, language, `${toured.all}\n${spokenBy(ui, language)}`));
      control(`${language}: the tour's own bar read as the console's`, ofTheTour(ui, language, toured.bar));
    }

    // #954: with which agent the controller works now, with which it will, and what makes a change take effect. On with the
    // settings' own agent, on with another since, off, ending a round before a pause, blocked, and the longest names.
    const since = { service: "codex", model: "gpt-5-codex", effort: "medium" };
    for (const language of ["en", "it"]) {
      const say = speaker(ui, language);
      for (const data of ["demo", "empty", "paused", "blocked", "failed", "worst", "waiting", "waiting-round", "waiting-round-paused"]) {
        check(`${data}, ${language}: the agent at work and the next start's`, agentsSaid(await read(`#/console?data=${data}&lang=${language}`), fixtures[data].status, say));
      }
      const changed = { ...demo.status, next_agent: since };
      const page_ = await read(`#/console?data=demo&agent=changed&confirm=yes&lang=${language}`);
      check(`${language}: on, with another agent in the settings: the one at work, the one chosen, and what to do`, agentsSaid(page_, changed, say));
      control(`${language}: the agent of the settings taken for the one at work, as before #954`, agentsSaid({ agents: [["now", `${say("console-agent")} codex · gpt-5-codex · medium`]] }, changed, say));
      const off = (await click(page, "stop", stateIs("off"))) && (await page.evaluate(READ));
      const again = (await click(page, "start", stateIs("on"))) && (await page.evaluate(READ));
      check(`${language}: turned off, the chosen one is the next start's; turned on again, it is the only one`, [
        ...agentsSaid(off, { state: "off", agent: null, next_agent: since }, say),
        ...agentsSaid(again, { state: "on", agent: since, next_agent: null }, say),
      ]);
    }

    // #958: what a run that finishes ends with, in each state; then, on a run that never ends, one run, a resume and a start
    // that wait, and what calls them off: one run alone, which leaves the controller off or paused as it was (#960), or a
    // stop. The journal has each only once it is known how it ended.
    for (const language of ["en", "it"]) {
      const say = speaker(ui, language);
      for (const data of ["demo", "empty", "waiting", "waiting-round", "waiting-round-paused"]) {
        const seen = await read(`#/console?data=${data}&lang=${language}`);
        check(`${data}, ${language}: what the run under way ends with, and the buttons`, [...waitsSaid(seen, fixtures[data].status, say), ...buttonsSaid(seen, fixtures[data].status, say)]);
      }
      const finishing = await read(`#/console?data=paused&confirm=yes&lang=${language}`);
      const from = fixtures.paused.status;
      check(`paused, ${language}: what the run under way ends with, and the buttons`, [...waitsSaid(finishing, from, say), ...buttonsSaid(finishing, from, say)]);
      control(`${language}: «then stopping» said where a start waits, as before #958`, waitsSaid({ ...finishing, stateSaid: [] }, { ...from, state: "on", waiting: "controller" }, say));
      const oneRun = { state: "paused", waiting: "round" };
      control(`${language}: one run that waits with the stop alone, as before #960`, buttonsSaid({ offered: [["stop", say("console-stop")]] }, oneRun, say));
      control(`${language}: one run called off by a button that says it pauses`, buttonsSaid({ offered: [["pause", say("console-pause")], ["stop", say("console-stop")]] }, oneRun, say));
      const itWaits = `document.querySelector("[data-console]").innerText.includes(${JSON.stringify(say("console-round-waiting"))})`;
      const wrong = [];
      for (const [action, state, waiting] of [
        ["round", "paused", "round"],
        ["pause", "paused", null],
        ["resume", "on", "controller"],
        ["stop", "off", null],
        ["round", "off", "round"],
        ["pause", "off", null],
        ["start", "on", "controller"],
        ["pause", "paused", null],
        ["round", "paused", "round"],
        ["stop", "off", null],
      ]) {
        const moved = await click(page, action, `${stateIs(waiting === "controller" ? "waiting" : state)} && ${itWaits} === ${waiting === "round"}`);
        const seen = await page.evaluate(READ);
        const status = { ...from, state, waiting };
        wrong.push(...[...(moved ? [] : ["nothing changed"]), ...waitsSaid(seen, status, say), ...agentsSaid(seen, status, say), ...buttonsSaid(seen, status, say)].map((problem) => `${action}, then ${state}: ${problem}`));
      }
      const seen = await page.evaluate(READ);
      const mine = seen.entries.filter((entry) => entry.by === "you").slice(0, -fixtures.paused.journal.length);
      check(`${language}: one run, a resume and a start wait for the run under way; one run is called off alone, the controller as it was, and a stop calls off any`, [...wrong, ...same(mine.map((entry) => entry.outcome).reverse(), Array(5).fill(["cancelled", "done"]).flat(), "the journal")]);

      // #961: what the log says of it: what was asked for was called off, one run by its own words, and only the pause of a
      // controller that was on is a pause.
      const told = [["round", "cancel_round"], ["resume", "stop"], ["round", "cancel_round"], ["start", "pause"], ["round", "stop"]]
        .flatMap(([asked, by]) => [{ action: asked, outcome: "cancelled" }, { action: by, outcome: "done" }]);
      const whole = [...fixtures.paused.journal, ...told];
      check(`${language}: the log says that what waited was called off, and one run by no word of a pause`, journalSaid(seen, whole, say));
      control(`${language}: one run called off told as a pause, and as not possible, as before #961`, journalSaid(seen, whole.map((entry) => (entry.action === "cancel_round" ? { ...entry, action: "pause" } : entry.outcome === "cancelled" ? { ...entry, outcome: "not_now" } : entry)), say));
      for (const data of ["demo", "worst", "blocked", "failed"]) {
        check(`${data}, ${language}: the owner's actions as the journal has them, a word it does not know as written`, journalSaid(await read(`#/console?data=${data}&lang=${language}`), fixtures[data].journal, say));
      }
      const unknown = fixtures.worst.journal.map(({ action_word, outcome_word, ...entry }) => ({ ...entry, action: action_word ? "quit" : entry.action, outcome: outcome_word ? "done" : entry.outcome }));
      control(`${language}: a word it does not know told as one it knows, as before #961`, journalSaid(await read(`#/console?data=worst&lang=${language}`), unknown, say));
    }

    // #961: every button of the console, pressed by keys. The question takes a moment and is answered no, then yes; a run
    // under way makes a start wait; the first read, or a later one, is refused and then works; and what waits begins by
    // itself, so the button that called it off goes with nobody pressing it.
    for (const language of ["en", "it"]) {
      const say = speaker(ui, language);
      met.clear();
      pressedOnes.clear();
      const action = (name) => `button[data-action="${name}"]`;
      const row = (...names) => `JSON.stringify([...document.querySelectorAll("[data-console] button[data-action]")].map((button) => button.dataset.action)) === ${JSON.stringify(JSON.stringify(names))} && !document.querySelector("[data-console] button[data-action][aria-disabled]")`;
      const mine = (count) => `document.querySelectorAll("[data-console] li[data-by=you]").length === ${count}`;
      const [OFF, ON, PAUSED, CANCEL, CANCEL_PAUSED, BLOCKED] = [["start", "round"], ["pause", "stop"], ["resume", "stop", "round"], ["pause"], ["pause", "stop"], ["resume", "stop"]];
      const noError = `document.querySelector("[data-console] [role=alert]") === null`;
      const walks = [
        ["the question answered no", "data=empty", [[action("start"), `${row(...OFF)} && ${mine(1)}`], [action("round"), `${row(...OFF)} && ${mine(2)}`]]],
        ["the question answered yes", "data=empty&confirm=yes", [[action("start"), row(...ON)], [action("pause"), row(...PAUSED)], [action("resume"), row(...ON)], [action("stop"), row(...OFF)]]],
        ["what waits, called off", "data=paused&confirm=yes", [
          [action("round"), row(...CANCEL_PAUSED)], [action("pause"), row(...PAUSED)], [action("resume"), row(...ON)], [action("stop"), row(...OFF)],
          [action("round"), row(...CANCEL)], [action("pause"), row(...OFF)], [action("start"), row(...ON)], [action("pause"), row(...PAUSED)], [action("stop"), row(...OFF)],
        ]],
        ["a blocked start, tried again", "data=blocked&confirm=yes", [[action("resume"), row(...ON)]]],
        ["a failed one, not", "data=failed", [[action("resume"), `${row(...BLOCKED)} && ${mine(2)}`]]],
        ["the others", "data=demo", [
          ["button[data-url]", "document.querySelector('[data-console] .frame-address') !== null"],
          ["button[data-failures]", "document.querySelector('[data-failures]').getAttribute('aria-pressed') === 'true'"],
          ["button[data-failures]", "document.querySelector('[data-failures]').getAttribute('aria-pressed') === 'false'"],
          ["button[data-older]", "document.querySelector('[data-older]').getAttribute('aria-disabled') === 'true'"],
          [".session-ask button", "true"],
        ]],
        ["a first read that fails, twice", "data=error", [["[role=alert] button", "document.querySelector('[data-console] [role=alert]') !== null"]]],
        ["a first read that fails, once", "data=error&again=yes", [["[role=alert] button", noError]]],
        ["a later read that fails, once", "data=demo&again=lost&confirm=yes", [[action("stop"), "document.querySelector('[data-console] [role=alert]') !== null"], ["[role=alert] button", noError]]],
      ];
      for (const [name, query, presses] of walks) {
        await open(page, harness, `#/console?${query}&delay=90&lang=${language}`);
        const wrong = [];
        for (const [index, [selector, until]] of presses.entries()) wrong.push(...(await pressByKeys(page, selector, index % 2 === 0 ? "Enter" : " ", until)));
        check(`${language}: ${name}: after each button pressed by keys the focus is on one, and Tab goes on to the new ones`, wrong);
      }
      check(`${language}: every button of the console was pressed`, [...met].filter((name) => !pressedOnes.has(name)));
      await open(page, harness, `#/console?data=paused&confirm=yes&ends=1&delay=90&lang=${language}`);
      const waits = await pressByKeys(page, action("round"), "Enter", row(...CANCEL_PAUSED));
      await page.evaluate(`document.querySelector('[data-console] ${action("pause")}').focus()`);
      const calls = await page.evaluate(FOCUS);
      const began = await page.waitFor(row("resume", "stop"), 9_000).then(() => true, () => false);
      await sleep(40);
      const after = await page.evaluate(FOCUS);
      check(`${language}: the run that waited begins by itself, and the focus is on the first button now`, [
        ...waits,
        ...(began ? [] : ["it never began"]),
        ...same([calls.name, after.name], [say("console-round-cancel"), say("console-resume")], "the focus"),
        ...keepsThePlace(after, "", calls.row, after.row),
      ]);
      await page.evaluate("document.activeElement.blur()");
      control(`${language}: the focus lost to the page, as before #961`, keepsThePlace(await page.evaluate(FOCUS), "", calls.row, after.row));
      control(`${language}: a new button that Tab skips, as before #961`, keepsThePlace(after, "", ["stop"], []));
    }

    // N11: what is left, its meter and when it resets; «not measured» when the probes are refused, no missing value.
    check("demo: the 5-hour window says what is left and when it resets, with its meter", leftAndReset(first, en));
    const empty = await read("#/console?data=empty&lang=en");
    check("empty: nobody at work, and no finished step", atWork(empty, fixtures.empty, speaker(ui, "en")));
    check("empty: the refused probes read as not measured, with no meter and no missing value", notMeasured(empty, en));
    control("the demo's measured quota taken for not measured", notMeasured(first, en));
    control("the refused probes taken for a measure", leftAndReset(empty, en));

    // N1: a project's card shows its dossier, from the brief's source.
    check("demo: each card with its dossier", dossiers(first, en));
    control("a console with no project", dossiers(empty, en));

    // #819: the files not committed, and «all in order» only where it is true: none, three, not read, seen only in a round;
    // a number of four digits on the worst case, and a zero beside a warning.
    check("demo: the four cases are there", same(["beta", "delta", "epsilon", "zeta"].map((id) => demo.projects.cards.find((card) => card.project === id)?.uncommitted), [0, 3, null, null], "the fixture"));
    for (const language of ["en", "it"]) {
      const say = speaker(ui, language);
      const seen = language === "en" ? first : italian;
      check(`demo, ${language}: the files not committed, and «all in order» only on the card where it is true`, uncommitted(seen, demo, say));
      check(`worst, ${language}: a number of four digits, and a zero beside a warning`, uncommitted(await read(`#/console?data=worst&lang=${language}`), fixtures.worst, say));
      const before = Object.fromEntries(Object.entries(seen.cards).map(([id, card]) => [id, card.problems.length > 0 ? card : { ...card, uncommitted: [], text: `${id} ${say("console-dossier-ok")}` }]));
      const caught = uncommitted({ cards: before }, demo, say);
      control(`${language}: «all in order» wherever there is no warning, as before #819`, ["delta", "zeta"].every((id) => caught.some((problem) => problem.startsWith(`${id}: «`))) ? caught : []);
    }
    control("the count of the English page in the Italian words", uncommitted(first, demo, speaker(ui, "it")).filter((problem) => problem.startsWith("delta: the files")));

    // #476/V11: the same warning, the same cause, in the brief and in the console.
    const briefDemo = await read("#/brief?data=demo&lang=en");
    check("demo: the console's warnings are the brief's", parity(briefDemo, await read("#/console?data=demo&lang=en")));
    const briefWorst = await read("#/brief?data=worst&lang=en");
    const worst = await read("#/console?data=worst&lang=en");
    check("worst: of a week of finished steps the last twenty, and how many more", atWork(worst, fixtures.worst, speaker(ui, "en")));
    check("worst: the console's warnings are the brief's", parity(briefWorst, worst));
    control("a console with warnings of another cause than the brief's", parity(briefDemo, await read("#/console?data=demo&cause=other&lang=en")));

    // Each state, its pill and its buttons; the holder of the lock and the error as text of their own.
    const STATES = [
      ["demo", "on", ["pause", "stop"]],
      ["empty", "off", ["start", "round"]],
      ["paused", "paused", ["resume", "stop", "round"]],
      ["blocked", "blocked", ["resume", "stop"]],
      ["failed", "failed", ["resume", "stop"]],
      ["worst", "on", ["pause", "stop"]],
      ["waiting", "waiting", ["pause", "stop"]],
      ["waiting-round", "off", ["pause"]],
      ["waiting-round-paused", "paused", ["pause", "stop"]],
    ];
    for (const [data, state, actions] of STATES) {
      const seen = await read(`#/console?data=${data}&lang=en`);
      check(`${data}: ${state}, with its buttons`, [...same(seen.state, state, "state"), ...same(seen.actions, actions, "buttons")]);
    }
    const blocked = await read("#/console?data=blocked&lang=en");
    check("blocked: the holder of the lock is named", blocked.all.includes(fixtures.blocked.status.blocked_by) ? [] : ["no holder"]);
    const failedState = await read("#/console?data=failed&lang=en");
    check("failed: what happened is said", failedState.all.includes(fixtures.failed.status.error) ? [] : ["no error"]);
    control("the control page has a console", (await read("#/control?lang=en")).marker === null ? ["no console"] : []);

    // The markers, the first read's error and Retry.
    const loading = await read("#/console?data=loading&lang=en");
    check("loading: marked loading, and said", [...same(loading.marker, "loading", "marker"), ...same(loading.status, en["console-loading"], "status")]);
    const error = await read("#/console?data=error&lang=en");
    check("error: marked failed, the reason as text of its own, and Retry", [
      ...same(error.marker, "failed", "marker"),
      ...(error.alert.startsWith(en["console-error"]) ? [] : [`alert "${error.alert.slice(0, 60)}"`]),
      ...(error.buttons.includes(en["error-retry"]) ? [] : ["no Retry"]),
    ]);

    // An action goes through the system's window: its no starts nothing, and the journal says so; its yes moves the
    // state as the core does, the first start with the consent, and each action is in the journal.
    const notConfirmed = variants(ui, "en", "console-journal-outcome")["not_confirmed"];
    await read("#/console?data=empty&lang=en");
    const said = await click(page, "start", `document.querySelector('[data-console] li[data-by=you][data-outcome=not_confirmed]') !== null`);
    const declined = await page.evaluate(READ);
    check("empty: a start the system's window declines starts nothing", [
      ...(said ? [] : ["the journal does not say it"]),
      ...same(declined.acted, ["start"], "asked"),
      ...same(declined.state, "off", "state"),
      ...(declined.entries.some((entry) => entry.by === "you" && entry.text.includes(notConfirmed)) ? [] : ["not confirmed is not said"]),
      ...(declined.all.includes(en["console-consent-missing"]) ? [] : ["the consent missing is not said"]),
    ]);
    await read("#/console?data=empty&confirm=yes&lang=en");
    const moved = [];
    for (const [action, state] of [["start", "on"], ["pause", "paused"], ["resume", "on"], ["stop", "off"]]) {
      moved.push((await click(page, action, stateIs(state))) ? state : `not ${state}`);
    }
    const yes = await page.evaluate(READ);
    const journal = yes.entries.filter((entry) => entry.by === "you");
    check("empty, yes: start, pause, resume and stop move the state, and the journal keeps each", [
      ...same(moved, ["on", "paused", "on", "off"], "states"),
      ...same(yes.acted, ["start", "pause", "resume", "stop"], "asked"),
      ...same(journal.length, 4, "the journal's entries"),
      ...(journal.at(-1)?.text.includes(en["console-journal-consent"]) ? [] : ["the first start does not carry the consent"]),
      ...(yes.all.includes(en["console-consent-missing"]) ? ["the consent is still missing"] : []),
    ]);

    await lettingGo({ ui, page, read, check, control, journal: demo.journal.length });

    // Hostile text stays text: on screen as written, nothing run, no element from it.
    const hostile = fixtures.worst.journal.find((action) => action.detail?.includes("<script>"))?.detail ?? "";
    check("worst: hostile text stays text", [
      ...(worst.pwned === null ? [] : ["a script ran"]),
      ...(worst.markup === 0 ? [] : [`${worst.markup} elements from markup`]),
      ...(hostile && worst.all.includes(hostile) ? [] : ["the hostile text is not on screen as written"]),
      ...(worst.entries.length > 100 ? [] : [`${worst.entries.length} entries`]),
    ]);

    let failed = 0;
    for (const [name, problems] of results) {
      console.log(`${problems.length === 0 ? "ok  " : "FAIL"} ${name}${problems.length ? `: ${problems.slice(0, 3).join("; ")}` : ""}`);
      failed += problems.length === 0 ? 0 : 1;
    }
    console.log(`console checks: ${results.length}; failed: ${failed}`);
    const missed = controls.filter(([, problems]) => problems.length === 0).map(([name]) => name);
    console.log(`negative controls, ${controls.length}: ${missed.length === 0 ? "all caught" : `missed ${JSON.stringify(missed)}`}`);
    for (const [name, problems] of controls) console.log(`  ${name}: ${problems.slice(0, 2).join("; ")}`);
    const newErrors = page.consoleErrors.slice(errors);
    console.log(`errors in the console: ${newErrors.length}`);
    for (const message of [...new Set(newErrors)].slice(0, 10)) console.log(`  ${message}`);
    return failed === 0 && missed.length === 0 && newErrors.length === 0;
  },
};

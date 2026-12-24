// Test only. In a build with the `smoke` feature the app reports what the webview rendered, then what it
// could and could not do on this engine, and exits (app/src-tauri/src/smoke.rs judges the checks). Before the
// report it can show the moviola's views for app-smoke to photograph. In a release build `smoke_report`,
// `smoke_corpus` and `smoke_capture` do not exist, and nothing here runs.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type { ConsoleFeedView, ControllerStatusView, Settings } from "./bindings";
import { DECISION, PROPOSAL } from "./demo/sample";
import { STEPS } from "./demo/tour.svelte";
import type { Catalog } from "./i18n";
import { commandsAsked } from "./ipc";
import { appRenderer, type Check, type CorpusCase, v07 } from "./v07";

interface Violation {
  directive: string;
  blocked: string;
}

/** A host that never resolves: a probe that is not blocked fails on DNS, and nothing leaves the machine. */
const ELSEWHERE = "https://example.invalid";

const uncaught: string[] = [];
const violations: Violation[] = [];

function record(message: string): void {
  if (uncaught.length < 20) {
    uncaught.push(message);
  }
}

addEventListener("error", (event) => record(`${event.message} (${event.filename}:${event.lineno})`));
addEventListener("unhandledrejection", (event) => record(`unhandled rejection: ${String(event.reason)}`));
document.addEventListener("securitypolicyviolation", (event) => {
  violations.push({ directive: event.effectiveDirective || event.violatedDirective, blocked: event.blockedURI });
});

/** The page as it arrived, read before any of the app's scripts ran: what its first paint shows. */
const arrived = (() => {
  const root = document.documentElement;
  return {
    direction: root.dataset["dir"] ?? "",
    density: root.dataset["density"] ?? "",
    language: root.lang,
    // The body's colour as drawn: the minified stylesheet spells #000000 as #000.
    ground: getComputedStyle(document.body).backgroundColor,
  };
})();

/** The `--ground` of each direction in tokens.css, as a computed colour. */
const GROUND: Record<string, string> = {
  montaggio: "rgb(20, 18, 15)",
  foglio: "rgb(243, 243, 241)",
  nero: "rgb(0, 0, 0)",
};

/**
 * The settings' restart (#475, Acceptance 1). With no direction saved, the run saves Nero and reloads, before
 * anything else, so every probe runs once, on a page that arrived in Nero: settings.rs serves index.html drawn
 * in the saved settings, after a restart as after a reload. What the first load arrived in rides in the address.
 * A run that starts with Nero already saved is a restart, and goes on at once. True while the page reloads. The page
 * reloads at `start`: the brief, or the guided setup on a computer with no tracker's configuration (#483).
 */
export async function restartInNero(saved: Settings, start: string): Promise<boolean> {
  if (saved.direction === "nero") {
    return false;
  }
  await invoke<Settings>("set_settings", { settings: { direction: "nero" } });
  location.hash = `${start}?arrived=${arrived.direction}`;
  location.reload();
  return true;
}

function firstPaint(saved: Settings, language: string): Check[] {
  const before = new URLSearchParams(location.hash.split("?")[1] ?? "").get("arrived");
  return [
    {
      name: "first paint: the saved direction and density are on <html> before any script",
      ok: arrived.direction === saved.direction && arrived.density === saved.density,
      detail: `${arrived.direction} ${arrived.density}, saved ${saved.direction} ${saved.density}`,
    },
    { name: "first paint: the saved direction's ground", ok: arrived.ground === GROUND[saved.direction], detail: arrived.ground },
    { name: "first paint: the language on <html>", ok: arrived.language === language, detail: arrived.language },
    {
      name: "first paint: with nothing saved, montaggio",
      ok: before === null || before === "montaggio",
      detail: before === null ? "started with nero saved: a restart" : `the first load arrived in ${before}`,
    },
  ];
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

interface Placed {
  section: string;
  number: number;
  rank: number;
}

/** The queue's rows in the DOM's order, with the list of the core's brief each comes from and its place there. */
function rows(): Placed[] {
  return [...document.querySelectorAll<HTMLElement>("li[data-section]")].map((item) => ({
    section: item.dataset["section"] ?? "",
    number: Number(item.dataset["number"]),
    rank: Number(item.dataset["rank"]),
  }));
}

/** The brief's second phase as the screen marks it (#450): `ready`, `failed`, or what it still was after 60 s. */
async function machineAnswered(): Promise<string> {
  const marker = () => document.querySelector<HTMLElement>("[data-machine]")?.dataset["machine"] ?? "";
  for (let waited = 0; marker() === "checking" && waited < 60_000; waited += 100) {
    await sleep(100);
  }
  return marker();
}

/**
 * What `app-smoke` compares with the CLI, taken before any probe adds an element to the page, once the brief's second
 * phase has answered: the blocks of this machine come with it (#450). The tasks that need a session show in their own
 * group, as in the CLI's text, so the core's `waiting_on_owner` comes back by place.
 */
function snapshot(language: string, machine: string) {
  const sections: Record<string, number[]> = { waiting_on_owner: [], ready: [], in_progress: [] };
  for (const row of rows().sort((a, b) => a.rank - b.rank)) {
    (sections[row.section] ??= []).push(row.number);
  }
  return {
    language,
    machine,
    sections,
    headings: [...document.querySelectorAll("h1, h2")].map((node) => node.textContent ?? ""),
    images: document.querySelectorAll("img").length,
    scripts_inline: document.querySelectorAll("script:not([src])").length,
    text: document.body.innerText,
  };
}

/**
 * The order on screen is the core's (#476): inside each group of the queue the places only grow, and each list of
 * the core's brief is there whole, every place once. Otherwise the snapshot's sort could hide a group drawn in
 * another order.
 */
function order(): Check {
  const problems: string[] = [];
  for (const list of document.querySelectorAll("ul.qlist")) {
    const places = [...list.querySelectorAll<HTMLElement>("li[data-section]")].map((item) => Number(item.dataset["rank"]));
    if (places.some((place, index) => index > 0 && place <= (places[index - 1] ?? -1))) {
      problems.push(`a group out of the core's order: ${places.join(",")}`);
    }
  }
  const bySection = new Map<string, number[]>();
  for (const row of rows()) {
    bySection.set(row.section, [...(bySection.get(row.section) ?? []), row.rank]);
  }
  for (const [section, places] of bySection) {
    const sorted = [...places].sort((a, b) => a - b);
    if (sorted.some((place, index) => place !== index)) {
      problems.push(`${section}: places ${sorted.join(",")}`);
    }
  }
  return { name: "the brief's groups keep the core's order", ok: problems.length === 0, detail: problems.join("; ") || "ok" };
}

/** The four features the UX prototype's CSS and dialogs rely on (#473, change 3), used, not only parsed. */
function features(): Check[] {
  const reference = document.createElement("div");
  const probe = document.createElement("div");
  document.body.append(reference, probe);
  // CSSOM, which the CSP allows; a style attribute it would refuse.
  probe.style.color = "color-mix(in srgb, rgb(255, 0, 0) 50%, rgb(0, 0, 255))";
  const mixed = getComputedStyle(probe).color;
  probe.style.accentColor = "rgb(1, 2, 3)";
  const accent = getComputedStyle(probe).accentColor;
  const inherited = getComputedStyle(reference).color;
  reference.remove();
  probe.remove();

  const dialog = document.createElement("dialog");
  document.body.append(dialog);
  let modal = "";
  try {
    dialog.showModal();
    modal = dialog.open ? "open" : "not open";
    dialog.close();
  } catch (error) {
    modal = String(error);
  }
  dialog.remove();

  let focusVisible = "";
  try {
    document.querySelector(":focus-visible");
    focusVisible = CSS.supports("selector(:focus-visible)") ? "supported" : "not supported";
  } catch (error) {
    focusVisible = String(error);
  }

  return [
    { name: "color-mix()", ok: mixed !== "" && mixed !== inherited && mixed !== "rgb(255, 0, 0)", detail: mixed },
    { name: "<dialog> showModal()", ok: modal === "open", detail: modal },
    { name: "accent-color", ok: accent === "rgb(1, 2, 3)", detail: accent },
    { name: ":focus-visible", ok: focusVisible === "supported", detail: focusVisible },
  ];
}

interface Expected {
  name: string;
  directive: string;
  blocked: string;
}

/** V06 on this engine: each probe must be refused by the CSP, seen in a `securitypolicyviolation`. */
async function csp(): Promise<{ checks: Check[]; expected: Expected[] }> {
  const checks: Check[] = [];
  const expected: Expected[] = [];

  let evalRan = true;
  try {
    (0, eval)("1"); // V08: the CSP probe, which the policy must refuse
  } catch {
    evalRan = false;
  }
  checks.push({ name: "csp: eval", ok: !evalRan, detail: evalRan ? "eval ran" : "refused" });
  expected.push({ name: "csp: eval", directive: "script-src", blocked: "eval" });

  const flag = "__smokeInlineScriptRan";
  const script = document.createElement("script");
  script.textContent = `window.${flag} = true;`;
  document.body.append(script);
  script.remove();
  const inlineRan = flag in window;
  checks.push({ name: "csp: inline script", ok: !inlineRan, detail: inlineRan ? "ran" : "refused" });
  expected.push({ name: "csp: inline script", directive: "script-src", blocked: "inline" });

  const styled = document.createElement("div");
  styled.setAttribute("style", "outline: 7px solid rgb(1, 2, 3)");
  document.body.append(styled);
  const styleApplied = getComputedStyle(styled).outlineWidth === "7px";
  styled.remove();
  checks.push({ name: "csp: style attribute", ok: !styleApplied, detail: styleApplied ? "applied" : "refused" });
  expected.push({ name: "csp: style attribute", directive: "style-src", blocked: "inline" });

  const fetched = await fetch(`${ELSEWHERE}/connect`).then(
    () => "answered",
    () => "failed",
  );
  checks.push({ name: "csp: fetch elsewhere", ok: fetched === "failed", detail: fetched });
  expected.push({ name: "csp: fetch elsewhere", directive: "connect-src", blocked: ELSEWHERE });

  const image = new Image();
  image.src = `${ELSEWHERE}/image.png`;
  expected.push({ name: "csp: image elsewhere", directive: "img-src", blocked: ELSEWHERE });

  const frame = document.createElement("iframe");
  frame.src = `${ELSEWHERE}/frame`;
  document.body.append(frame);
  expected.push({ name: "csp: frame elsewhere", directive: "frame-src", blocked: ELSEWHERE });

  const form = document.createElement("form");
  form.action = `${ELSEWHERE}/form`;
  form.method = "get";
  document.body.append(form);
  form.submit();
  expected.push({ name: "csp: form elsewhere", directive: "form-action", blocked: ELSEWHERE });

  // Violation events arrive after the task that caused them.
  await sleep(500);
  frame.remove();
  form.remove();
  return { checks, expected };
}

/**
 * Engines name the same refusal differently: `script-src-elem` or `script-src`, `inline` or nothing, and a
 * blocked frame by its origin only. The directive tells the probes apart.
 */
function matches(violation: Violation, expected: Expected): boolean {
  const inline = expected.blocked === "inline" || expected.blocked === "eval";
  return (
    violation.directive.startsWith(expected.directive) &&
    (violation.blocked.startsWith(expected.blocked) || (inline && violation.blocked === ""))
  );
}

/** V09 on this engine: `on_navigation` and `on_new_window` keep the page where it is. */
async function navigation(): Promise<Check[]> {
  const opened = window.open(`${ELSEWHERE}/window`, "_blank");
  const here = location.href;
  location.href = `${ELSEWHERE}/navigation`;
  // A navigation that was not refused unloads this page, and the app's watchdog fails the run.
  await sleep(500);
  return [
    { name: "navigation: window.open", ok: opened === null, detail: opened === null ? "refused" : "a window opened" },
    { name: "navigation: location", ok: location.href === here, detail: location.href },
  ];
}

/** V10 on this engine: plugins, window APIs and unknown commands are refused, with an error. */
async function acl(): Promise<Check[]> {
  const refused: [string, Record<string, unknown>][] = [
    ["plugin:shell|execute", { program: "probe", args: ["--version"] }],
    ["plugin:fs|read_file", { path: "/etc/hosts" }],
    ["plugin:opener|open_url", { url: `${ELSEWHERE}/opener` }],
    ["plugin:window|set_title", { label: "main", value: "x" }],
    ["plugin:event|emit", { event: "smoke", payload: 1 }],
    ["plugin:webview|internal_toggle_devtools", {}],
    ["read_file", { path: "/etc/hosts" }],
  ];
  const checks: Check[] = [];
  for (const [command, args] of refused) {
    const outcome = await Promise.race([
      invoke(command, args).then(
        () => "allowed",
        (error: unknown) => `refused: ${String(error)}`,
      ),
      sleep(5000).then(() => "no answer"),
    ]);
    // Refused by the ACL itself, whose message says so: a call it let through could fail in the command.
    checks.push({ name: `acl: ${command}`, ok: outcome.includes("not allowed"), detail: outcome });
  }
  return checks;
}

/**
 * The threat model's minimal set for events (§3.3, an open point of V29): the smoke capability grants
 * only `core:event:allow-listen` and `allow-unlisten`, and the core pings this window.
 */
async function events(): Promise<Check[]> {
  let received = 0;
  let detail = "";
  try {
    const stop = await listen("smoke-ping", () => {
      received += 1;
    });
    for (let waited = 0; received === 0 && waited < 3000; waited += 100) {
      await sleep(100);
    }
    await stop();
    detail = received > 0 ? "received, then stopped listening" : "no event in 3 s";
  } catch (error) {
    detail = `refused: ${String(error)}`;
  }
  return [{ name: "events: listen and unlisten with the two event permissions", ok: received > 0, detail }];
}

/**
 * The controller of a fresh run (#481, V25): off before any consent, and a start the system's window refuses (a smoke
 * run's always does) leaves it off, with no round, and the refusal in the journal. On the Dry engine nothing would
 * launch even if it started: this proves the consent's gate, on each engine, through the window's commands.
 */
async function controller(): Promise<Check[]> {
  try {
    const before = await invoke<ControllerStatusView>("get_controller_status");
    const after = await invoke<ControllerStatusView>("set_controller_state", { action: "start" });
    await sleep(1000);
    const feed = await invoke<ConsoleFeedView>("get_console_feed", { cursor: null });
    const last = feed.journal.at(-1);
    return [
      {
        name: "controller: off before any consent",
        ok: before.state === "off" && before.consent_at === null,
        detail: `${before.state}, consent ${before.consent_at ?? "none"}`,
      },
      {
        name: "controller: a start the system's window refuses leaves it off",
        ok: after.state === "off" && feed.status.state === "off" && feed.status.consent_at === null,
        detail: `${after.state}, then ${feed.status.state}`,
      },
      { name: "controller: no round", ok: feed.rounds.length === 0 && !feed.status.round, detail: `${feed.rounds.length} rounds` },
      {
        name: "controller: the refusal in the journal",
        ok: last?.action === "start" && last.outcome === "not_confirmed",
        detail: last ? `${last.action} ${last.outcome}` : "no entry",
      },
    ];
  } catch (error) {
    return [{ name: "controller: the console's commands answer", ok: false, detail: String(error) }];
  }
}

/** What app-smoke answers for a view it photographed (`smoke_capture` in app/src-tauri/src/smoke.rs, #597). */
interface Shot {
  /** The screenshot's file, or none: the run asks for no screenshot. */
  file: string | null;
  detail: string;
  /** The view to show next, or none: the views end here. */
  next: View | null;
}

/**
 * A view to show: its name, the app's address that shows it, a selector that matches once it shows its data, and the
 * element to scroll to the top of the window, or none for the screen's top.
 */
interface View {
  view: string;
  address: string;
  ready: string;
  scroll?: string | null;
}

/** How many times a screen has said it has drawn (App.svelte's `onsettled`), the brief's first time included. */
let drawn = 0;
let started = false;

/**
 * App.svelte's `onsettled`, as main.ts hands it on: the brief's first time, the screen app-smoke compares with the
 * CLI, starts the run; the brief says it once its second phase has answered too (#450), so the run and the views
 * start from the brief whole. The times after it are the views the run shows.
 */
export function settled(strings: Catalog): void {
  drawn += 1;
  if (!started) {
    started = true;
    // A computer with no tracker's configuration starts in the guided setup (#483): the run walks it instead.
    void (location.hash.startsWith("#/setup") ? setupSmoke(strings) : runSmoke(strings));
  }
}

/** Polls `test` every 100 ms for at most `ms`: whether it came true. */
async function until(test: () => boolean, ms: number): Promise<boolean> {
  for (let waited = 0; waited < ms; waited += 100) {
    if (test()) return true;
    await sleep(100);
  }
  return test();
}

const setupMark = (key: "setup" | "step"): string => document.querySelector<HTMLElement>(".setup")?.dataset[key] ?? "";

/** Goes to the setup's `step` and waits for its read: how it ended, `ready` or `failed`, or what it still was. */
async function toStep(step: string): Promise<string> {
  location.hash = `#/setup/${step}`;
  await until(() => setupMark("step") === step && ["ready", "failed"].includes(setupMark("setup")), 60_000);
  return setupMark("setup");
}

/** What the step's answer says on the screen (`data-said`), once it says it, or `none`. */
async function saidAfter(ms: number): Promise<string> {
  await until(() => document.querySelector("[data-said]") !== null || !location.hash.startsWith("#/setup/services"), ms);
  return document.querySelector<HTMLElement>("[data-said]")?.dataset["said"] ?? "none";
}

/**
 * The guided setup in the real app (#483/V1). The run walks it by its screens, as a person would. First the plan as
 * the tracker's step shows it, each item's v1 id, scope, outcome and action, for app-smoke to compare with `init plan`.
 * Then, where the plan can be applied, the apply button, whose system's window a smoke run's core answers yes. Then,
 * only once the tracker's step wrote, the probes: refused in English, granted in Italian. Last the steps as the last
 * screen marks them, the controller through its command (still off: #483/V5), and the control room when it opens.
 */
async function setupSmoke(strings: Catalog): Promise<void> {
  const read = await toStep("tracker");
  const items = [...document.querySelectorAll<HTMLElement>("tr[data-item]")].map((row) => ({
    item: row.dataset["item"] ?? "",
    scope: row.dataset["scope"] ?? "",
    outcome: row.dataset["outcome"] ?? "",
    action: row.dataset["action"] ?? "",
  }));
  let applied = "none";
  const apply = document.querySelector<HTMLButtonElement>(".setup-foot button[data-primary]:not([disabled])");
  if (apply) {
    apply.click();
    applied = await until(() => document.querySelector("[data-said]") !== null, 90_000).then(
      () => document.querySelector<HTMLElement>("[data-said]")?.dataset["said"] ?? "none",
    );
  }
  let probes = "none";
  if (applied === "done") {
    await toStep("services");
    document.querySelector<HTMLButtonElement>(`[data-probes-answer="${strings.language === "it" ? "grant" : "refuse"}"]`)?.click();
    probes = await saidAfter(30_000);
    if (probes === "none" && location.hash.startsWith("#/setup/finish")) probes = "done";
  }
  const finish = await toStep("finish");
  const steps = Object.fromEntries(
    [...document.querySelectorAll<HTMLElement>("li.check[data-check]")].map((row) => [row.dataset["check"] ?? "", row.dataset["done"] === "true"]),
  );
  const controller = await invoke<ControllerStatusView>("get_controller_status").then(
    (status) => status.state,
    (error: unknown) => `no answer: ${String(error)}`,
  );
  const first = await firstSmoke();
  const demo = await demoSmoke();
  let end = location.hash;
  const go = document.querySelector<HTMLAnchorElement>('.setup-foot a[data-primary][href="#/brief"]');
  if (go) {
    const before = drawn;
    go.click();
    await until(() => drawn > before && location.hash === "#/brief", 30_000);
    end = location.hash;
  }
  const checks: Check[] = [
    { name: "setup: the tracker's step reads", ok: read === "ready", detail: read },
    { name: "setup: the last step reads", ok: finish === "ready", detail: finish },
    { name: "setup: the controller is off at the end, through its command", ok: controller === "off", detail: controller },
    {
      name: "demo: opened from the last step, walked whole, no command asked, and back there",
      ok: demo.steps.length === STEPS.length && demo.asked.length === 0 && demo.back === finishAddress,
      detail: `${demo.steps.join(" > ")} · asked ${demo.asked.join(", ") || "nothing"} · back at ${demo.back}`,
    },
    { name: "no uncaught error", ok: uncaught.length === 0, detail: uncaught.join(" | ") },
  ];
  const setup = { items, applied, probes, steps, controller, end, first, demo };
  await invoke("smoke_report", { report: { language: strings.language, setup, checks, user_agent: navigator.userAgent } });
}

/**
 * The first project in the real app (#846), from the setup's last step, which offers it only once every step is done:
 * the look at the run's own tracker, the first answer, and the start, whose system's window a smoke run's core answers
 * no. What the screen says would be made, and how the start ended; app-smoke checks that nothing was written.
 */
async function firstSmoke(): Promise<{ offered: boolean; standing: string; plan: string; folder: string; ended: string }> {
  const opener = document.querySelector<HTMLAnchorElement>("[data-first-open]");
  if (!opener) return { offered: false, standing: "", plan: "", folder: "", ended: "" };
  opener.click();
  const data = (name: string, key: string): string => document.querySelector<HTMLElement>(`[data-first-${name}]`)?.dataset[key] ?? "";
  const words = (selector: string): string => document.querySelector<HTMLElement>(selector)?.innerText ?? "";
  await until(() => data("standing", "firstStanding") !== "" || document.querySelector(".setup-col .warning") !== null, 60_000);
  const standing = data("standing", "firstStanding") || words(".setup-col .warning");
  const plan = words(".first-plan");
  const folder = words(".first-path");
  const field = document.querySelector<HTMLTextAreaElement>("#first-work");
  if (field) {
    field.value = "A newsletter for the neighbourhood";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    await until(() => document.querySelector('button[data-primary]:not([aria-disabled="true"])') !== null, 5_000);
    document.querySelector<HTMLButtonElement>("button[data-primary]")?.click();
    await until(() => data("ended", "firstEnded") !== "", 60_000);
  }
  const ended = data("ended", "firstEnded");
  await toStep("finish");
  return { offered: true, standing, plan, folder, ended };
}

/** The setup's last step, where the guided demo opens and comes back to. */
const finishAddress = "#/setup/finish";

/** Each step of the guided demo's tour, drawn with the sample project's data (#845). */
const DEMO_READY: Record<string, () => boolean> = {
  brief: () => document.querySelector<HTMLElement>("[data-brief]")?.dataset["brief"] === "ready" && document.querySelector(`[data-number="${DECISION}"]`) !== null,
  proposal: () => document.querySelector(`[data-memo="ready"][data-number="${PROPOSAL}"]`) !== null,
  decision: () => document.querySelector(`[data-memo="ready"][data-number="${DECISION}"]`) !== null,
  daily: () => document.querySelector<HTMLElement>("[data-daily]")?.dataset["daily"] === "ready",
  moviola: () => document.querySelector<HTMLElement>("[data-moviola]")?.dataset["moviola"] === "ready",
  console: () => document.querySelector<HTMLElement>("[data-console]")?.dataset["console"] === "ready",
  idea: () => document.querySelector<HTMLElement>("[data-idea]")?.dataset["idea"] === "ready",
};

/**
 * The guided demo in the real app (#845), from the setup's last step: opened by its button, walked to its last step
 * with Next, each step once its screen has drawn the sample, then left. The commands asked of the core between the
 * opening and the click on «Exit the demo» are counted where every command of the app goes (lib/ipc.ts): the demo
 * asks for none. The count stops before the exit, since the setup reads itself again once it is back.
 */
async function demoSmoke(): Promise<{ steps: string[]; asked: string[]; back: string }> {
  const opener = document.querySelector<HTMLButtonElement>("[data-demo-open]");
  if (!opener) return { steps: [], asked: [], back: location.hash };
  const before = commandsAsked();
  opener.click();
  const steps: string[] = [];
  for (const [index, step] of STEPS.entries()) {
    if (index > 0) document.querySelector<HTMLButtonElement>('[data-tour="next"]')?.click();
    const ready = DEMO_READY[step.id] ?? (() => false);
    if (!(await until(() => document.querySelector<HTMLElement>("[data-demo-bar]")?.dataset["step"] === step.id && ready(), 15_000))) break;
    steps.push(step.id);
  }
  const asked = [...commandsAsked()].filter(([command, times]) => times > (before.get(command) ?? 0)).map(([command]) => command);
  document.querySelector<HTMLButtonElement>("[data-demo-exit]")?.click();
  await until(() => location.hash === finishAddress && setupMark("setup") === "ready", 30_000);
  return { steps, asked, back: location.hash };
}

/** The longest a view may take to draw, and the silence after its screen's last word that counts as drawn. */
const DRAW_LIMIT_MS = 15000;
const QUIET_MS = 600;

/** Two frames painted, or half a second where the engine paints none, as in a window it hides. */
function painted(): Promise<void> {
  const frames = new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
  return Promise.race([frames, sleep(500)]);
}

/** The room left above an element scrolled to the top of the screen. */
const SCROLL_MARGIN_PX = 12;

/**
 * The part of the screen the screenshot shows: the element `scroll` names at the top of its screen, or the screen at
 * its top, where a view at another address of the same screen would otherwise stay scrolled. Only the screen scrolls:
 * `scrollIntoView` would move the shell around it too, sidebar and all, when the screen cannot scroll that far. The
 * reason it could not, or nothing.
 */
function scrolled(scroll: string | null | undefined): string {
  if (!scroll) {
    for (const screen of document.querySelectorAll<HTMLElement>(".screen")) {
      screen.scrollTo({ top: 0 });
    }
    return "";
  }
  const target = document.querySelector(scroll);
  const screen = target?.closest<HTMLElement>(".screen") ?? null;
  if (target === null || screen === null) {
    return `nothing to scroll to in a screen: ${scroll}`;
  }
  const below = target.getBoundingClientRect().top - screen.getBoundingClientRect().top;
  screen.scrollTo({ top: screen.scrollTop + below - SCROLL_MARGIN_PX });
  // Its top in the window, or the screenshot would not show it.
  const top = Math.round(target.getBoundingClientRect().top);
  return top >= -1 && top < innerHeight - 1 ? "" : `${scroll} is not in the window: its top at ${top} px of ${innerHeight}`;
}

/**
 * Shows a view and waits until it has drawn: its screen says so and its selector matches, then no new word for a
 * while, because a project's moviola says it twice when it first draws and its panel at the playhead reads after.
 * A view on the address already shown is no navigation: the screen does not draw again, nor say so, and the view
 * waits only for its selector. Then the screen scrolls to what the view shows. The reason it never drew, or nothing.
 */
async function show(next: View): Promise<string> {
  if (!next.address.startsWith("#/")) {
    return `not an address of the app: ${next.address}`;
  }
  const before = drawn;
  const was = location.href;
  location.hash = next.address;
  const moved = location.href !== was;
  const start = Date.now();
  const late = (): boolean => Date.now() - start > DRAW_LIMIT_MS;
  while ((moved && drawn === before) || document.querySelector(next.ready) === null) {
    if (late()) {
      return moved && drawn === before ? `its screen never drew in ${DRAW_LIMIT_MS / 1000} s` : `nothing matches ${next.ready}`;
    }
    await sleep(50);
  }
  for (let seen = drawn; ; seen = drawn) {
    await sleep(QUIET_MS);
    if (drawn === seen || late()) {
      break;
    }
  }
  const unscrolled = scrolled(next.scroll);
  await painted();
  return unscrolled;
}

/**
 * The moviola's views in WKWebView and WebKitGTK (#597): from the brief, where the checks leave the page, the run
 * shows each view app-smoke names and waits while it takes the screenshot. A view that does not draw is a failure,
 * and is photographed all the same: the screenshot shows what the window shows. A run that asks for no screenshot,
 * on Windows or in the second language, shows nothing and says so.
 */
async function views(): Promise<Check[]> {
  const checks: Check[] = [];
  let view = "brief";
  for (let step = 0; step < 16; step += 1) {
    let shot: Shot;
    try {
      shot = await invoke<Shot>("smoke_capture", { view });
    } catch (error) {
      checks.push({ name: `views: ${view}`, ok: false, detail: String(error) });
      return checks;
    }
    if (shot.file === null) {
      checks.push({ name: "views: not photographed in this run", ok: true, detail: shot.detail });
      return checks;
    }
    checks.push({ name: `views: ${view}`, ok: true, detail: `${shot.file}, ${shot.detail}` });
    const next = shot.next;
    if (next === null) {
      return checks;
    }
    const failed = await show(next).catch((error: unknown) => String(error));
    if (failed) {
      checks.push({ name: `views: ${next.view} drawn`, ok: false, detail: failed });
    }
    view = next.view;
  }
  checks.push({ name: "views: they end", ok: false, detail: "more views than a run shows" });
  return checks;
}

async function runSmoke(strings: Catalog): Promise<void> {
  const report = snapshot(strings.language, await machineAnswered());
  const ordered = order();
  const saved = await invoke<Settings>("get_settings");
  // V07 first, while the page has no probe's element, violation or request in it.
  const cases = await invoke<CorpusCase[]>("smoke_corpus");
  const checks = await v07(cases, appRenderer(strings));
  checks.push(ordered);
  checks.push(...firstPaint(saved, strings.language));
  checks.push(...features());
  const { checks: cspChecks, expected } = await csp();
  checks.push(...cspChecks);
  checks.push(...(await navigation()));
  checks.push(...(await acl()));
  checks.push(...(await events()));
  checks.push(...(await controller()));
  // Before the last two checks, so an error or a refusal of the CSP in the moviola's views fails the run too.
  checks.push(...(await views()));

  for (const probe of expected) {
    const seen = violations.some((violation) => matches(violation, probe));
    checks.push({ name: `${probe.name}: violation reported`, ok: seen, detail: `${probe.directive} ${probe.blocked}` });
  }
  const unexpected = violations.filter((violation) => !expected.some((probe) => matches(violation, probe)));
  checks.push({
    name: "no other CSP violation",
    ok: unexpected.length === 0,
    detail: unexpected.map((violation) => `${violation.directive} ${violation.blocked}`).join(", "),
  });
  checks.push({ name: "no uncaught error", ok: uncaught.length === 0, detail: uncaught.join(" | ") });

  await invoke("smoke_report", { report: { ...report, checks, user_agent: navigator.userAgent } });
}

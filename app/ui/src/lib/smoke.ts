// Test only. In a build with the `smoke` feature the app reports what the webview rendered, then what it
// could and could not do on this engine, and exits (app/src-tauri/src/smoke.rs judges the checks). In a
// release build `smoke_report` and `smoke_corpus` do not exist, and nothing here runs.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type { ConsoleFeedView, ControllerStatusView, Settings } from "./bindings";
import type { Catalog } from "./i18n";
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
 * A run that starts with Nero already saved is a restart, and goes on at once. True while the page reloads.
 */
export async function restartInNero(saved: Settings): Promise<boolean> {
  if (saved.direction === "nero") {
    return false;
  }
  await invoke<Settings>("set_settings", { settings: { direction: "nero" } });
  location.hash = `#/brief?arrived=${arrived.direction}`;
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

export async function runSmoke(strings: Catalog): Promise<void> {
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

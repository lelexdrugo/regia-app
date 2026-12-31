/** Alpha's second moment, whose report is a reference to `{dati}`: braces of someone else's text, which the limits proof
 * tells from a parameter the catalog left in braces. */
export const BRACES = "alpha/01JCM200000000000000000000";

// The views the app has, each in every state of its fixtures (harness/main.ts): what the catalog and limits
// proofs render. A new view adds its routes here.
export const VIEWS = [
  ...["demo", "worst", "empty", "one", "huge", "loading", "error"].map((data) => `#/brief?data=${data}`),
  // The brief's second phase (#450): still out, and failed.
  ...["hold", "error"].map((machine) => `#/brief?data=worst&machine=${machine}`),
  // What the checks behind «Off the tracker» could not look at (#932): every cause, over the findings and with none.
  "#/brief?data=worst&unchecked=all",
  "#/brief?data=empty&unchecked=all",
  // Why git did not read, when the core knows it (#954), with what it said opened; and one alone, as a person meets it.
  "#/brief?data=worst&unchecked=git&why=all&details=open",
  ...["program_missing", "program_unconfirmed", "not_a_repo", "remote_silent"].map((why) => `#/brief?data=one&unchecked=git&why=${why}`),
  // The memo of a task (#477): a Decision with what it unblocks, a long irreversible one, a session's, a Proposal, and
  // a number the tracker does not have.
  ...["101", "104", "105", "102", "999"].map((task) => `#/brief/${task}?data=demo`),
  // A memo that asks more than one thing (#969): several questions, one of them with no letters, points numbered in
  // bold, no letters at all, and two questions with the same number, answered in words.
  ...["three-questions", "first-unlettered", "bold-headings", "open-points", "same-number"].map((shape) => `#/brief/101?data=demo&memo=${shape}`),
  // A Proposal's own text (#972): long, none, under a memo with letters or with several questions, of one that asks for a
  // session; a Decision with no memo; and a memo of one question with a long option.
  ...["long", "empty", "letters", "many", "session", "session-letters"].map((shape) => `#/brief/102?data=demo&proposal=${shape}`),
  ...["none", "long-option"].map((shape) => `#/brief/101?data=demo&memo=${shape}`),
  ...["moviola", "console", "settings"].map((section) => `#/${section}?data=demo`),
  // The dailies (#479) in each state of their fixtures, a question, a computer with no folder for the note, with and
  // without projects (#975), a closing refused, and their end once closed, with a copy elsewhere and with none.
  ...["demo", "worst", "empty", "one", "huge", "loading", "error"].map((data) => `#/daily?data=${data}`),
  "#/daily/101?data=demo",
  "#/daily?data=demo&home=none",
  "#/daily?data=empty&home=first",
  "#/daily?data=demo&close=1",
  "#/daily?data=demo&close=1&sync=no_remote",
  "#/daily?data=demo&close=fail",
  // The story (#965): twelve tasks closed with long titles, ten of them shown and then all; the check of the project
  // folders still out, and failed.
  "#/daily?data=demo&closed=12",
  "#/daily?data=demo&closed=12&details=open",
  ...["hold", "error"].map((machine) => `#/daily?data=demo&machine=${machine}`),
  // The moviola: the portfolio in each state, then each project's lanes, one with no milestone, one unknown.
  ...["empty", "error", "loading"].map((data) => `#/moviola?data=${data}`),
  ...["alpha", "beta", "gamma", "viewer", "frame", "nowhere"].map((project) => `#/moviola/${project}?data=demo`),
  // A moment open (#487): every section with links and markup in a text, no notes, notes refused, reviews with a
  // paper's deviations, a task with no session and no tokens, and references to `{dati}` and to another machine's path.
  ...["frame/01JCF000000000000000000000", "frame/01JCF200000000000000000000", "alpha/01JCM300000000000000000000", "alpha/01JCM5B0000000000000000000", BRACES]
    .map((moment) => `#/moviola/${moment}?data=demo`),
  "#/moviola/frame/01JCF100000000000000000000?data=demo&notes=fail",
  // The search (#487): moments found by a word, by a #number, and none, which says why.
  ...["probe", "%2399", "zzzz", "%23404"].map((q) => `#/moviola/alpha?data=demo&q=${q}`),
  // The overview (#598): the advanced filters with kinds hidden and a direction chosen; a search the filters empty;
  // the panel at the playhead with its notes refused.
  "#/moviola/alpha?data=demo&filters=advanced&hide=gate,exception&lane=probe-b",
  "#/moviola/alpha?data=demo&q=probe&hide=exploration,abandonment,exception,rejoin",
  "#/moviola/frame?data=demo&notes=fail&lane=probe",
  // The story as text (#490), open: every moment and every direction's record, markup in a text included.
  ...["alpha", "frame", "viewer"].map((project) => `#/moviola/${project}?data=demo&text=open`),
  // The comfortable density is larger in every measure, and the setup may choose it (#483).
  "#/brief?data=worst&density=comfortable",
  "#/settings?data=demo&density=comfortable&dir=nero",
  // «Leave an idea» and a session on a task (#478): the form, a refused idea; a session without the host (no interface
  // and the terminal), with the host, a task at work, a session at work with the principal changed; the console's list
  // of the sessions opened, and the settings with the host's tabs.
  "#/idea?data=demo",
  "#/idea?data=demo&ideafail=1",
  "#/session/12?data=demo",
  "#/session/12?data=demo&host=1",
  "#/session/7?data=demo&busy=7",
  "#/session/12?data=demo&principal=codex&from=console",
  "#/session/9?data=demo&inbox=9",
  "#/console?data=demo&principal=codex",
  "#/settings?data=demo&host=1&tabs=close",
  // The notice of an update in the corner, over a screen, and Settings offering it (#834); an install that failed.
  "#/brief?data=demo&update=ready",
  "#/settings?data=demo&update=ready",
  "#/brief?data=worst&update=failed",
  // The help, open over a screen: the keys and the words.
  "#/settings?data=demo&help=1",
  // The sidebar's quota on a fixture (#439/D29), under and over the 75 % where nothing starts by itself.
  "#/brief?data=demo&quota=6",
  "#/console?data=demo&quota=82",
  // The console (#481) in each state of its fixtures: off with the probes refused, paused, blocked by another holder
  // of the lock, failed, its sources still reading or unread, the worst case, and the first read waiting or refused.
  ...["empty", "paused", "blocked", "failed", "reading", "unread", "worst", "loading", "error"].map((data) => `#/console?data=${data}`),
  // Turned on again, and one run asked for, off and paused, while the last run finishes: each waits for it (#958, #960).
  "#/console?data=waiting",
  "#/console?data=waiting-round",
  "#/console?data=waiting-round-paused",
  // The settings name another agent than the one the controller started with (#954).
  "#/console?data=demo&agent=changed",
  // A stopped session the owner let go (#992), with the controller on and off.
  "#/console?data=demo&letgo=1",
  "#/brief?data=demo&letgo=1&controller=off",
  // The setting «open at login» on (#481).
  "#/settings?data=demo&login=on",
  // The levers: the agents' services with the probes refused, read, the settings broken, one service, codex the
  // principal, the read failed; the projects' levers, their worst case and their read failed; the budget's, with
  // a change of the policy active, the worst case and the read failed; the sidebar's quota from the levers' read.
  ...["off", "on", "broken", "one", "error"].map((levers) => `#/settings/services?data=demo&levers=${levers}`),
  "#/settings/services?data=demo&levers=on&principal=codex",
  ...["off", "worst", "error"].map((levers) => `#/settings/projects?data=demo&levers=${levers}`),
  ...["off", "override", "worst", "unread", "error"].map((levers) => `#/settings/budget?data=demo&levers=${levers}`),
  ...["on", "open", "nohost", "nohome", "error"].map((dailies) => `#/settings/dailies?data=demo&dailies=${dailies}`),
  ...["mixed", "confirmed", "unreadable", "worst", "error"].map((programs) => `#/settings/programs?data=demo&programs=${programs}`),
  // The dailies' configuration file not committed, and its other states; the GitHub area in each case of its
  // account and of its tracker, the worst case and a read that fails; the console with refused starts.
  ...["uncommitted", "norepo", "unknown"].map((file) => `#/settings/dailies?data=demo&dailiesfile=${file}`),
  ...["in", "out", "refused", "missing", "unconfirmed", "late", "failed", "untracked", "unreadable", "worst", "error"].map((github) => `#/settings/github?data=demo&github=${github}`),
  "#/console?data=demo&refused=1",
  "#/brief?data=demo&levers=on",
  // The guided setup (#483): each step on the clean machine, then each case where a step stops or says something of
  // its own, and the worst case's long names on the steps that show them.
  ...["welcome", "tools", "github", "tracker", "services", "finish"].map((step) => `#/setup/${step}?data=demo`),
  ...["signedout", "noscope", "login", "unconfirmed", "error"].map((kind) => `#/setup/github?data=demo&case=${kind}`),
  ...["existing", "other", "different", "desk", "worst"].map((kind) => `#/setup/tracker?data=demo&case=${kind}`),
  "#/setup/tools?data=demo&case=nogh&programs=nogh",
  "#/setup/github?data=demo&case=worst",
  "#/setup/welcome?data=demo&density=comfortable",
  // The last step with everything set, and the desk no project can have; the first project (#846) in each case of the
  // core's answer, with the host app, and where it hands over: the idea with its line, the session with a reason.
  "#/setup/finish?data=demo&done=yes",
  "#/setup/tracker?data=demo&case=unusable",
  ...["new", "there", "nodesk", "unusable", "error", "worst"].map((first) => `#/setup/first?data=demo&first=${first}`),
  "#/setup/first?data=demo&first=worst&host=1",
  "#/idea?data=demo&from=setup",
  "#/session/9?data=demo&inbox=9&host=1&refused=1",
  // The guided demo (#845): each step of its tour on its screen with the sample project's data, the bar above it, and
  // a screen of the person's own data, which the demo leaves out, at the last step.
  "#/brief?data=demo&tour=brief",
  "#/brief/8?data=demo&tour=proposal",
  "#/brief/7?data=demo&tour=decision",
  "#/daily?data=demo&tour=daily",
  "#/moviola/open-day?data=demo&tour=moviola",
  "#/console?data=demo&tour=console",
  "#/idea?data=demo&tour=idea",
  "#/settings?data=demo&tour=idea",
  ...["demo", "worst", "empty", "one", "huge"].map((data) => `#/document?data=${data}`),
  "#/corpus?data=hostile",
];

/** Opens `route` with a fresh page load, and waits until the harness has drawn it. */
export async function open(page, harness, route) {
  await page.goto(`${harness}${route}`);
  await page.waitFor(`document.documentElement.dataset.settled === ${JSON.stringify(route)}`);
}

/** Moves the loaded harness to `route`, and waits until it has drawn it. */
export async function show(page, route) {
  if ((await page.evaluate("location.hash")) === route) {
    return;
  }
  await page.evaluate(`location.hash = ${JSON.stringify(route)}`);
  await page.waitFor(`document.documentElement.dataset.settled === ${JSON.stringify(route)}`);
}

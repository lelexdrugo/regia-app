### Settings.

settings-title = Settings: { $area }
settings-saved = Saved.
settings-saved-fallback = Saved. The fallback is now { $service }, because a service can't be its own fallback.
settings-services-quota-line = { $service } has used { $pct } % of its 5-hour window.
settings-services-running = It applies from the next start: agents already at work finish with the service they started on, and a controller already on keeps its own until you turn it off and on again.
settings-area-services = Agent services
settings-area-general = General
settings-area-github = GitHub
settings-area-projects = Projects
settings-area-about = About
settings-services-lead = The principal is the service that runs the orchestrator, the writing and the code. Review with another model goes to a service other than the writer's.
settings-services-legend = Choose the main service
settings-services-make = Make { $service } the main service
settings-services-principal = main
settings-services-status-ready = ready
settings-services-status-noauth = needs sign-in
settings-services-status-missing = not installed
settings-services-install = Install it to be able to choose it.
settings-services-login = Run { $cli } and sign in.
settings-services-quota = { $service } is over the threshold: the fallback would start now.
settings-services-fallback = Fallback
settings-services-fallback-none = None: I stop and tell you
settings-services-fallback-none-short = none
settings-services-fallback-help = It starts if the main service doesn't answer or has passed 75 % of the 5-hour window.
settings-services-timeout = Deadline
settings-services-timeout-help = It also applies to review with another model.
settings-services-produces = What changes
settings-services-sentence = The orchestrator will start { $principal }. If it hasn't answered after { $min } minutes, it moves to { $fallback }.
settings-services-sentence-none = No service is ready: orchestrators can't start.
settings-services-skill = The skill reads this choice: agents don't have service names written in their text.
settings-jobs = Who does what
settings-jobs-orchestrator = Orchestrator
settings-jobs-writing = Writing and code
settings-jobs-review = Review with another model
settings-jobs-principal = the main service
settings-jobs-other = a service other than the writer
settings-language = Language
settings-language-help = It applies to the app. The CLI follows the system's language.
settings-density = Density
settings-density-compact = Compact
settings-density-comfortable = Comfortable
settings-look = Appearance
settings-look-help = Dark is for dim rooms; Light is for bright daylight.
dir-montaggio = Dark
dir-foglio = Light
dir-nero = Black
settings-github-account = Account
settings-github-account-help = Sign-in is gh's on this machine.
settings-github-ok = connected
settings-github-tracker = Tracker
settings-github-tracker-help = The issues repo and the Project of states.
settings-github-private = Private
settings-github-plan = Tracker check
settings-github-plan-help = Reads again what exists and what's missing. It writes nothing without asking.
settings-github-recheck = Check the tracker again
settings-projects-name = Project
settings-projects-folder = Folder
settings-projects-wip = Parallel workers
settings-about-version = Version
settings-about-network = Network
settings-about-network-help = The app only talks to GitHub and the services you chose.

## The shell of #475: the three directions, and a save that did not happen.

settings-save-failed = Couldn't save: { $reason }

## Open at login (#481).

settings-login = Open at login
settings-login-on = Open { -product } when I log in

## Updates, from the settings (#812): the round the app runs at start, run now.

settings-updates = Updates
settings-updates-help = Version { $version }
settings-updates-check = Check for updates
settings-updates-checking = Checking for updates…
settings-updates-current = You're up to date.
settings-updates-busy = Already checking for updates…
settings-updates-unavailable = This copy of { -product } can't check for updates.
settings-updates-failed = Couldn't check for updates. Try again later.
settings-updates-ready = { -product } { $version } is ready to install.

## What happens to the tabs of the steps and the workers in Orca at the end of their work (#478, R06): shown only with Orca.

settings-host-tabs = At the end of work, in Orca
settings-host-tabs-help = For the workers of the tasks that finish from now on: a tab closed leaves its worktree and its branch as they are.
settings-host-tabs-keep_open = Keep the tabs open, with their transcript
settings-host-tabs-close = Close the tabs

## The agents' services, and the levers of projects and budget: the principal changes after the system's
## confirmation, whose summary the core writes; the levers write what the CLI writes.

settings-area-budget = Budget
settings-areas = Settings areas
settings-loading = Reading…
settings-services-disabled = not enabled
settings-services-enabled-help = Only a service enabled in the agents' settings can be the principal.
settings-services-usage = { $used } % of the 5-hour window used
settings-services-usage-off = usage not measured
settings-services-usage-unknown = usage not read
settings-services-probes-off = The usage probes are off: the quota is not measured and no call goes out. They turn on in the agents' settings, with your consent.
settings-services-error = The agents' settings do not read: { $reason }. Until you fix them by hand, the principal does not change from here.
settings-services-threshold = Above { $pct } % of Claude's 5-hour window no automatic work starts, whatever the principal.
settings-services-apply = Make { $service } the principal
settings-services-confirm-note = Before the change the system asks you to confirm, with this summary.
settings-services-changed = The principal is now { $service }.
settings-jobs-now = Now
settings-jobs-after = With { $service }
settings-jobs-code = Code
settings-jobs-fallback = Review's fallback
settings-jobs-fallback-after = { $service }, after { $minutes } minutes
settings-jobs-degraded = { $service }, in a clean context
settings-projects-lead = A change rewrites the registry of the project's Objective and comments on it with the before and the after, as the CLI does.
settings-projects-priority = Priority
settings-projects-priority-help = 1 is the first.
settings-projects-wip-help = From 1 to 10.
settings-projects-save = Save
settings-projects-save-project = Save the levers of { $project }
settings-projects-saved = Saved: { $changes }.
settings-projects-unchanged = Nothing to change: the values were these already.
settings-projects-warning = Saved, but the comment on the Objective did not go out: { $reason }
settings-projects-failed = Not saved: { $reason }
settings-projects-error = The projects do not read: { $reason }
settings-projects-empty = No project has an open Objective.
settings-budget-lead = The budget policy's thresholds and switches on this machine. A change writes the same file as the CLI and comes off with one click.
settings-budget-automatic = Threshold of automatic work
settings-budget-automatic-help = Above this share of Claude's 5-hour window no automatic work starts.
settings-budget-backfill-on = Backfill has a threshold of its own
settings-budget-backfill = Backfill threshold
settings-budget-backfill-help = Steps moved only by new ideas or by the backlog start below this threshold, which is not above the automatic work's.
settings-budget-caps-on = Caps on Proposals
settings-budget-open = Open Proposals per project
settings-budget-new = New Proposals in 7 days
settings-budget-expiry = How long the change lasts
settings-budget-expiry-keep = As now
settings-budget-expiry-never = No expiry
settings-budget-expiry-12h = 12 hours
settings-budget-expiry-1d = 1 day
settings-budget-expiry-3d = 3 days
settings-budget-expiry-7d = 7 days
settings-budget-note = Note
settings-budget-note-help = Why, for whoever reads the policy later.
settings-budget-save = Save the levers
settings-budget-reset = Back to the base values
settings-budget-failed = Not saved: { $reason }
settings-budget-error = The policy does not read: { $reason }
settings-budget-source-file = Base values: the dossier's policy file.
settings-budget-source-default = Base values: the product's.
settings-budget-file-unreadable = The policy file does not read ({ $reason }): the product's values apply.
settings-budget-override-until = Change active until { $until }.
settings-budget-override-unbounded = Change active, with no expiry.
settings-budget-override-expired = The change has expired: the base values apply.
settings-budget-override-ignored = The change does not apply: { $reason }
settings-budget-override-unreadable = The change does not read: { $reason }
settings-budget-override-none = No change: the base values apply.
settings-budget-override-note = Note: { $note }
settings-budget-drain = The backlog drain is on in the policy file.
settings-budget-quota-unread = The probes have your consent, but Claude's usage was not read.
settings-budget-quota = { $service }: { $used } % used, { $left } % left in the 5-hour window.
settings-principal-confirm-title = Change the principal service?
settings-principal-confirm-lead = { $service } becomes the principal service, in place of { $before }.
settings-principal-confirm-jobs = The orchestrator's steps go to { $orchestrator }, the writing to { $writing }, the code to { $code }; review with another model goes to { $review }.
settings-principal-confirm-degraded = With one service enabled, the review runs on { $service }, in a clean context.
settings-principal-confirm-fallback = Past its deadline of { $minutes } minutes, the review moves to { $fallback }, as now.
settings-principal-confirm-fallback-changed = Past its deadline of { $minutes } minutes, the review now moves to { $fallback }, no longer to { $before }.
settings-principal-confirm-quota = { $service } has used { $used } % of its 5-hour window.
settings-principal-confirm-quota-off = The usage probes are off: the quota of { $service } is not measured.
settings-principal-confirm-quota-unknown = The usage of { $service } was not read.
settings-principal-confirm-threshold = Above { $pct } % of Claude's 5-hour window no automatic work starts, whatever the principal.
settings-principal-confirm-agents = Agents already at work finish with the service they started on; a controller already on keeps { $before } until you turn it off and on again.
settings-principal-confirm-question = Change the principal?
settings-principal-declined = The principal did not change: the system had no confirmation.

## The programs the app starts, as the owner confirmed them (threat model T06): their area of the settings, the system's
## question, whose text the core writes, and the refusals the console shows.
settings-area-programs = Programs
settings-programs-lead = The app starts these programs for you, and the controller starts them for its workers. Each one starts only at the path, and with the file, you confirmed: a program at a new path, or a new file at the same path (as after an update), waits for your confirmation.
settings-programs-name = Program
settings-programs-path = Path
settings-programs-state = State
settings-programs-confirmed = Confirmed
settings-programs-to-confirm = To confirm
settings-programs-not-found = Not found
settings-programs-change-new = never confirmed
settings-programs-change-moved = a new path; the confirmed one was { $from }
settings-programs-change-replaced = the same path with a new file, as after an update
settings-programs-refused = Refused on { $time }: it did not start.
settings-programs-confirm = Confirm…
settings-programs-confirm-help = The system's window lists every program to confirm. Until you say yes they do not start, and the rest of the app goes on.
settings-programs-nothing = Every program found is confirmed.
settings-programs-unreadable = The file of the confirmations does not read, so everything is asked again.
settings-programs-error = The programs do not read: { $reason }
settings-programs-no-folder = This computer has no configuration folder, so the confirmation cannot be kept.
settings-programs-declined = Nothing confirmed: the system had no yes.
settings-programs-question-title = Programs to confirm
settings-programs-question-intro = { -product } starts these programs for you. Confirm that they are the ones you expect:
settings-programs-question-item = • { $program }: { $path } ({ $change })
settings-programs-question-missing = Not found on this computer: { $programs }.
settings-programs-question-after = If you say no, these programs do not start; you can confirm them later in Settings › Programs.
settings-programs-console-title = Programs refused
settings-programs-console-item = { $program } did not start at { $time }: { $path }, { $change }.
settings-programs-console-help = They start once you confirm them in Settings › Programs.

## The GitHub area, read only: the account gh signed in with, and the tracker of the configuration.
settings-github-lead = The account the app works with on GitHub, through gh, and the tracker it works on. You read them here: gh and the regia's setup change them.
settings-github-reading = Reading gh's account…
settings-github-signed-in = gh is signed in as { $login }.
settings-github-signed-out = gh is not signed in on this computer: run gh auth login in a terminal.
settings-github-refused = GitHub refused gh's sign-in, which may have expired or been revoked: run gh auth login again.
settings-github-missing = gh is not on this computer: the area of the programs says where the app looked for it.
settings-github-unconfirmed = gh is not confirmed, so the app does not start it: confirm it in the area of the programs.
settings-github-late = gh did not answer within { $seconds } seconds. It goes on by itself: read again in a moment.
settings-github-failed = gh did not say which account it works with.
settings-github-retry = Read again
settings-github-programs = Open the area of the programs
settings-github-repo = The app works on the tracker { $repo }.
settings-github-project = Its Project, whose title the app does not know: { $url }
settings-github-not-configured = No tracker is configured on this computer: the regia's setup writes it.
settings-github-unreadable = The tracker's configuration does not read: { $reason }
settings-github-error = The GitHub area does not read: { $reason }

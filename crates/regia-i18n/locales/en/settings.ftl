### Settings.

settings-title = Settings: { $area }
settings-saved = Saved.
settings-saved-fallback = Saved. The fallback is now { $service }, because a service can't be its own fallback.
settings-services-quota-line = { $service } has used { $pct } % of the 5-hour window: above 75 % nothing starts automatically, and the fallback starts.
settings-services-running = It applies from the next start: agents already at work finish with the service they started on.
settings-area-services = Agent services
settings-area-general = General
settings-area-github = GitHub
settings-area-projects = Projects
settings-area-about = About
settings-services-lead = The main service is the one the orchestrator starts. The fallback starts when the main service doesn't answer before the deadline.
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
settings-language-help = It applies to the app and the CLI. Agents answer in your language.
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

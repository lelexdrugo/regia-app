### Settings.

settings-title = Settings: { $area }
settings-saved = Saved
settings-saved-fallback = Saved. The fallback is now { $service }, because a service can't be its own fallback.
settings-services-quota-line = { $service } has used { $pct } % of the 5-hour window: above 75 % nothing starts automatically, and the fallback starts.
settings-services-running = It applies from the next start: agents already at work finish with the service they started on.
settings-area-services = Agent services
settings-area-general = General
settings-area-github = GitHub
settings-area-projects = Projects
settings-area-about = About
settings-services-lead = The principal is the service the orchestrator starts. The fallback starts when the principal doesn't answer before the deadline.
settings-services-legend = Choose the principal service
settings-services-make = Make { $service } the principal service
settings-services-principal = principal
settings-services-status-ready = ready
settings-services-status-noauth = needs sign-in
settings-services-status-missing = not installed
settings-services-install = Install it to be able to choose it.
settings-services-login = Run { $cli } and sign in.
settings-services-quota = { $service } is over the threshold: the fallback would start now.
settings-services-fallback = Fallback
settings-services-fallback-none = None: I stop and tell you
settings-services-fallback-none-short = none
settings-services-fallback-help = It starts if the principal doesn't answer or has passed 75 % of the 5-hour window.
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
settings-jobs-principal = the principal
settings-jobs-other = a service other than the writer
settings-language = Language
settings-language-help = It applies to the app and the CLI. Agents answer in your language.
settings-density = Density
settings-density-help = Compact shows more on a screen; comfortable has more air, for occasional use.
settings-density-compact = Compact
settings-density-comfortable = Comfortable
settings-look = Appearance
settings-look-help = The room is dark; the sheet is for daytime, with a lot of light.
dir-montaggio = Room
dir-foglio = Sheet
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

settings-look-help-three = The room is dark and warm, and it's the default; the sheet is for daytime, with a lot of light; black is pure black, with white strokes.
settings-save-failed = Not saved: { $reason }
settings-language-help-app = It applies to the app at once, without reloading. The command line still follows the system's language.

## Open at login (#481).

settings-login = Open at login
settings-login-help = The system opens the app when you log in. It does not turn the controller on: that asks for your consent in the console.
settings-login-on = Open the app when I log in

## Updates, from the settings (#812): the round the app runs at start, run now.

settings-updates = Updates
settings-updates-help = This is version { $version }. Updates come from the app's public releases on GitHub, with no account needed, and nothing installs until you say yes.
settings-updates-check = Check for updates
settings-updates-checking = Checking…
settings-updates-current = This is the latest version.
settings-updates-declined = Not installed. The app asks again at the next start.
settings-updates-installed = Installed: the app starts again.
settings-updates-busy = A check is running already.
settings-updates-unavailable = This build doesn't update itself.
settings-updates-failed = Couldn't check: { $reason }

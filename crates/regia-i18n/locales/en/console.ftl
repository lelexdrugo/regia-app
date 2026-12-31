### The console: the controller, its steps and the quota.

console-title = Console
console-project = Show the address of the GitHub board
console-start = Turn the controller on
console-stop = Stop the controller
console-col-when = When
console-col-project = Project
console-col-outcome = Outcome
console-col-what = What
outcome-dispatched = dispatched
outcome-gate = decision
outcome-idle = waiting
outcome-failed = stopped
console-workers = Agents at work
console-workers-empty = No agents at work.
console-steps-ended = { $n ->
    [one] Finished in the last seven days: { $n } agent
   *[other] Finished in the last seven days: { $n } agents
}
console-steps-ended-more = … and { $n } more
console-watch = Watch
console-budget = Quota
console-budget-five = 5-hour window
console-budget-week = Week
console-budget-reset = resets { $when }
console-policy = Once more than { $pct } % of the 5-hour window is used, nothing starts on its own.
console-locks = In use now
console-locks-note = So that no work is done twice, this computer has one controller at a time, and each project one orchestrator, the agent that plans its work. A second controller or orchestrator stops by itself.
console-locks-empty = Nothing is in use.
console-log = Log
console-log-empty = Empty log.

## The controller in the app (#481): its native questions and its icon in the notification area.

console-confirm-title = { -product }: the controller
console-confirm-start = Turn the controller on? Every { $minutes } minutes it looks for work and starts an agent on a project that has some, until you pause it or turn it off.
console-confirm-resume = Resume the controller? The next run starts now or, if one is still in progress, as soon as that one ends. If another controller is already at work on this computer, nothing starts.
console-confirm-round = Start a run? It starts now or, if one is still in progress, as soon as that one ends. If a project has work, an agent starts. If another controller is already at work on this computer, nothing starts.
console-permission-mode = The agents start without asking for approvals and without a sandbox: they can read and change every file your user can, run any program and use the network.
console-permission-flags = In technical terms: { $flags }.
console-consent-first = This is the controller's first start on this computer: confirming records your consent to this permission mode. If the mode changes, the app asks again.
console-close-told = The window closes and the controller keeps running in the notification area. To stop it, choose “Quit” from its icon's menu.
console-tray-open = Open
console-tray-pause = Pause
console-tray-resume = Resume
console-tray-quit = Quit

## The console's screen (#481): the controller's state and its buttons, the quota, the steps, the locks, the projects
## and the log, in plain words. A word of the controller this catalog does not know is shown as the controller wrote it.

console-state = { $state ->
    [on] On: it looks for work every { $minutes } minutes.
    [waiting] Waiting: it starts again as soon as the current run ends.
    [paused] Paused: it won't look for work until you resume it.
    [blocked] Not started: another controller seemed to be at work on this computer. Press Resume to try again.
    [failed] Stopped by an error.
   *[off] Off: it won't look for work until you turn it on.
}
console-state-label = Controller
console-stopping = Finishing the current run, then stopping.
console-round-running = A run is in progress.
console-round-waiting = The run you asked for starts as soon as the current one ends.
console-blocked-by = The other controller:
console-error-lead = What happened:
console-pause = Pause
console-resume = Resume
console-round = Start a run
console-round-cancel = Cancel the run you asked for
console-acting = Waiting for your answer in the system dialog…
console-act-failed = The controller didn't respond:
console-release-not-listed = this session is no longer one to resume by hand, so the controller isn't waiting for it.
console-consent-given = On { $when } you agreed that the controller's agents work without asking your permission, with access to your files, your programs and the network.
console-consent-missing = No consent yet: you'll be asked the first time you turn it on.
console-mode = Permission mode: what the agents may do
console-agent = When a project has work, it starts an agent with:
console-agent-round = The run in progress uses:
console-agent-chosen = The settings now name another agent, which the controller isn't using yet:
console-agent-apply = To make the change take effect, stop the controller and turn it on again.
console-agent-next = { $state ->
    [off] Next time you turn it on, it will start agents with:
    [waiting] When it starts again, it will start agents with:
    [round] The run you asked for will use:
   *[other] When you resume it, it will start agents with:
}
console-close-note = While the controller is on or paused, closing the window doesn't stop it: the app stays in the notification area.
console-loading = Loading the console…
console-error = Couldn't read the console:
console-updated = Updated at { $when }
console-budget-not-measured = not measured
console-budget-probe-off = Usage tracking is off in the agent settings, so nothing is measured.
console-budget-left = { $left } % left
console-budget-reset-in = resets at { $when }, in { $in }
console-budget-not-open = not started yet: the first message starts it
console-budget-unknown = unknown:
console-budget-reading = Loading the quota…
console-budget-error = Couldn't read the quota:
console-budget-plan = plan { $plan }
console-steps-col-agent = Agent
console-steps-col-state = State
console-steps-col-started = Started
console-lock-state = { $state ->
    [own] in use by this app
    [agent] in use by the agent
    [unnamed] in use
    [held] in use by
    [expired] free again: it was in use by
    [busy] changing right now
    [unreadable] couldn't be read
   *[free] free
}
console-lock-controller = Controller of this computer
console-lock-project = Project
console-lock-expires = Free again when the work ends, or in { $in } if it has already stopped without saying so.
console-lock-own = As long as the controller is running.
console-projects = Projects
console-projects-empty = No projects yet.
console-projects-reading = Loading projects…
console-projects-error = Couldn't read the projects:
console-dossier-ok = all in order
console-dossier-uncommitted = { $n ->
    [one] { $n } file not committed
   *[other] { $n } files not committed
}
console-project-last = Latest news: { $what }
dossier-branch-not-pushed = a worker's branch not pushed
dossier-product-without-clone = a product repository not cloned on this computer
console-log-filter = Show
console-log-all = All
console-log-controller = Controller runs
console-log-you = Your actions
console-log-failures = { $n ->
    [one] 1 failure
   *[other] { $n } failures
}
console-log-failures-only = Failures only
console-log-everything = Everything
console-log-more = Older runs
console-log-details = Details
console-log-none = Nothing to show with this filter.
console-log-round = Run { $round }
console-log-by-controller = controller
console-log-by-you = you
console-decision = { $name ->
    [launch] Started one or more agents.
    [no_launch] No agent started.
    [precheck_broken] The precheck failed: nothing started.
    [idle] Nothing to do.
    [error] The precheck returned an error: nothing started.
    [unexpected_exit] The precheck stopped unexpectedly: nothing started.
    [incoherent] The precheck's answer didn't add up: nothing started.
    [truncated] The precheck's answer was cut off: nothing started.
    [resumed] Resumed a stopped session.
    [resume_error] Couldn't resume a session.
    [suspended] Waiting: a session is suspended until its quota resets.
    [to_resume] Waiting: a stopped session is yours to resume.
   *[other] The run ended, in the controller's words:
}
console-round-failed = The round failed:
console-round-wakeup = Run right after the computer woke from sleep.
console-round-budget = Couldn't read the quota: nothing starts on its own until it can be read.
console-why = Why:
console-reason = { $name ->
    [new_activity-ready] tasks are ready
    [new_activity-reports] new reports came in
    [new_activity-answers] you answered a decision
    [new_activity-inbox] new ideas are in the Inbox
    [new_activity-leases] some task reservations expired
    [new_activity-backlog] ideas wait to be turned into proposals
    [new_activity-silent_workers] a worker went silent
    [idle-no_event] nothing new since the last run
    [idle-busy] an agent is already at work
    [idle-wip_limit] the projects are at their limit of work in progress
    [idle-budget] the quota is past the limit for automatic starts
    [idle-proposals_exhausted] the limit on proposals is reached
    [idle-waiting_on_owner] everything waits for you
    [idle-work_in_progress] work is in progress
    [terminal_state-objective_done] the objective is done
    [terminal_state-stall] the project is stalled
    [error-tracker] the tracker didn't answer in time, or returned an error: the details have the exact message
    [error-runtime] the runtime failed
    [error-unreadable] a file couldn't be read
    [error-internal] an internal error
   *[other] in the controller's words
}
console-row-action = { $name ->
    [launched] an agent started
    [skipped_alive] skipped: its agent is still at work
    [skipped_suspended] skipped: suspended
    [postponed] postponed: this run had already started all the agents it may
    [launch_error] couldn't start
   *[other] in the controller's words
}
console-step-state = { $name ->
    [launched] running
    [alive] running
    [finished] finished
    [suspended] suspended until its quota resets
    [resuming] resuming
    [to_resume] stopped, to resume by hand
   *[other] in the controller's words
}
console-journal = { $action ->
    [start] You turned the controller on.
    [pause] You paused the controller.
    [resume] You resumed the controller.
    [stop] You turned the controller off.
    [round] You asked for a run.
    [cancel_round] You cancelled the run you asked for.
    [quit] You quit the app.
    [release_session] You said you won't resume a stopped session.
   *[other] An action the app doesn't know:
}
console-journal-outcome = { $outcome ->
    [not_confirmed] Not confirmed: nothing started.
    [blocked] Another controller was already at work: nothing started.
    [not_now] Not possible in that state.
    [cancelled] Cancelled: nothing started.
    [failed] Failed:
    [done] Done.
   *[other] An outcome the app doesn't know:
}
console-journal-consent = You also agreed that the controller's agents work without asking your permission, with access to your files, your programs and the network.

## The sessions the app opened (#478, #439/D24): «Watch» shows the one at work, and offers no second one.

console-sessions = Sessions opened from here
console-sessions-empty = No session opened from here.
console-session-open-label = Open a session on task #
console-session-open = Open

## The starts the check of the confirmed programs refused since the app started.
console-refused = Refused starts
console-refused-lead = Programs the app stopped because they are not confirmed, since it started, the last time for each. They did not start, and whoever asked went on without them: for example an agent that started with claude -p in place of Orca.
console-refused-row = { $program }: refused on { $time }, { $why }.
console-refused-programs = Confirm it in the area of the programs

### The console: the controller, its steps and the quota.

console-title = Console
console-sub-on = Controller on. Last step at { $when }, next check at { $next }. Agents at work: { $running }.
console-sub-off = Controller stopped: no step starts until you turn it on. Agents already started finish.
console-project = Open the Project
console-start = Turn the controller on
console-stop = Stop the controller
console-steps = Today's steps
console-steps-empty = No steps today.
console-col-when = When
console-col-project = Project
console-col-outcome = Outcome
console-col-what = What
outcome-dispatched = dispatched
outcome-gate = decision
outcome-idle = waiting
outcome-failed = stopped
console-workers = Agents at work
console-workers-empty = No agent at work.
console-watch = Watch
console-budget = Quota
console-budget-five = 5-hour window
console-budget-week = Week
console-budget-reset = resets { $when }
console-policy = Above { $pct } % of the 5-hour window, nothing starts automatically.
console-locks = Locks
console-locks-empty = No step open.
console-locks-until = until { $when }
console-log = Log
console-log-empty = Empty log.

## The controller in the app (#481): its native questions and its icon in the notification area.

console-confirm-title = { -product }: the controller
console-confirm-start = Turn the controller on? It runs a round every { $minutes } minutes and starts a step for each project with work, until you pause it or turn it off.
console-confirm-resume = Resume the controller? The next round starts now, unless another controller holds the lock.
console-confirm-round = Run one round now? If a project has work, a step starts.
console-permission-mode = The workers start without asking for approvals and without a sandbox: they can read and change every file your user can, run any program and use the network.
console-permission-flags = In technical terms: { $flags }.
console-consent-first = This is the controller's first start on this computer: your yes is kept as your consent to this permission mode. If the mode changes, the app asks again.
console-close-told = The window closes and the controller keeps running: it is the icon in the notification area. To stop it, choose «Quit» from that icon's menu.
console-tray-open = Open
console-tray-pause = Pause
console-tray-resume = Resume
console-tray-quit = Quit

## The console's screen (#481): the controller's state and its buttons, the quota, the steps, the locks, the projects
## and the log, in plain words. A word of the controller this catalog does not know is shown as the controller wrote it.

console-state = { $state ->
    [on] On: a round every { $minutes } minutes.
    [paused] Paused: no round starts until you resume it.
    [blocked] Not started: another controller holds the lock.
    [failed] Stopped by an error.
   *[off] Off: no round starts until you turn it on.
}
console-state-label = Controller
console-stopping = It ends the round under way, then releases the lock.
console-round-running = One round is running.
console-blocked-by = The lock's holder:
console-error-lead = What happened:
console-pause = Pause
console-resume = Resume
console-round = Run one round
console-acting = Waiting for your answer in the system's window…
console-act-failed = The controller did not answer:
console-consent-given = You consented to this permission mode on { $when }.
console-consent-missing = No consent yet: the first start asks for it, in a window of the system.
console-mode = The workers' permission mode
console-agent = The steps' agent:
console-close-note = While the controller is on or paused, closing the window does not stop it: the app stays in the notification area.
console-loading = Reading the console…
console-error = The console did not read:
console-updated = Updated at { $when }
console-budget-not-measured = not measured
console-budget-probe-off = The usage probes are off in the agents' settings: nothing is asked, so nothing is measured.
console-budget-left = { $left } % left
console-budget-reset-in = resets at { $when }, in { $in }
console-budget-not-open = not open: it starts with the first message
console-budget-unknown = unknown:
console-budget-reading = Reading the quota…
console-budget-error = The quota did not read:
console-budget-plan = plan { $plan }
console-steps-col-agent = Agent
console-steps-col-state = State
console-steps-col-started = Started
console-lock-state = { $state ->
    [held] held
    [expired] expired
    [busy] busy right now
    [unreadable] unreadable
   *[free] free
}
console-lock-controller = the controller's lock
console-lock-expires = expires in { $in }
console-projects = Projects
console-projects-empty = No project known yet.
console-projects-reading = Reading the dossiers…
console-projects-error = The dossiers did not read:
console-dossier-ok = dossier in order
console-project-last = The last round: { $what }
dossier-branch-not-pushed = a worker's branch not pushed
dossier-product-without-clone = a product with no clone here
console-log-filter = Show
console-log-all = All
console-log-controller = The controller's rounds
console-log-you = Your actions
console-log-failures = { $n ->
    [one] 1 failure
   *[other] { $n } failures
}
console-log-failures-only = Only the failures
console-log-everything = Everything
console-log-more = Older rounds
console-log-details = Details
console-log-none = Nothing to show with this filter.
console-log-round = Round { $round }
console-log-by-controller = controller
console-log-by-you = you
console-decision = { $name ->
    [launch] It started a step.
    [no_launch] It started no step.
    [precheck_broken] The precheck broke: nothing started.
    [idle] Nothing to do.
    [error] The precheck answered with an error: nothing started.
    [unexpected_exit] The precheck ended as it should not: nothing started.
    [incoherent] The precheck's answer did not add up: nothing started.
    [truncated] The precheck's answer came cut: nothing started.
    [resumed] It resumed a stopped session.
    [resume_error] A resume failed.
    [suspended] It waits: a session is suspended until its quota resets.
    [to_resume] It waits: a stopped session is yours to resume.
   *[other] The round ended, in the controller's words:
}
console-round-failed = The round failed:
console-round-wakeup = Back from a suspension of the computer: a round at once.
console-round-budget = The quota could not be read: nothing starts by itself until it is.
console-why = Why:
console-reason = { $name ->
    [new_activity-ready] tasks are ready
    [new_activity-reports] new reports came in
    [new_activity-answers] you answered a decision
    [new_activity-inbox] new ideas are in the Inbox
    [new_activity-leases] some leases expired
    [new_activity-backlog] ideas wait to be formulated
    [new_activity-silent_workers] a worker went silent
    [idle-no_event] nothing new since the last round
    [idle-busy] a step is already running
    [idle-wip_limit] the projects are at their limit of work in progress
    [idle-budget] the quota is past the threshold of automatic starts
    [idle-proposals_exhausted] the cap on proposals is reached
    [idle-waiting_on_owner] everything waits for you
    [idle-work_in_progress] work is in progress
    [terminal_state-objective_done] the objective is done
    [terminal_state-stall] the project is stalled
    [error-tracker] the tracker did not answer: the computer may be offline
    [error-runtime] the runtime failed
    [error-unreadable] a file did not read
    [error-internal] an internal error
   *[other] in the controller's words
}
console-row-action = { $name ->
    [launched] step started
    [skipped_alive] skipped: its step is still alive
    [skipped_suspended] skipped: suspended
    [postponed] postponed: the round reached its limit of steps
    [launch_error] the start failed
   *[other] in the controller's words
}
console-journal = { $action ->
    [start] You turned the controller on.
    [pause] You paused the controller.
    [resume] You resumed the controller.
    [stop] You turned the controller off.
    [round] You asked for one round.
   *[quit] You quit the app.
}
console-journal-outcome = { $outcome ->
    [not_confirmed] Not confirmed: nothing started.
    [blocked] Another controller held the lock: nothing started.
    [not_now] Not possible in that state.
    [failed] It failed:
   *[done] Done.
}
console-journal-consent = With it, your consent to the permission mode.

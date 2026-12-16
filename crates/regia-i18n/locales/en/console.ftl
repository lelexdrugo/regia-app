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

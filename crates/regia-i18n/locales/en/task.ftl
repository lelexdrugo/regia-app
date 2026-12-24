### The writes of the plan (`task status` and the other commands that change a task): what they print, in
### the prototype's words. A message takes one variable at most: the code joins the parts of a line, which
### starts with `#<number>`.

## `task status`: `#<number> → <status>`, the status in the words of `state-*`.

task-status-set = → { $status }

## `task unblock`: `#<number> sbloccato da #3, #6`, or `#<number>: nessun bloccante da togliere`. The warning
## is followed by ` #<number>`. The comment on the issue is `<task-unblock-comment>: <reason>`, then signed.

task-unblocked = unblocked from { $blockers }
task-unblock-none = no blocker to remove
task-not-a-blocker = warning: #{ $blocker } was not among the blockers of
task-unblock-comment = Unblocked from { $blockers }

## `task new`: `task #<n> creato (padre #<p>, stato <status>, <maturity>) <url>`.

task-created = task #{ $number } created
task-created-parent = parent #{ $parent }
task-created-status = status { $status }
maturity-draft = draft
maturity-ready = ready

## `task maturity`: `#<number> → <label>`. `task block`: `#<number> bloccato da <list as given>`. `task parent`:
## `#<number> è già sub-issue di #<parent>` or `#<number> ora è sub-issue di #<parent>`. `task move`:
## `#<number>: progetto <from> → <to>, sub-issue di #<parent>`.

task-maturity-set = → { $label }
task-blocked = blocked by { $by }
task-parent-already = is already a sub-issue of #{ $parent }
task-parent-set = is now a sub-issue of #{ $parent }
task-moved-from = project { $project }
task-moved-parent = sub-issue of #{ $parent }

## `task new`, `task parent`, `task move`, when the parent has from 90 to 99 sub-issues before the write: a warning on
## stderr, and the command goes on. `warning: #<parent> has <count> sub-issues of <cap> (GitHub's cap): <tail>`, the
## tail naming the command that frees room when it runs on this machine, else saying that the closed ones count.

task-cap-warning = warning:
task-cap-count = has { $count } sub-issues
task-cap-of = of { $cap } (GitHub's cap)
task-cap-archive = free room with `{ $command }`
task-cap-no-archive = the closed ones count too: choose another parent soon

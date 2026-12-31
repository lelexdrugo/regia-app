### The brief: what waits for the owner, what is ready, what runs.

## Shared with the CLI, which prints the same brief.

brief-waiting = Waiting for you
brief-session = Needs a working session with you
brief-ready = Ready to run
brief-in-progress = In progress
brief-by-project = By project
brief-nothing = (nothing)
brief-loading = Loading the brief…
brief-error = Couldn't read the brief: { $reason }
brief-cycle = Tasks that depend on each other in a cycle: { $reason }
brief-truncated = Dependencies only partly read: { $reason }

## The CLI's own (#450): the words of each entry of the JSON. The code joins the parts of a line, and what others
## wrote (titles, folders, reasons, prompts) is shown beside these words, never inside them.

brief-blocked-by = blocked by { $tasks }
brief-parent = parent #{ $n }
brief-codex = Codex: { $warning }
brief-controller-held = Not opened today:
brief-controller-held-why = the chat opened on { $day } has no closing file yet. Close it, or open the new one now with `{ -product } dailies start --force`.
brief-child-waits = #{ $child } waits for its parent #{ $parent }, but the edge from child to parent would close a cycle, or widen one already written, so it does not count.
brief-dossier-repo = in { $repo }
brief-dossier-never-pushed = never pushed
brief-dossier-expected = expected: it waits for the gate
brief-dossier-clone-site = expected where the registry says
brief-dossier-clone-beside = expected beside the project's folder
brief-standup = Standup of { $date }:
brief-standup-done = done
brief-standup-checks_failed = checks failed
brief-standup-summary_failed = summary failed
brief-standup-script_failed = script failed
brief-standup-collection_failed = collection failed
brief-standup-skipped_for_budget = skipped for the budget

## The app's own.

brief-title = Brief
brief-finding = { $n ->
        [0] Nothing is waiting for you. The agents carry on by themselves.
        [one] { $n } item is waiting for you. Start with #{ $top }{ $unlocks ->
            [0] .
            [one] : it unblocks one task.
           *[other] : it unblocks { $unlocks } tasks.
        }
       *[other] { $n } items are waiting for you. Start with #{ $top }{ $unlocks ->
            [0] .
            [one] : it unblocks one task.
           *[other] : it unblocks { $unlocks } tasks.
        }
    }
brief-updated = Updated at { $when }
brief-to-daily = Do the dailies
brief-ready-empty = No tasks are ready.
brief-running-empty = No agents at work.
brief-dossiers = Project folders to fix
brief-offtracker = Off the tracker
brief-offtracker-more = … and { $n } more
brief-offtracker-note = Hints, not decisions: some may be wrong.
# That block's title in the app (#619). The command line keeps its own: brief-offtracker.
brief-forgotten = Possibly forgotten
brief-range = { $from }–{ $to } of { $total }
brief-more = Show more
brief-empty = No decisions are pending.
brief-empty-done = You've answered them all.
brief-empty-sessions = Only the items asking for a session with you remain.
brief-done = Done today
brief-done-choice = { $outcome ->
        [approve] approved
        [discard] discarded
        [discard_option] chose { $choice }, to discard the task
        [discard_words] answered in your words, to discard the task
        [defer] deferred
        [words] answered in your words
       *[option] chose { $choice }
    }
brief-done-writing = sending your answer to the tracker…
brief-done-written = your answer is on the tracker
brief-done-waiting = waiting
brief-done-partial = your answer is on the tracker, but the task's state may not have changed: check it there
brief-done-failed = the tracker didn't confirm your answer: check it there
brief-done-declined = not confirmed: nothing went to the tracker
brief-done-changed = the task changed meanwhile, so nothing went to the tracker: read it again
brief-done-deferred = back in the queue tomorrow
brief-stopped-link = See the console
brief-empty-title = The queue is empty
brief-empty-body = Agents at work: { $running }. Tasks ready: { $ready }. When a choice of yours is needed, it appears here with a recommendation.
brief-empty-console = Open the console
brief-empty-moviola = Open the moviola
queue-unlocks = unblocks { $n }
queue-chain = chain { $n }
dossier-unpushed = { $n ->
        [one] { $n } commit not pushed
       *[other] { $n } commits not pushed
    }
dossier-noremote = no remote
dossier-missing = folder missing

## The app's queue, its blocks and their states. What others wrote (titles, projects, reasons, folders) is
## shown next to these words, never inside them.

brief-error-lead = Couldn't read the brief:
brief-not-read = Not available.
brief-checking = Checking the project folders and what may have been forgotten…
brief-checking-failed = Couldn't check the project folders and what may have been forgotten:
queue-due = due { $day }
queue-overdue = overdue since { $day }
queue-unlocks-total = unblocks { $n } ({ $total } with Inbox and Proposals)
queue-cycle = in a cycle
brief-due-ignored = #{ $n }: the due date isn't a valid YYYY-MM-DD date, so it's ignored:
brief-controller = From the controller
brief-controller-round = Last run: { $when }.
brief-controller-stale = Last run: { $when }. It hasn't run since, so this may be out of date.
brief-controller-budget = { $rounds ->
        [one] The quota has been unknown for { $rounds } run: nothing starts on its own until it can be read.
       *[other] The quota has been unknown for { $rounds } runs: nothing starts on its own until it can be read.
    }
brief-controller-budget-since = Unknown since { $when }.
brief-controller-open = To open by hand today:
brief-controller-resume = Stopped, to resume by hand:
brief-controller-release = I won't resume it
brief-controller-release-what = { $others ->
        [no] From its next run the controller stops waiting for it and starts agents again.
       *[yes] From its next run the controller stops waiting for it, but starts nothing while another one is in this list.
    } The chat stays where it is and nothing is deleted. If you reopen it after that run and it stops at a new limit, it comes back here.
brief-controller-release-confirm = Confirm: I won't resume it
brief-controller-release-cancel = Cancel
brief-controller-release-failed = Nothing changed:
brief-controller-released = { $state ->
        [off] You said you won't resume it. The controller is off: once you turn it on again, it won't wait for it.
        [paused] You said you won't resume it. The controller is paused: once it starts again, it won't wait for it.
       *[on] You said you won't resume it: from its next run the controller won't wait for it.
    }
brief-controller-held-next = { $dated ->
        [no] The chat before it is still open: its closing file is missing.
       *[yes] The chat before it ({ $when }) is still open: its closing file is missing.
    } Close that one, then start today's yourself: it won't open on its own.
brief-controller-held-link = Start it from the settings
brief-why = Why
brief-how = How
brief-where = Where
brief-prompt = Prompt
brief-session-id = Session
brief-resumes = Can resume
dossier-not-repo = the folder is not the root of a git repository
dossier-no-upstream = the branch has no upstream
dossier-detached = HEAD is detached: no branch
dossier-git-failed = git did not answer
dossier-on-branch = on the branch

## A task's measure in the app's own words (#949): on the row what it unblocks, and on hover or with a press the rest of what
## the core measures. `$n` is the approved work that waits for the task, directly or through another; `$more` the tasks that
## wait and are not approved yet; `$after` the tasks after this one in the longest chain of tasks that wait one for another,
## which the strip draws (#932). The command line keeps its short words: queue-unlocks, queue-unlocks-total and queue-chain.

brief-unblocks = { $n ->
        [one] unblocks { $n } task
       *[other] unblocks { $n } tasks
    }
brief-unblocks-why = { $n ->
        [one] One approved task waits for this one.
       *[other] { $n } approved tasks wait for this one, directly or through another.
    }{ $more ->
        [0] {""}
        [one] {" "}One more task waits, and isn't counted because it isn't approved yet.
       *[other] {" "}{ $more } more tasks wait, and aren't counted because they aren't approved yet.
    } The small blocks beside “unblocks” draw the longest line of tasks that wait one after another, eight at most: the first, filled, is this task.
brief-unblocks-later = { $more ->
        [one] unblocks { $more } task not approved yet
       *[other] unblocks { $more } tasks not approved yet
    }
brief-unblocks-later-why = { $more ->
        [one] One task waits for this one, but it isn't approved yet.
       *[other] { $more } tasks wait for this one, but none of them is approved yet.
    } The small blocks beside “unblocks” draw the longest line of tasks that wait one after another, eight at most: the first, filled, is this task.
brief-cycle-why = This task and others wait for one another, so none of them can start. Remove one of the links between them on the tracker.

## What the checks behind «Off the tracker» could not look at (#932), one message a cause: what was skipped, and what may be
## missing from the list below. What the source said is shown under it, as text of others.

brief-unchecked-thresholds = Your limits for these checks couldn't be read, so the standard ones apply: more or fewer items than you expect may show up here. To go back to yours, correct the file you wrote them in (its name is below), then open the brief again.
brief-unchecked-checks = The tracker didn't answer, so none of these checks ran. Nothing is listed here, but that doesn't mean all is in order.
brief-unchecked-host = Orca, the app your agents work in, didn't answer, so one check was skipped. Jobs left open there for over a week, with no task on the tracker, may be missing from this list.
brief-unchecked-git = Git couldn't read the project folders, so some checks on them were skipped. What may be missing from this list: files that seem to hold a password, to-dos deleted from a project's notes, and agents' instructions that still need updating after a newer decision.
brief-unchecked-closed-tasks = The closed tasks couldn't be read, so one check was skipped. Work that the reports leave to do may be missing from this list.
brief-unchecked-tag = not fully checked
brief-unchecked-project = project
brief-unchecked-reason = technical reason:
brief-unchecked-reservations = The app couldn't read which tasks have an agent on them, so one check was skipped. Tasks in progress that have stalled may be missing from this list.
brief-unchecked-again = Checking again…
brief-unchecked-still = Checked again at { $when }: still incomplete.

## Why git did not read, when it is one the person can do something about (#954): what to do, under the sentence of the cause.
## The projects it holds for, `$n` of them, are named above it. What git said stays in the closed details.

brief-unchecked-git-program-missing = The reason: Git isn't on this computer, or the app can't find it. Install it from git-scm.com, then press Retry.
brief-unchecked-git-program-unconfirmed = The reason: the app won't start Git until you confirm it's the program you expect. You haven't yet, or Git has changed since then, for example with an update. Confirm it, then come back here.
brief-unchecked-git-programs = Open Settings › Programs
brief-unchecked-git-not-a-repo = { $n ->
        [one] The reason: this project's folder isn't a Git repository, so Git keeps no history of its files. If it used to be one, restore it from its online copy. If it never was, open a terminal in the folder and type “git init”: the files stay as they are. Then press Retry.
       *[other] The reason: these projects' folders aren't Git repositories, so Git keeps no history of their files. For each one: if it used to be a repository, restore it from its online copy; if it never was, open a terminal in the folder and type “git init”, and the files stay as they are. Then press Retry.
    }
brief-unchecked-git-remote-silent = { $n ->
        [one] The reason: this computer has only part of this project's history, and the app doesn't download the rest by itself. Open a terminal in the folder and type “git fetch --refetch --no-filter”: Git downloads what's missing from the online repository, and the files stay as they are. Then press Retry.
       *[other] The reason: this computer has only part of these projects' history, and the app doesn't download the rest by itself. For each one, open a terminal in its folder and type “git fetch --refetch --no-filter”: Git downloads what's missing from the online repository, and the files stay as they are. Then press Retry.
    }
brief-unchecked-details = Technical details

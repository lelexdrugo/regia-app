### The dailies: the story since last time, then one question at a time.

daily-title = Dailies
daily-since = { $n ->
        [one] Since last time, at { $when }: news on { $n } project.
       *[other] Since last time, at { $when }: news on { $n } projects.
    }
daily-start = { $n ->
        [one] Answer { $n } question
       *[other] Answer { $n } questions
    }
daily-only-story = Story only
daily-story = What happened
daily-story-empty = No news since last time.
daily-still = Idle:
daily-queue = Queue
daily-queue-empty = No questions for you today.
daily-closed = { $n ->
        [one] { $n } closed
       *[other] { $n } closed
    }
daily-reports = { $n ->
        [one] { $n } report
       *[other] { $n } reports
    }
daily-commits = { $n ->
        [one] { $n } commit
       *[other] { $n } commits
    }
report-gate = decision
report-failed = stopped
report-done = done
report-proposal = proposal
daily-per-project = By project
daily-warnings = Warnings
daily-warn-dossiers = { $n ->
        [one] { $n } dossier to fix.
       *[other] { $n } dossiers to fix.
    }
daily-warn-off = { $n ->
        [one] { $n } item off the tracker.
       *[other] { $n } items off the tracker.
    }
daily-questions = One question at a time
daily-progress = { $done } of { $total } answered
daily-position = Question { $i } of { $total }
daily-back-story = Back to the story
daily-finish = Finish here
daily-end-title = Dailies closed
daily-end-sub = Decided: { $n }. Still in the queue: { $left }.
daily-to-brief = Go to the brief
daily-end-applied = Applied
daily-end-none = No answer applied.
daily-end-left = In the queue for next time
daily-end-nothing = Nothing: you've emptied the queue.
daily-end-file = The record
daily-loading = Reading the story since last time…
daily-error-lead = The dailies could not be read:
daily-since-week = { $n ->
        [one] No dailies note yet: the story starts on { $date }, seven days ago. News on { $n } project.
       *[other] No dailies note yet: the story starts on { $date }, seven days ago. News on { $n } projects.
    }
daily-story-since = since { $when }
daily-changed = { $n ->
        [one] { $n } issue changed
       *[other] { $n } issues changed
    }
daily-decisions = { $n ->
        [one] { $n } decision recorded
       *[other] { $n } decisions recorded
    }
daily-in-brief = In brief:
daily-unread = Not read:
daily-unread-folder = its folder is not on this computer.
daily-about = What it's about:
daily-about-none = Neither the spec nor a report says more.
daily-discussed = to discuss
daily-last = That was the last question. The story and the closing are on the dailies' page.
daily-col-project = Project
daily-col-waiting = Waiting for you
daily-col-ready = Ready
daily-col-running = In progress
daily-close-title = Closing
daily-close = Close and write the note
daily-close-note = Closing writes the note { $name } in the dossier and commits it alone: nothing else is written. Its name is the minute the dailies opened, in UTC ({ $local } on this computer). The next story starts from it.
daily-close-home = No dossier is known on this computer, so the note has nowhere to go.
daily-close-wait = { $n ->
        [one] One decision is still in its seconds or being written. Closing waits for it, so the note says what was written.
       *[other] { $n } decisions are still in their seconds or being written. Closing waits for them, so the note says what was written.
    }
daily-closing = Writing the note…
daily-close-failed = The note was not written:
daily-read-again = Read the dailies again
daily-end-commit = Commit
daily-end-pushed = Written, committed alone and pushed. The next story starts from here.
daily-end-local = Written and committed alone. The push did not go: { $reason }
daily-end-noremote = Written and committed alone. The dossier has nowhere to push it.
daily-end-nothing-new = Written. Git found nothing new to commit.
daily-end-unavailable = Written, but not committed: { $reason }
daily-end-text = The note as written
daily-new = Open the next dailies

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
        [one] { $n } task closed
       *[other] { $n } tasks closed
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
daily-end-file = The note
daily-loading = Reading the story since last time…
daily-error-lead = The dailies could not be read:
daily-since-week = { $n ->
        [one] No dailies note yet: the story starts on { $date }, seven days ago. News on { $n } project.
       *[other] No dailies note yet: the story starts on { $date }, seven days ago. News on { $n } projects.
    }
daily-story-since = since { $when }
daily-changed = { $n ->
        [one] { $n } task changed
       *[other] { $n } tasks changed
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
daily-last = That was the last question. To close the dailies, go back to the story.
daily-col-project = Project
daily-col-waiting = Waiting for you
daily-col-ready = Ready
daily-col-running = In progress
daily-close-title = Close the dailies
daily-close = Close and save the note
daily-close-note = The button saves a note of these dailies, with your answers and what you left for next time: on this computer, and in the online copy of the notes' folder, if it has one. It changes no task and writes no other file. Next time, “What happened” starts from this note.
daily-close-file = In the folder of the notes, as the file { $name }: its name is the minute you opened the dailies, in UTC ({ $local } on this computer). If the folder has an online copy, Git first brings here what is newer there, then adds the note and sends the folder's history back.
daily-close-where = Where the note goes
daily-close-home = The note goes in your desk's folder, and the app can't find it on this computer. The desk is the app's place for ideas that aren't a project yet. If yours is on another computer, close the dailies there. If you don't have one, write “{ -product }: make my desk” to an agent in a chat, then come back here.
daily-close-home-first = The note goes in your desk's folder, and you don't have a desk yet. It's the app's place for ideas that aren't a project yet, and the app makes it with your first idea. Write one, then come back here to close the dailies.
daily-close-wait = { $n ->
        [one] One of your answers is still on its way to the tracker. You can close as soon as it gets there, so the note includes it.
       *[other] { $n } of your answers are still on their way to the tracker. You can close as soon as they get there, so the note includes them.
    }
daily-closing = Saving the note…
daily-close-failed = The note wasn't saved:
daily-read-again = Read the dailies again
daily-end-commit = Commit
daily-end-pushed = Saved on this computer and in the online copy. Next time, “What happened” starts from this note.
daily-end-local = Saved on this computer. It didn't reach the online copy: { $reason }
daily-end-noremote = Saved on this computer. The notes' folder isn't linked to an online copy, so there was nowhere to send it.
daily-end-nothing-new = Saved. Git found nothing new to record.
daily-end-unavailable = Saved, but Git didn't record it: { $reason }
daily-end-text = Read the note
daily-new = Open the next dailies

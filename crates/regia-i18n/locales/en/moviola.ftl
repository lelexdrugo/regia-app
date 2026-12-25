### The moviola: the projects' story on a timeline.

moviola-title = Moviola
moviola-sub = { $n ->
        [one] { $n } moment across { $p } projects, read only.
       *[other] { $n } moments across { $p } projects.
    }
moviola-sub-empty = No moments yet. The first appears at the end of the day.
moviola-readonly = Read only. Written by the chronicler every evening: last run { $when }
moviola-search-clear = Clear the search
moviola-filter-clear = Clear the filters
moviola-then = Then
moviola-search = Find a moment
moviola-search-placeholder = Find a moment: a word, a #number
moviola-filter-type = Filter by type
moviola-filter-all = All
moviola-moments = Moments
moviola-col-when = When
moviola-col-type = Type
moviola-col-what = What
moviola-col-project = Project
moviola-noresult = No moment matches. Try a single word.
moviola-empty-table = No moments yet.
moviola-detail = Selected moment
moviola-nothing-title = Pick a moment
moviola-nothing-body = Click a mark on the timeline, or a moment in a list, to see why it happened and its numbers.
moviola-why = Why
moviola-numbers = The numbers
moviola-health = Project status
moviola-round = Round
moviola-defects = Defects
moviola-defects-value = { $found } found, { $closed } closed at this date
moviola-from = Comes from
moviola-refs = References
moviola-copy = Copy for chat
moviola-copied = Package copied: paste it into a chat.
moviola-discuss = Discuss it in a session
moviola-playhead = Playhead
moviola-prev = Previous moment
moviola-next = Next moment
moviola-zoom-in = Zoom in
moviola-zoom-out = Zoom out
moviola-state-at = At this date: moments { $moments } · open gates { $gates } · at risk { $risk } · parallel workers { $workers }
moviola-package = { -product } · { $project } · node { $id } ({ $type }, { $when })
    I'm looking at: { $title }. { $why }
    References: { $refs }
    Question:
    Load the { -product } skill and read the references before answering.
type-milestone = Milestone
type-decision = Decision made
type-gate = Decision asked
type-exception = Problem
type-exploration = Exploration
type-return = Return
type-abandoned = Abandoned
health-healthy = on track
health-at-risk = at risk
health-waiting = waiting for you

## The moviola of #486: the projects (L0), then a project's lanes by direction, the playhead and the tape.

moviola-projects-sub = { $n ->
        [one] One project with a folder on this computer.
       *[other] { $n } projects with a folder on this computer.
    }
moviola-projects-empty = No project has a folder on this computer yet.
moviola-projects-note = Open a project to see its story: one row for each direction it took.
moviola-error-lead = Couldn't read the moviola:
moviola-project-none = no moments yet
moviola-project-counts = { $milestones ->
        [one] one moment
       *[other] { $milestones } moments
    } · { $directions ->
        [one] one direction
       *[other] { $directions } directions
    }
moviola-project-span = { $from } → { $to }
moviola-project-last = Last
moviola-back = All projects
moviola-timeline-sub = { $n ->
        [one] One moment
       *[other] { $n } moments
    } in { $lanes ->
        [one] one direction
       *[other] { $lanes } directions
    }, read only.
moviola-lanes-directions = Timeline, one row for each direction
moviola-stage = The project's timeline, one row for each direction: drag to move it, scroll to zoom, the arrow keys go from moment to moment.
moviola-stage-hint = Pick a moment: click a mark, or use the arrow keys.
moviola-fit = Show the whole story
moviola-lane-main = main
moviola-lane-active = active
moviola-lane-abandoned = abandoned
moviola-lane-rejoined = rejoined

## The frame of a moment (#487): its summary first, the why, what changed, how it got there, the references.

moviola-frame-close = Close the moment
moviola-in-brief = Summary
moviola-changed = What changed
moviola-open-decisions = Open decisions
moviola-risks = Risks
moviola-next-step = Next step
moviola-claims = Claims that changed
moviola-deviations = Deviations from the plan
moviola-deviation = { $plan } → { $deviation }: { $reason } ({ $impact })
moviola-none = nothing written
moviola-not-declared = not declared
moviola-opens-lane = Opens the direction “{ $lane }”. { $reason }
moviola-closes-lane = Closes the direction “{ $lane }” ({ $status }). { $reason }
moviola-process = Process
moviola-checks = Checks
moviola-found = Defects found
moviola-closed = Closed
moviola-work = How it got here
moviola-work-sub = Who worked on each task.
moviola-no-tasks = The moment names no task.
moviola-no-aggregate = No record of the work on this task: its process isn't declared.
moviola-task-head = #{ $task } · round { $round } · subagents { $subagents }
moviola-model-use = { $agent } · { $model } · effort { $effort } · { $sessions ->
        [one] one launch
       *[other] { $sessions } launches
    }
moviola-model-cited = { $agent } · { $model } · effort { $effort } · { $sessions ->
        [one] one session cited by the report, work done in session
       *[other] { $sessions } sessions cited by the report, work done in session
    }
moviola-no-session = No sessions recorded on this computer, so who worked isn't known.
moviola-check = check { $kind }: { $outcome }
moviola-check-model = check { $kind }: { $outcome } · { $model }
moviola-task-defects = defects found { $found } · closed { $closed }
moviola-task-closes = closes { $refs }
moviola-tokens = tokens: in { $input } · out { $output } · cache read { $read } · cache written { $written }
moviola-no-tokens = No token counts here: they come from the sessions recorded on this computer.
moviola-issues = Issues
moviola-commits = Commits
moviola-reports = Reports
moviola-not-here = not on this computer
moviola-tracker-project = Show the address of the GitHub board
moviola-notes-loading = Loading notes…
moviola-notes-failed = Couldn't read the notes:
moviola-notes-none = No notes for this moment.
moviola-link-note = Copy the address to open it in your browser:

## The search of a moment (#487): a word, a #number; Esc empties it, Enter opens the first found.

moviola-search-count = { $n ->
        [one] one moment of { $total }
       *[other] { $n } moments of { $total }
    }
moviola-results = Moments found
moviola-search-none = No moments match “{ $query }”. Each word must appear in a moment's title, type or direction, and each #number among the tasks it names.
moviola-search-none-task = No moment names task #{ $task }.

## «Copy for chat» in the frame (#487): five lines, pointers only, under 1,500 characters.

moviola-pack-head = { -product } · { $project } · node { $id } ({ $kind }, { $day })
moviola-pack-looking = I'm looking at: { $what }
moviola-pack-references = References: { $list }
moviola-pack-none = none
moviola-pack-more = … and { $n } more
moviola-pack-question = Question: <to complete>
moviola-pack-skill = Load the { -product } skill and read the references before answering.
moviola-pack-label = The package for the chat
moviola-pack-note = The text is selected: copy it and paste it into a chat.

## The moviola's part of the help on ? (#487): its keys and the signs of its stage, as the prototype's guide had them.

moviola-help-title = The moviola
moviola-keys-arrows = On the stage: the moment before or after
moviola-keys-lanes = On the stage: the nearest moment in the row above or below
moviola-keys-ends = On the stage: the first or the last moment
moviola-keys-zoom = On the stage: zoom in, zoom out, the whole story
moviola-keys-enter = In the search: open the first moment found
moviola-keys-escape = Clear the search; on the stage or in the frame, deselect the moment
moviola-word-kinds-term = The seven types
moviola-word-kinds = A filled circle is a milestone, a diamond a decision made, an amber square a decision that waits for you, a red triangle a problem, a dashed circle an exploration, an arrowhead a return to the main line, a cross a direction abandoned.
moviola-word-health-term = Project status
moviola-word-health = How the project was doing at that moment: on track, at risk, or waiting for you. The last two have a halo around the mark. It's about the whole project: the defects of the single moment are written beside its mark.
moviola-word-rings-term = Rings
moviola-word-rings = One ring per round of each task the moment names, above and below it; dashed when the task does not declare its round. Work in parallel makes the row wider.
moviola-word-badges-term = Beside the mark
moviola-word-badges = ✓ a check passed, ? a check did not conclude, 1/3 one defect closed of three found, ?/3 three defects found, and nobody declared how many were closed.
moviola-word-undeclared-term = Not declared
moviola-word-undeclared = A value nobody wrote: it never means zero. The frame says “not declared”. The stage draws nothing for it, but for the “?” of ?/3.
moviola-word-lanes-term = Directions
moviola-word-lanes = The roads the project took, one for each row of the timeline: the main line, and every other it tried. Along a row, a solid line is a direction nobody closed, a dashed one was abandoned, a dotted one came back into the main line. The faint curves between two rows show where a direction left and where it came back.
moviola-word-playhead-term = Playhead
moviola-word-playhead = The amber line with its date and time: the point of the story you are at. “At this point of the story”, under the timeline, says how the project stood then. Drag it across the rows or along the dates below them, or use the slider.
moviola-word-joint-term = Joint
moviola-word-joint = ✂ on the tape: days with no moment, cut out as in an edit.

## The overview of a project (#598): the filters, the time window, the state at the playhead, the directions.

moviola-filters = Filters
moviola-filter-mode = How finely to filter
moviola-filter-basic = Basic
moviola-filter-advanced = Advanced
moviola-filter-who = Who worked
moviola-filter-who-any = Anyone
moviola-filter-who-use = { $agent } · { $model }
moviola-filter-who-cited = { $agent } · { $model } (in session)
moviola-filter-lane = Direction
moviola-filter-lane-any = Every direction
moviola-filter-lane-option = { $lane } · { $status }
moviola-filter-health-any = Any status
moviola-filter-declared = With checks or defects declared
moviola-filter-hidden = The filters hide every moment the search finds.
moviola-window = Time window
moviola-window-range = { $from } → { $to }
moviola-window-whole = The whole story, { $from } → { $to }
moviola-window-hint = Drag on the strip for a window of time, its ends to widen it, its middle to move it; a double click shows the whole story.
moviola-at = At this point of the story
moviola-at-counts = { $before ->
        [one] one moment
       *[other] { $before } moments
    } so far · { $after } after
moviola-at-then = at that moment
moviola-at-none = No moment yet
moviola-at-last = Last moment
moviola-at-open = Open directions
moviola-at-open-hint = A direction closes at its first abandonment or return.
moviola-at-open-none = none
moviola-at-undeclared = Directions with no declared state
moviola-at-decisions = Open decisions at that moment
moviola-at-decisions-count = { $n ->
        [one] { $first }
       *[other] { $n } · the first: { $first }
    }
moviola-at-decisions-none = none in the notes
moviola-at-decisions-reading = loading the notes…
moviola-at-decisions-failed = couldn't read the notes
moviola-directions = Directions
moviola-direction-main-title = Main line
moviola-direction-main = The project's line: the other directions leave it and come back to it.
moviola-direction-count = { $n ->
        [one] one moment
       *[other] { $n } moments
    }
moviola-direction-opened = Opened by
moviola-direction-abandoned = Abandoned with
moviola-direction-rejoined = Rejoined with
moviola-direction-no-reason = No reason recorded.
moviola-direction-no-record = This direction is known only from its moments.
moviola-direction-empty = No moment in this direction yet.
moviola-groups = { $moments ->
        [one] One moment in view, drawn as a group: zoom in to see it with its rings.
       *[other] { $moments } moments in view, drawn in { $groups ->
            [one] one group
           *[other] { $groups } groups
        } by direction: zoom in to see each one with its rings.
    }
moviola-list-group = Group { $position } of { $total }
moviola-list-moments = { $n ->
        [one] one moment
       *[other] { $n } moments
    }
moviola-list-span = { $from } to { $to }
moviola-list-kind = { $kind }: { $n }
moviola-list-at-risk = { $n ->
        [one] one at risk
       *[other] { $n } at risk
    }
moviola-list-waiting = { $n ->
        [one] one waiting for you
       *[other] { $n } waiting for you
    }
moviola-list-level-groups = Zoomed out: the moments are drawn in groups by direction, and the list goes group by group.
moviola-list-level-detail = Zoomed in: each moment is drawn, and the list goes from moment to moment in time.
moviola-keys-pages = On the stage: ten moments back or on; zoomed out, the group before or after
moviola-text-title = The story as text
moviola-text-loading = Reading the story…
moviola-text-failed = Couldn't read the story:

## The card of the moment under the pointer (#618), and what its signs mean, which the list and the status line say too.

moviola-card-direction = Direction
moviola-card-open = Click to open it
moviola-direction-undeclared = state not declared
moviola-sign-passed = a check passed
moviola-sign-unfinished = a check did not conclude
moviola-sign-found = { $found ->
        [one] 1 defect found; nobody declared whether it was closed
       *[other] { $found } defects found; nobody declared how many were closed
    }
moviola-sign-closed = { $closed ->
        [one] 1 defect closed
       *[other] { $closed } defects closed
    } of { $found } found
moviola-list-direction = direction “{ $name }”, { $state }
moviola-list-health = project status: { $health }

## The legend under the stage (#619): the signs beside the moments, each with an example from the story. One line: the
## card, the list and the help say them in full.

moviola-legend-closed = { $closed ->
        [one] 1 defect closed of { $found }
       *[other] { $closed } defects closed of { $found }
    }
moviola-legend-found = { $found ->
        [one] 1 defect, not known if closed
       *[other] { $found } defects, not known how many closed
    }
moviola-legend-passed = check passed
moviola-legend-unfinished = check did not conclude

## `moviola consolidate` (#491): what it says on stderr, with exit 1. Its JSON on stdout is the contract. A message
## takes one variable at most: the code adds the reader's reason after ": ".

moviola-error = error: { $reason }
moviola-unknown-project = unknown project or with no folder: { $project }
moviola-registry-unreadable = the projects' registry does not read ({ $file })
moviola-registry-not-a-list = the projects' registry must be a list
moviola-registry-tracker = the projects' registry could not be read: { $reason }
moviola-store-temporary = the store cannot be in { $folder }: Storage Sense empties it
moviola-store-no-folder = no folder for the activity store: set { $variable }

## `moviola due`, `moviola collect` and `moviola record` (#492): why `due` says what it says, in its JSON, and what
## they say on stderr, with exit 1. A message takes one variable at most: the code composes the prototype's sentences,
## joining the pieces with ": ", " " or "; ".

moviola-due-manual = asked by hand
moviola-due-failed = failed report of #{ $task }
moviola-due-defects = defects found in #{ $task }
moviola-due-stall = stall: #{ $issue } in progress with no update for
moviola-due-stall-hours = { $hours } h
moviola-due-rounds = is at round { $round }
moviola-due-cap = cap { $cap }
moviola-due-daily-cap = daily cap: a snapshot was already recorded today ({ $id })
moviola-due-no-change = no change since the last milestone
moviola-due-end-of-phase = end of a phase: the parent issue closed, { $issues }
moviola-due-changes-since-last = changes since the last milestone
moviola-due-changes-since-start = changes since the start (no milestone)
moviola-due-issues = issues { $n }
moviola-due-reports = reports { $n }
moviola-due-commits = commits { $n }
moviola-since-invalid = --since «{ $since }» is neither a milestone of this project nor a date (YYYY-MM-DD or ISO)
moviola-issues-unreadable = the issues' list does not read ({ $file })
moviola-issues-not-a-list = the issues' list must be a list
moviola-issues-not-objects = every entry of the issues' list must be an object
moviola-issues-tracker = the issues could not be read from the tracker: { $reason }
moviola-not-a-whole-number = not a whole number: { $value }
moviola-record-unreadable = cannot read { $file }
moviola-record-not-json = invalid JSON ({ $reason })
moviola-invalid-record = invalid record:
moviola-problem-not-an-object = must be an object
moviola-problem-produced = the moviola makes it, the chronicler does not give it
moviola-problem-unknown = a field unknown to the schema v0
moviola-problem-missing = a required field is missing
moviola-problem-numeric = a number given by the chronicler; the moviola makes the numbers
moviola-problem-url = holds a URL; the moviola makes the links (name rif.issue, rif.commit, rif.report)
moviola-problem-too-long = text too long ({ $length } characters)
moviola-problem-not-a-string = must be a string
moviola-problem-empty = cannot be empty
moviola-problem-not-a-list-of-strings = must be a list of strings
moviola-problem-not-a-non-empty-string = must be a string that is not empty
moviola-problem-not-a-list-of-objects = must be a list of objects
moviola-problem-issue-numbers = must be a list of issue numbers (positive whole numbers)
moviola-problem-duplicate-numbers = numbers given twice
moviola-problem-commit-hashes = must be a list of lowercase hexadecimal hashes (7–40 characters)
moviola-problem-no-commit = { $hash } is not in the project's repo
moviola-problem-report-paths = must be a list of paths
moviola-problem-report-outside = «{ $report }» must be in .regia/report/ and be a .md
moviola-problem-no-report = { $report } does not exist
moviola-problem-one-of = must be one of { $words }
moviola-problem-string-or-null = must be a string or null
moviola-problem-slug = a lowercase slug (a-z, 0-9, hyphen, at most 64) other than «principale»
moviola-problem-direction-exists = the direction «{ $direction }» exists already
moviola-problem-parent-ids = must be a list of milestones' ids
moviola-problem-no-parent = the milestone { $id } is not in this project
moviola-problem-duplicate-ids = ids given twice
moviola-problem-no-parents = empty, but the project has milestones already (only the first has no parents)
moviola-problem-direction-mismatch = with apre_direzione, must be the id of the direction it opens
moviola-problem-no-direction = «{ $direction }» does not exist (use «principale», a recorded direction or apre_direzione)
moviola-problem-not-a-milestone = must be the id of a milestone that exists
moviola-problem-reason-required = required when the direction is abandoned or rejoined
moviola-problem-immutable = does not change on a direction that exists (only the status and the reason change)
moviola-problem-not-an-instant = --ts «{ $ts }» is not an ISO 8601 instant
moviola-undo-not-found = milestone { $id } not found in
moviola-undo-parent = is the parent of { $children }: undo those first
moviola-undo-direction-opened = the direction «{ $direction }» opened by
moviola-undo-direction-used = is used by { $users }

## `moviola export`: a project's story as a Markdown document, the prototype's words (`esporta.py`) in English.
## Each message is a line of the document or a piece of one; the core writes the structure (`####`, the nested lists).
moviola-export-title = # Story of the project { $project }
moviola-export-lead = Export of the moviola's store (`.regia/moviola/`): { $shown } milestones of { $total }, { $directions } directions recorded. Generated deterministically, without a model.
moviola-export-filters = Filters: { $filters }.
moviola-export-filter-from = from { $date }
moviola-export-filter-to = to { $date }
moviola-export-filter-direction = direction `{ $direction }`
moviola-export-how = How to read it: the milestones are the moments the chronicler chose, not every fact. Paths are relative to the dossier's folder; what is missing on this machine is marked “{ $absent }”. The labels M01, M02… number the whole story and stay the same with the filters. The parents say which milestone one descends from: several parents are a rejoin, a parent in another direction is a branch.
moviola-export-index = ## Timeline
moviola-export-index-empty = No milestone in the period or the direction asked for.
moviola-export-direction = ## Direction: { $title } (`{ $id }`)
moviola-export-main = Main line
moviola-export-implicit = The line the others start from: it has no record in `direzioni.jsonl`.
moviola-export-status = - **Status:** { $status }
moviola-export-opened-by = - **Opened by:** { $label } “{ $title }”, { $ts }
moviola-export-opened-by-missing = - **Opened by:** `{ $id }` (not in the store)
moviola-export-reason = - **Reason:** { $reason }
moviola-export-no-milestone = No milestone.
moviola-export-when = - **When:** { $ts } (UTC)
moviola-export-in-brief = - **In brief:** { $text }
moviola-export-kind = - **Kind:** { $kind } · **health:** { $health } · **direction:** `{ $direction }` · **id:** `{ $id }`
moviola-export-parent = { $label } “{ $title }”
moviola-export-parent-elsewhere = { $label } “{ $title }” (direction `{ $direction }`)
moviola-export-parent-missing = `{ $id }` (not in the store)
moviola-export-parents = - **Parents:** { $list }
moviola-export-parents-rejoin = - **Parents:** { $list } — rejoin
moviola-export-parents-branch = - **Parents:** { $list } — branch
moviola-export-no-parents = - **Parents:** none (the start of the story)
moviola-export-process = - **Process:** { $parts }
moviola-export-round = round { $round }
moviola-export-checks = checks: { $list }
moviola-export-defects = defects found { $found }
moviola-export-defects-closed = defects found { $found }, closed { $closed }
moviola-export-issues = - **Issues:** { $list }
moviola-export-commits = - **Commits:** { $list }
moviola-export-reports = - **Reports:**
moviola-export-snapshot = - **Snapshot:** { $path }
moviola-export-decisions = - **Decisions of that period** (pointers, not copied):
moviola-export-decision-one = `{ $file }`, line { $lines } (1 entry, { $when })
moviola-export-decision-many = `{ $file }`, lines { $lines } ({ $n } entries, { $when })
moviola-export-dates = { $first } … { $last }
moviola-export-decisions-after = ## Decisions after the last milestone
## The words of the closed lists in the document.
moviola-export-kind-milestone = milestone
moviola-export-kind-decision = decision
moviola-export-kind-gate = gate
moviola-export-kind-exception = exception
moviola-export-kind-exploration = exploration
moviola-export-kind-rejoin = rejoin
moviola-export-kind-abandonment = abandonment
moviola-export-health-healthy = healthy
moviola-export-health-at-risk = at risk
moviola-export-health-waiting-on-owner = waiting on the owner
moviola-export-status-active = active
moviola-export-status-abandoned = abandoned
moviola-export-status-rejoined = rejoined
## A reference that is not a path: the resolver's five forms.
moviola-export-not-a-path-link = not a path (link)
moviola-export-not-a-path-command = not a path (command)
moviola-export-not-a-path-location = not a path (location on a machine)
moviola-export-not-a-path-name-placeholder = not a path (<name> placeholder)
moviola-export-not-a-path-placeholder = not a path (unknown placeholder)
moviola-export-empty = no milestone and no direction in { $folder }
moviola-export-unknown-direction = unknown direction: { $direction } (known: { $known })
moviola-export-not-a-date = “{ $value }” is neither a date (YYYY-MM-DD) nor an ISO 8601 instant
moviola-export-no-folder = folder of the project { $project } not found: { $folder }

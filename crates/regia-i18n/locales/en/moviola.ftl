### The moviola: the projects' story on a timeline.

moviola-title = Moviola
moviola-sub = { $n ->
        [one] { $n } moment across { $p } projects, read only.
       *[other] { $n } moments across { $p } projects.
    }
moviola-sub-empty = No moments yet: the chronicler writes the first at the end of the day.
moviola-readonly = Read only. Written by the chronicler every evening: last run { $when }
moviola-lanes-note = The wider the lane, the more workers ran together that day. The dot beside a mark: open defects (red) or all closed (green).
moviola-search-clear = Clear the search
moviola-filter-clear = Clear the filters
moviola-then = Then
moviola-lanes-label = Project lanes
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
moviola-nothing-body = Click a mark on the lanes or a row of the list: here you read the why first, then the numbers.
moviola-why = Why
moviola-numbers = The numbers
moviola-health = Health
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
type-exception = Exception
type-exploration = Exploration
type-return = Return
type-abandoned = Abandoned
health-healthy = healthy
health-at-risk = at risk
health-waiting = waiting for you

## The moviola of #486: the projects (L0), then a project's lanes by direction, the playhead and the tape.

moviola-projects-sub = { $n ->
        [one] One project with a folder on this machine.
       *[other] { $n } projects with a folder on this machine.
    }
moviola-projects-empty = No project has a folder on this machine yet.
moviola-projects-note = Open a project to see its story: one lane for each direction it took.
moviola-error-lead = The moviola could not be read:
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
    } on { $lanes ->
        [one] one lane
       *[other] { $lanes } lanes
    }, read only.
moviola-lanes-directions = Lanes by direction
moviola-stage = The project's lanes: drag to move them, scroll to zoom, the arrow keys go from moment to moment.
moviola-stage-hint = Pick a moment: click a mark, or use the arrow keys.
moviola-fit = Show the whole story
moviola-lane-main = main
moviola-lane-active = active
moviola-lane-abandoned = abandoned
moviola-lane-rejoined = rejoined

## The frame of a moment (#487): its summary first, the why, what changed, how it got there, the references.

moviola-frame-close = Close the moment
moviola-in-brief = In brief
moviola-changed = What changed
moviola-open-decisions = Open decisions
moviola-risks = Risks
moviola-next-step = Next step
moviola-claims = Claims that changed
moviola-deviations = Deviations from the plan
moviola-deviation = { $plan } → { $deviation }: { $reason } ({ $impact })
moviola-none = nothing written
moviola-not-declared = not declared
moviola-opens-lane = Opens the lane «{ $lane }». { $reason }
moviola-closes-lane = Closes the lane «{ $lane }» ({ $status }). { $reason }
moviola-process = Process
moviola-checks = Checks
moviola-found = Defects found
moviola-closed = Closed
moviola-work = How it got here
moviola-work-sub = Who worked, by task, from the moviola's aggregates.
moviola-no-tasks = The moment names no task.
moviola-no-aggregate = No aggregate for this task: its process is not declared.
moviola-task-head = #{ $task } · round { $round } · subagents { $subagents }
moviola-model-use = { $agent } · { $model } · effort { $effort } · { $sessions ->
        [one] one dispatch
       *[other] { $sessions } dispatches
    }
moviola-model-cited = { $agent } · { $model } · effort { $effort } · { $sessions ->
        [one] one session cited by the report, work done in session
       *[other] { $sessions } sessions cited by the report, work done in session
    }
moviola-no-session = No session recorded here: who worked is not known on this machine.
moviola-check = check { $kind }: { $outcome }
moviola-check-model = check { $kind }: { $outcome } · { $model }
moviola-task-defects = defects found { $found } · closed { $closed }
moviola-task-closes = closes { $refs }
moviola-tokens = tokens: in { $input } · out { $output } · cache read { $read } · cache written { $written }
moviola-no-tokens = Tokens not recorded here: they come from the sessions this machine reads.
moviola-issues = Issues
moviola-commits = Commits
moviola-reports = Reports
moviola-not-here = not on this machine
moviola-tracker-project = The tracker's Project
moviola-notes-loading = Reading the moment's notes…
moviola-notes-failed = The moment's notes could not be read:
moviola-notes-none = The chronicler wrote no notes for this moment.
moviola-link-note = This version does not open the browser yet. The address:

## The search of a moment (#487): a word, a #number; Esc empties it, Enter opens the first found.

moviola-search-count = { $n ->
        [one] one moment of { $total }
       *[other] { $n } moments of { $total }
    }
moviola-results = Moments found
moviola-search-none = No moment matches «{ $query }». The search wants each word in a moment's title, kind or lane, and each #number among the tasks it names.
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
moviola-pack-note = The package is selected: copy it and paste it into a chat. The app does not write to the clipboard yet.

## The moviola's part of the help on ? (#487): its keys and the signs of its stage, as the prototype's guide had them.

moviola-help-title = The moviola
moviola-keys-arrows = On the stage: the moment before or after
moviola-keys-lanes = On the stage: the nearest moment in the lane above or below
moviola-keys-ends = On the stage: the first or the last moment
moviola-keys-zoom = On the stage: zoom in, zoom out, the whole story
moviola-keys-enter = In the search: open the first moment found
moviola-keys-escape = Empty the search; on the stage or in the frame, let the moment go
moviola-word-kinds-term = The seven kinds
moviola-word-kinds = A filled circle is a milestone, a diamond a decision made, an amber square a decision that waits for you, a red triangle an exception, a dashed circle an exploration, an arrowhead a return to the main lane, a cross a road abandoned.
moviola-word-health-term = Health
moviola-word-health = A halo around a moment at risk, or one that waits for you. A healthy moment has none: the colour signals, it does not decorate.
moviola-word-rings-term = Rings
moviola-word-rings = One ring per round of each task the moment names, above and below it; dashed when the task does not declare its round. Work in parallel makes the lane wider.
moviola-word-badges-term = Badges
moviola-word-badges = ✓ a check passed, ? a check did not conclude, D3 three defects found, 1/3 one of three closed.
moviola-word-undeclared-term = Not declared
moviola-word-undeclared = A value nobody wrote. The stage draws nothing for it, the frame says «not declared»: it never means zero.
moviola-word-lanes-term = Lanes
moviola-word-lanes = One for each direction the project took. A solid line is still open, a dashed one was abandoned, a dotted one came back into the main lane.
moviola-word-playhead-term = Playhead
moviola-word-playhead = The amber line with its time: the date you are reading. Drag it on the stage or on the tape.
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
moviola-filter-lane = Lane
moviola-filter-lane-any = Every lane
moviola-filter-lane-option = { $lane } · { $status }
moviola-filter-health-any = Any health
moviola-filter-declared = With checks or defects declared
moviola-filter-hidden = The filters hide every moment the search finds.
moviola-window = Time window
moviola-window-range = { $from } → { $to }
moviola-window-whole = The whole story, { $from } → { $to }
moviola-window-hint = Drag on the strip for a window of time, its ends to widen it, its middle to move it; a double click shows the whole story.
moviola-at = At the playhead
moviola-at-counts = { $before } before · { $after } after
moviola-at-none = No moment yet
moviola-at-last = Last moment
moviola-at-open = Open directions
moviola-at-open-hint = Derived: a direction closes at the first abandonment or return with a parent in its lane.
moviola-at-open-none = none
moviola-at-decisions = Open decisions in its notes
moviola-at-decisions-count = { $n ->
        [one] { $first }
       *[other] { $n } · the first: { $first }
    }
moviola-at-decisions-none = none in its notes
moviola-at-decisions-reading = reading its notes…
moviola-at-decisions-failed = its notes could not be read
moviola-directions = Directions
moviola-direction-main-title = Main line
moviola-direction-main = The project's line: the other lanes leave it and come back to it.
moviola-direction-count = { $n ->
        [one] one moment
       *[other] { $n } moments
    }
moviola-direction-opened = Opened by
moviola-direction-abandoned = Abandoned with
moviola-direction-rejoined = Rejoined with
moviola-direction-no-reason = No reason recorded.
moviola-direction-no-record = No record names this lane: only its moments do.
moviola-direction-empty = No moment on this lane yet.
moviola-groups = { $moments ->
        [one] One moment in view, drawn as a group: zoom in to see it with its rings.
       *[other] { $moments } moments in view, drawn in { $groups ->
            [one] one group
           *[other] { $groups } groups
        } by lane: zoom in to see each one with its rings.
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
moviola-list-level-groups = Zoomed out: the moments are drawn in groups by lane, and the list goes group by group.
moviola-list-level-detail = Zoomed in: each moment is drawn, and the list goes from moment to moment in time.
moviola-keys-pages = On the stage: ten moments back or on; zoomed out, the group before or after
moviola-text-title = The story as text
moviola-text-lead = { $n ->
        [one] One moment
       *[other] { $n } moments
    } on { $lanes ->
        [one] one lane
       *[other] { $lanes } lanes
    }: first in time order, then direction by direction. The story the stage draws, to read line by line.
moviola-text-index = In time order
moviola-text-direction = Direction:
moviola-text-state = State
moviola-text-reason = Why
moviola-text-label = M{ $n }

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

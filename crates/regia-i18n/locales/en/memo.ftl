### A decision's memo, and a Proposal's two buttons.

memo-options = Options
memo-recommended = recommended
memo-other = Other: I'll write the answer
memo-other-placeholder = Your answer, as it will go in the comment
memo-confirm = Decide: { $choice }
memo-confirm-none = Choose an option
memo-confirm-change = Change to: { $choice }
memo-confirm-same = Already decided: { $choice }
memo-already = You already decided { $choice }. If you change it, I write a new comment that replaces the first.
memo-deferred = You deferred it: it is back in the queue tomorrow. You can decide now too.
memo-proof-open = Open the file
memo-will-write = What it will write
memo-will-comment = A comment signed for you, as it will be written:
memo-will-comment-again = A new comment signed for you, as it will be written:
memo-will-restart = the task restarts with this choice (state { $state })
memo-will-close = the task closes (state { $state })
memo-will-nothing = Nothing, until you choose.
memo-waiting = arrived { $when }
memo-irreversible = Irreversible: it goes outside. No option is preselected and silence doesn't decide.
memo-context = What this is about
memo-fact = Done so far
memo-gaps = What only you know
memo-criterion = Criterion
memo-advice = Recommendation
memo-advice-none = No recommendation: the choice is yours.
memo-why-toggle = Add your reason (optional)
memo-why-placeholder = It goes in the comment and helps the agent that goes on with the work
memo-proofs = Evidence
memo-silence-label = If you don't answer:
memo-silence-hold = I stay put.
memo-defer = Defer
memo-discuss = Let's discuss
proposal-approve = Approve
proposal-discard = Discard
session-road-A = Open the session with me, in a chat
session-road-B = Answer the first three gaps here

## «Copy for chat» (#477): the pack's first line, with the task as the core writes it: project · #N (state, day).
memo-pack-head = { -product } · { $task }

## The native confirmation of an irreversible decision (#477, threat model §3.8): the core writes it from the task it read
## again, never from what the webview sent. { $body } is the comment as it will be written; { $status } a state's name.
decide-confirm-title = An irreversible decision
decide-confirm-comment = It writes the signed comment: { $body }
decide-confirm-status = Then the state: { $status }
decide-confirm-no-status = The state stays as it is.
decide-confirm-question = The spec says this cannot be undone. Go ahead?

## The memo's pane in the app (#477): its link back, its states, and what a choice writes when the core writes nothing.
memo-back = Back to the brief
memo-loading = Reading the task…
memo-error = The task wasn't read:
memo-none = No memo in the comments: the question may be in the task's text, below. Answer in your own words.
memo-none-bare = No memo in the comments: answer in your own words.
memo-question-many = This memo asks several questions: answer them in your own words.
memo-confirm-words = Decide with your words
memo-will-chat = Nothing here: the session opens in a chat.
memo-will-status-same = The state stays as it is.
memo-blocks = What it unblocks
memo-copy = Copy for chat
memo-copy-failed = Not copied: the system's clipboard did not answer.
memo-next = Next
memo-discuss-copy = Let's discuss it: copy for a chat
memo-discussed = Copied for a chat. It stays in the queue.

## A memo with several questions, and what it asks beyond its options (#969). { $numbers } are the questions still without an
## answer, by the number the memo gives them; { $number } the number of the first point that is no question here.
memo-confirm-missing = { $count ->
        [one] Answer question { $numbers }
       *[other] Answer questions { $numbers }
    }
memo-whole = Read the whole memo
memo-points = This memo has other numbered points: read them before you confirm.
memo-points-answer = Answer to the other points (optional)
memo-points-placeholder = Start with the point's number, for example «{ $number }: …»
memo-too-long = The answer is too long: shorten it to confirm.

## A Proposal's own words (#949): its work has not started, so nothing restarts; and what a Decision's memo calls done so
## far is, in a Proposal, the plan and what it costs.

proposal-will = What your answer does
proposal-will-start = the work can start (state { $state })
proposal-will-close = nothing starts, and the task closes (state { $state })
proposal-fact = What it involves

## The task's own text, and the answers it takes (#972). { $button } is the name of the button that discards, as it stands on
## the screen; after memo-will-discard comes the line itself, as the core writes it.

task-text = The task's text on GitHub
task-text-none = This task has no text on GitHub.
memo-not-to-do = If your choice is not to do the work, use "{ $button }".
memo-discard = Decide { $choice } and discard the task
memo-discard-words = Decide with your words and discard the task
memo-discard-none = Decide and discard the task
memo-will-discard = the task closes (state { $state }), and the comment also ends with:
proposal-answer = Answer in your own words
proposal-answer-label = If the text asks you something, answer here
proposal-answer-placeholder = For example «B», or «1: A; 2: B»
proposal-will-answer = a comment signed for you, then the work can start (state { $state })
proposal-will-close-alone = without that comment: nothing starts, and the task closes (state { $state })
proposal-unsent = "Approve" and "Discard" wouldn't send what you wrote: empty the field to use them.
proposal-unsent-discard = "Discard" wouldn't send what you wrote: empty the field to use it.
proposal-session = This proposal asks for a session with you: it opens in a chat, not here.

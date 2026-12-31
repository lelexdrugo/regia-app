### The guided setup and the tracker's plan.

## The guided setup (#483): six steps, before the control room. Written for someone who has never seen the app.

setup-steps = Setup steps
setup-leave = Leave the setup for now
setup-leave-help = You can open it again from Settings.
setup-step-welcome = Language
setup-step-tools = Tools
setup-step-github = GitHub
setup-step-tracker = Tracker
setup-step-services = Agent services
setup-step-finish = Finish
setup-back = Back
setup-next = Continue
setup-begin = Start
setup-retry = Read again
setup-reading = Reading this computer and your GitHub account…
setup-read-done = Reading finished. The step shows what it found.
setup-running = Waiting for your answer in the system's window, then writing…
setup-read-failed = The setup could not read what it needs.
setup-welcome-title = Let's set up { -product }
setup-welcome-lead = This is where you decide what agents do on your projects and review how they got there. First, a few checks on this computer.
setup-language = App language
setup-density-question = How often will you use the app?
setup-density-often = Several times a day: compact, more on each screen
setup-density-sometimes = Now and then: comfortable, more space around things
setup-density-help = You can change it later in Settings.
setup-promise-time = About 3 minutes.
setup-promise-nowrite = Nothing is written on GitHub or in the agents' files before you have seen the list and said yes. Your choices on these screens, like the language, are saved at once.
setup-promise-secrets = The usage probes read the access tokens of Claude Code, for every account in use on this computer (the default folder, the one CLAUDE_CONFIG_DIR names and Orca's profiles), and the one of Codex. They send them only to their own endpoints, to read the quota. They never renew them and never write them anywhere. They run only if you allow them.
setup-tools-title = What's on this computer
setup-tools-lead = These are the programs the app starts for you. gh is needed; the others are optional.
setup-tools-lead-missing = gh, the program that talks to GitHub, is missing. Install it, then check again.
setup-tools-gh-where = Install gh from cli.github.com, then check again. The others stay as they are.
setup-tools-gh-open = Open cli.github.com
setup-tools-recheck = Check again
setup-tools-blocked = gh is needed to continue.
setup-tools-codex = If you use Codex, version 0.180.0 or later is advised. An older one works, but each agent it runs starts twice.
setup-github-title = Your GitHub account
setup-github-lead = The tracker lives on GitHub. The app reaches it through gh, signed in with your account: the app never sees your password or your token.
setup-github-done = gh is signed in. The token stays with gh.
setup-github-account = Account
setup-github-run-login = gh is not signed in. Run this in a terminal, then check again:
setup-github-run-refresh = Your token lacks a permission the setup needs. Run this in a terminal, then check again:
setup-github-terminal = The command opens your browser to sign in. The app does not run it for you.
setup-github-recheck = Check again
setup-github-blocked = Sign in with gh to continue.
setup-cli-lead = The guided setup stops here, and writes nothing. Do this step with the command line:
setup-cli-title = the title of the Project on GitHub
setup-tracker-title = The tracker on GitHub
setup-tracker-for = The tracker:
setup-tracker-lead = { $n ->
        [one] One thing is missing. Here it is, before anything is written.
       *[other] { $n } things are missing. Here they are, before anything is written.
    }
setup-tracker-private = { " " }The repo starts private.
setup-tracker-lead-config = The tracker { $repo } already has everything. Only the configuration on this computer is still to write.
setup-tracker-lead-existing = The tracker { $repo } already has everything. Nothing to write.
setup-tracker-lead-unchecked = The tracker is read once gh is signed in.
setup-tracker-lead-cli = This tracker needs a step the guided setup does not take.
setup-tracker-lead-blocked = Something on the list stops the setup. It writes nothing until it is settled.
setup-tracker-where = Where it will write
setup-place-tracker = On GitHub, in { $repo }: { $n ->
        [one] one write
       *[other] { $n } writes
    }
setup-place-folder = On this computer, a copy of the skill the agents read, in
setup-place-file = On this computer, the file
setup-tracker-apply = { $n ->
        [one] Create { $n } thing and install the skill
       *[other] Create { $n } things and install the skill
    }
setup-tracker-apply-local = Install the skill and write the configuration
setup-tracker-apply-config = Write the configuration on this computer
setup-tracker-confirm-note = The system asks you to confirm before anything is written.
setup-tracker-applied = Written. The plan, read again, finds nothing missing.
setup-tracker-fix = Settle what the list says, then check again.
setup-desk-label = Your desk's name
setup-desk-help = The desk is the app's place for ideas that aren't a project yet. The agents know it by this name. Lowercase letters, digits and dashes only.
setup-desk-suggested = desk
setup-desk-pending = Leave the field, or press Enter, to read the list again with this name.
setup-desk-invalid = The desk's name has lowercase letters, digits and dashes only, does not start with a dash, and has at most { $max } characters.
setup-desk-unusable = The skill on this computer names your desk «{ $desk }», and a desk can't have that name. The app changes nothing by itself: write another name here, and the list says what to install.
plan-scope-environment = Environment
plan-scope-tracker = Tracker
plan-scope-local = On this computer
plan-scope-manual = By hand
plan-outcome-present = present
plan-outcome-missing = missing
plan-outcome-different = different
plan-outcome-error = error
plan-action-create = to create
plan-action-update = to update
plan-action-manual = by hand
plan-action-install = to install
setup-services-title = Which agents you work with
setup-services-lead = The principal is the agent the orchestrator starts. You can change it any time in Settings.
setup-probes-question = Can the app read the agents' quota?
setup-probes-why = With the usage probes, the app shows how much of each agent's quota is left, and does not start work when it is running out.
setup-probes-no = If you say no, no probe runs and no token is read. The quota then shows as not measured.
setup-probes-grant = Yes, allow the probes
setup-probes-refuse = No, not now
setup-probes-granted = Your answer: the probes are allowed.
setup-probes-refused = Your answer: the probes are not allowed.
setup-probes-blocked = Answer the question about the probes to continue.
setup-controller-title = The controller stays off
setup-controller-text = The controller is the part that starts agents on its own, round after round. The setup does not turn it on. You turn it on in the Console, when you want agents to work without you.
setup-finish-title = All set
setup-finish-title-pending = Almost there
setup-finish-lead = The control room is ready. One step is left to you, and you can do it later.
setup-finish-lead-pending = A step before this one is not done yet.
setup-finish-step-done = done
setup-finish-step-open = not done yet
setup-finish-step-go = Go to the step
setup-finish-controller = The controller is off. You turn it on in the Console.
setup-finish-go = Open the control room
# The items of the plan as the app names them (#944): each stands in a row of the list, and in setup-missing-item and
# setup-run-write-failed.
setup-item-github = GitHub access
setup-item-repo = Repository
setup-item-project = GitHub «Project» board
setup-item-status = Status field
setup-item-project-field = Field for your projects
setup-item-label = Label { $name }
setup-item-skill = Skill for the agents
setup-item-views = Board views
setup-finish-board = Open the board on GitHub
# The details of the plan the app says its own way, where the terminal's name a command or an option.
setup-detail-repo-public = { $repo } exists but is public, and the setup does not make it private by itself. To go on, make it private on GitHub (Settings → Danger Zone → Change visibility), then check again.
setup-detail-skill-install = The setup installs it with the rest of the list.
setup-detail-skill-keep = The setup does not replace a copy it did not write as it is. To get the app's own, move that folder elsewhere, then check again.
setup-detail-skill-desk = The skill names your desk: write its name in the field above the list.
setup-detail-skill-tracker = The skill names the tracker, which is known once gh is signed in.
setup-detail-skill-var = The skill needs the folder { $var } names: set that environment variable, then open the app again.
setup-detail-skill-broken = The skill this app carries has a mistake, and cannot be installed: { $why }. A newer version of the app may fix it.
setup-detail-views = The app cannot create the board's views. Open it on GitHub, where it's called a Project, and create the ones you use: for example a table grouped by Status, and one with a column for each Status.
setup-missing-unchecked = Checked after the step «{ $step }».
setup-missing-program = { $program } is not found on this computer.
setup-missing-unconfirmed = gh is not confirmed yet, so the app does not start it. Go back to Tools and confirm it.
setup-missing-plan = The plan could not be read.
setup-missing-item = Missing: { $item }.
setup-missing-login = gh is signed in as { $login }, and the tracker belongs to { $owner }. The guided setup writes only on a tracker of the account it is signed in with.
setup-missing-configuration = This computer's configuration does not read. The setup does not write over it.
setup-missing-local-different = The configuration on this computer names another tracker. The setup does not replace it.
setup-missing-local-to-write = The configuration on this computer is written after the tracker.
setup-missing-settings = The agents' settings do not read. The setup does not write over them.
setup-missing-probes = The question about the usage probes has no answer yet.
setup-missing-other-tracker = The tracker found is not the one this computer is configured with: its board doesn't match.
setup-run-done = Written.
setup-run-nothing = Nothing to write.
setup-run-declined = Nothing written: the system's window had no yes.
setup-run-changed = Nothing written: the tracker changed since you saw the list. Here is the list read again.
setup-run-blocked = Nothing written: the list says what stops it.
setup-run-failed = The write stopped: { $reason }
setup-run-unread = The setup has not read this computer yet.
setup-run-write-failed = a write failed ({ $item })
setup-confirm-apply-title = Write what the setup found missing?
setup-confirm-apply-intro = The setup will write:
setup-confirm-grant-title = Allow the usage probes?
setup-confirm-grant-intro = The probes will read the agents' access tokens, only to ask their own endpoints for the quota. Your answer is written in:
setup-confirm-refuse-title = Turn the usage probes off?
setup-confirm-refuse-intro = No probe will run and no token will be read. Your answer is written in:
setup-confirm-tracker = • on GitHub, in the tracker { $repo }: { $n ->
        [one] one write
       *[other] { $n } writes
    }
setup-confirm-folder = • the skill the agents read, in { $path }
setup-confirm-file = • the file { $path }
setup-confirm-after = Nothing is written if you say no.

## The way back to the guided setup, in Settings › General (#483/V12): for whoever left it before its end.

settings-setup = Guided setup
settings-setup-help = The steps of the first start: the programs, your GitHub account, the tracker, the agents and the usage probes. Open it again to see which steps are still open.
settings-setup-open = Open the guided setup

## `init plan` and `init derive` in the terminal: the detail of each item of the plan, in the prototype's words, and
## the lines of the text. A message takes one variable at most: the code joins the parts of a detail. A repo is
## `owner/repo`. A part that starts with a blank starts with `{" "}`, which Fluent keeps.

init-gh-signed-out = gh is not signed in or does not answer: { $said }
init-gh-sign-in = . Run `gh auth login -s { $scopes }`.
init-gh-unreadable = the answer of `gh api user` does not read: { $error }
init-gh-signed-in-as = signed in as { $login }
init-gh-scopes-hidden = ; the token does not show its scopes (a fine-grained one?): not checked
init-gh-scopes = , scopes { $scopes }
init-gh-scope-missing = , missing the scope { $scopes }
init-gh-scope-or = or
init-gh-scopes-seen = { " " }(scopes: { $scopes })
init-gh-refresh = . Run `gh auth refresh -s { $scopes }`.
init-gh-exit = gh exited with { $code }
init-unchecked-signed-out = cannot be checked: gh is not signed in
init-repo-missing = { $repo } does not exist; it would be created private
init-repo-public = { $repo } exists but is public: { -product } does not make it private by itself; the owner decides (Settings → Danger Zone → Change visibility) or picks another name with --repo
init-repo-private = { $repo }, private
init-project-named = Project «{ $title }»
init-of-owner = { " " }of { $owner }
init-unchecked-project-unread = cannot be checked: the Project could not be read
init-project-none = no Project «{ $title }»
init-owner-unknown = owner { $owner } unknown
init-would-create = ; it would be created
init-status-needs-project = depends on the Project, which is missing
init-project-field-born = the field «{ $field }» comes with the first project (a single-select field needs at least one option)
init-projects-titled = more than one Project titled «{ $title }»
init-projects-rename = : rename or delete the extra ones
init-unchecked-ambiguous = cannot be checked: the Project is ambiguous
init-status-field-missing = the Project has no Status field; it would be created
init-status-field-kind = the Status field is a { $kind }, not a single select
init-status-options-missing = missing or named otherwise: { $names }
init-status-options-found = { " " }(found: { $names })
init-status-options-extra = ; extra options, left alone: { $names }
init-field-options = { $count } option(s)
init-field-named = the field «{ $field }»
init-field-kind = { " " }is a { $kind }, not a single select
init-project-field-missing = the Project has no field «{ $field }»
init-would-create-with = ; it would be created with { $options }
init-unchecked-repo-unread = cannot be checked: the repo could not be read
init-label-needs-repo = depends on the repo, which is missing
init-labels-of = labels of { $repo }
init-label-color = { " " }(color { $color })
init-no-home = no home folder to install the skill in: HOME gives it (USERPROFILE on Windows)
init-skill-copies-same = same copies in ~/.claude/skills and ~/.agents/skills
init-copy-missing = missing
init-copy-same = same
init-copy-older = from another version
init-copy-other-values = with other values
init-copy-changed = changed since it was installed
init-copy-foreign = not installed by { -product }
init-skill-install = . Run `{ $command }`.
init-skill-keep = . `init apply` does not replace them without --overwrite-skills.
init-skill-unrenderable = the skill of this binary cannot be rendered: { $error }
init-skill-unknown = unknown placeholder { $name }
init-skill-no-value = no value for { $name }
init-skill-malformed = double braces left after the filling (a malformed placeholder)
init-skill-give-desk = ; give it with --desk-project
init-skill-give-owner = ; give it with --owner, or sign in to gh
init-skill-give-var = ; set { $var }
init-project-views = The Project's views can neither be created nor read through the API (ADR 0013 §3): open the Project on GitHub and create by hand the views you use (for example a table grouped by Status and a board).

## The plan in text: `init plan: <owner>/<repo>, Project «<title>»`, then per item
## `  [<outcome>] <item>  (action: <action>)` and its detail on the next line.

init-plan-header = init plan: { $tracker }
init-plan-project = , Project «{ $title }»
init-plan-action = (action: { $action })
init-outcome-present = present
init-outcome-missing = missing
init-outcome-different = different
init-outcome-error = error
init-action-none = none
init-action-create = create
init-action-update = update
init-action-manual = manual
init-action-install = install

## `init derive`: what happened to the local configuration, on stdout, or on stderr with `--json`; the refusals
## always on stderr.

init-derive-not-ready = nothing to derive: the tracker is not all present.
init-derive-same = { $path }: already the same, left alone
init-derive-different = error: { $path } exists and differs; use --overwrite to replace it
init-derive-written = { $path }: written
init-derive-would-write = { $path }: would be written (dry run)
init-anchor-mismatch = { $file } names another tracker than the one this app is anchored to
init-anchor-file = {" "}({ $anchor })
init-anchor-found = in the file: { $tracker }
init-anchor-anchored = anchored:    { $tracker }
init-anchor-again = if the tracker really moved, run `init derive` again to anchor the app to it
init-anchor-status-mismatch = { $file } binds the statuses otherwise than the anchor of this app
init-anchor-invalid = the anchor of this app does not read: { $anchor }
init-anchor-rewrite = run `init derive` again to write it anew

## `init apply`: what stops every write (the items joined by `; `, each `<item>: <detail>`), a write that failed (the
## code adds `: ` and what gh said), each write made or that a dry run would make (the code adds the command line on
## the next line), the steps left to the user (the code adds `: ` and the detail). The placeholders are the ids a
## dry run answers its writes with, inside the command lines it prints; `$name` is an option of the status field of
## a new Project, as GitHub names it.

init-apply-blocked = nothing to write: { $items }
init-apply-failed = error: write failed ({ $item })
init-apply-replanned = here is what is still missing (the plan computed again):
init-apply-written = written: { $item }
init-apply-would-write = would write: { $item }
init-apply-nothing = no write to make: the tracker is already complete.
init-apply-by-hand = to do by hand ({ $item })
init-apply-skill-written = skill installed: { $item }
init-apply-skill-would-write = skill to install (dry run): { $item }
init-apply-skill-files = writes { $count } file(s)
init-apply-skill-removed = , removes { $count } file(s)
init-apply-skill-refused = error: { $item }: a copy is not as the installation wrote it, and stays as it is; use --overwrite-skills to replace it
init-apply-no-node-id = node_id of { $repo } not available: the Project cannot be linked to the repo
init-apply-no-project = createProjectV2 returned no Project
init-apply-placeholder-repo = <node_id of the repo>
init-apply-placeholder-owner = <node_id of the owner>
init-apply-placeholder-project = <id of the Project>
init-apply-placeholder-status-field = <id of the Status field of the new Project>
init-apply-placeholder-option = <id of { $name }>

## `setup`, `project new` and `project set` (#452): the prototype's words, which the Italian side prints as it does.

## `setup`: the one line it prints.

setup-labels-ready = base labels ready

## `project new`: `progetto <id>: obiettivo #<number>`, a line `  creato <path>` for each file of the scaffold, and with
## `--repo` `  repo privato <repo>, cartella <inizializzata | già un repo>, origin <url>` and `  primo push: <outcome>`.

project-new-project = project { $project }:
project-new-objective = objective #{ $number }
project-new-created = created { $path }
project-new-repo = private repo { $repo },
project-new-folder-init = folder initialized,
project-new-folder-existing = folder already a repo,
project-new-origin = origin { $url }
project-new-first-push = first push: { $outcome }

## The outcome of the first push, a sentence the JSON carries too (`first_push`), and the first commit's message.

project-first-push-pushed = pushed { $sha }
project-first-push-nothing = nothing to commit
project-first-push-no-branch = no commit made: { $reason }
project-first-push-add-failed = git add failed: { $reason }
project-first-push-commit-failed = git commit failed: { $reason }
project-first-push-push-failed = local commit made, git push failed: { $reason }
project-first-commit = { $project }: start of the project

## The Objective's sections, after its registry, and its mandate when none is given.

project-objective-heading = Objective
project-definition-of-done-heading = Definition of done
project-mandate-heading = Mandate
project-mandate-to-come = To be defined at the first proposal.

## Warnings on stderr: the project exists, and what follows did not happen.

project-new-topic-not-added = warning: topic not added to the repo { $repo }

## `project set`: `progetto <id> (#<number>): repo=… prodotti=… wip=… priorita=…`, `(dry-run, nulla scritto)` on a
## dry run, and `  leve cambiate: <lever> <before> → <after>, …` when a lever changed. The comment on the Objective
## is `Leve: <lever> <before> → <after>, …`.

project-set-project = project { $project }
project-set-repo = repo={ $value }
project-set-products = products={ $value }
project-set-wip = wip={ $value }
project-set-priority = priority={ $value }
project-set-dry-run = (dry run, nothing written)
project-set-levers-changed = levers changed: { $changes }
project-levers-comment = Levers: { $changes }
project-levers-comment-failed = warning: levers written, trace comment not published

## `project set --products`: the products' line of the dossier's `AGENTS.md`, realigned with the registry. On stdout,
## after the line of the project, `  the dossier's AGENTS.md: products' line <action>`, then ` (dry run, nothing
## written)` on a dry run or `; <not-committed>` otherwise; on stderr, when it was not realigned, the warning with its
## reason.

project-agents-line = the dossier's AGENTS.md: products' line { $action }
project-agents-replaced = replaced
project-agents-added = added
project-agents-removed = removed
project-agents-not-committed = it is not committed: pass it to `{ -product } checkpoint --project { $project } --file AGENTS.md` (or to `step finish --file`)
project-agents-not-realigned = warning: the products' line of AGENTS.md not realigned: { $reason }

## The Project's field that mirrors the project label (ADR 0021 of the dossier). On stderr, after `task new`,
## `task move` and `project new`: the command did its work, and the field was not written. The engine composes
## `<not-written> (<reason>); <label-source>`, and for `project new` `<not-updated> (<reason>); <label-stays>`. The
## field's name is the vocabulary's (`tracker_v1.toml`), spelled here as the prototype spells it.

project-field-not-written = warning: the field «Progetto» was not written
project-field-label-source = the label { $label } stays the source, and `{ -product } project mirror` realigns it
project-field-not-updated = warning: the field «Progetto» was not updated for the project { $project }
project-field-label-stays = the label stays the source, and `{ -product } project mirror` realigns it
project-field-ids-changed = warning: GitHub changed the ids of the options of «Progetto»: filling the field again

## Why the field was not written, when the reason is the mirror's own: a refusal of the tracker is in its own words.

project-field-not-configured = the field «Progetto» is not in tracker.json ({ $keys })
project-field-no-option = the field «Progetto» has no option '{ $project }'
project-field-issue-missing = issue #{ $number } not found
project-field-config-invalid = invalid configuration (missing { $keys }): not written

## `project mirror`, on stdout: `<head>[ <dry-run>]: <items>, <right>, <to-write>[, <written>]`, then each list that
## is not empty, indented by two spaces; in a dry run, `<to-write-list>` with `#<n> (<value or —> → <project>)` for
## the first twenty writes, and ` <more>`. On stderr, `  <failed>: <reason>` for each failure, then `  <failures>`.

project-mirror-head = the field «Progetto»
project-mirror-dry-run = (dry run)
project-mirror-items = { $count } issues in the Project
project-mirror-right = { $count } already right
project-mirror-to-write = { $count } to write
project-mirror-written = { $count } written
project-mirror-options-to-add = options to add: { $names }
project-mirror-options-added = options added: { $names }
project-mirror-unlabeled = no project label (they stay without a value): { $numbers }
project-mirror-unknown-label = a label of no project in the registry (skipped): { $items }
project-mirror-to-write-list = to write: { $items }
project-mirror-more = … and { $count } more
project-mirror-failed = failed #{ $number }
project-mirror-failures = { $count } failed: run `{ -product } project mirror` again

## `product propose` and `product create` (#697): the repo of a project's code. The memo and the issue are written on the
## tracker in the user's language; the names of the memo's fields and of the spec's are the format's, not these. The title
## of the option that creates (`product-memo-create`) ends at its first colon and must hold the repo's name; the other
## two options have no title apart, so no colon, dash or full stop.

product-issue-title = The code's repo: { $repo }
product-issue-goal = The project { $project } has software that has no repo yet. The comment with the question proposes a name: the repo is made only after the owner's answer.
product-issue-target = the project's Objective (#{ $objective }), with its registry, and the dossier's `AGENTS.md`.
product-issue-change = once the owner has answered, run `{ -product } product create --decision { $number }`. With the answer A the command creates `{ $repo }`, private, and adds it to the project's products. If the owner chose another name, or added words of their own, read them and add `--name <name>`, with the name written as in the answer. If they chose C there is nothing to create: `{ -product } task status { $number } discarded`.
product-issue-constraints = no repo without the owner's answer, and always private. The repo is born empty: the clone and the first commit belong to the first task that works on it.
product-issue-ownership = the new repo, the products in the project's registry and their line in the dossier's `AGENTS.md`.
product-issue-acceptance = `{ -product } projects` lists the repo among the products of { $project }, and the same command, run again, says it is done already.

product-memo-question = create the private repo `{ $repo }` for the code of { $project }?
product-memo-context = The project { $project } has software that has no repo yet. The regia can prepare it, but only with your yes.
product-memo-fact = nothing has been created so far, and the name proposed is free.
product-memo-create = create `{ $repo }`, private: it is born empty and joins the project's products
product-memo-other-name = another name, to be written in the answer
product-memo-none = no repo for now
product-memo-advice = because it keeps the code apart from the documents, and nobody else sees it. To say yes, the letter A is enough.
product-memo-silence = I stay stopped, and the repo is not made

product-repo-description = The code of { $title }

## `product propose`, on stdout: one line, `#<number> <proposed | proposed-already | proposed-finished>`.

product-proposed = in Decision: the private repo { $repo } waits for the owner's answer; nothing has been created so far
product-proposed-already = is the open proposal of { $project } already, for the repo { $repo }: no other one is opened
product-proposed-finished = had been left half done and is complete now, in Decision: the private repo { $repo } waits for the owner's answer

## `product create`, on stdout: `<created | registered | done>`, then the line of the products and of `AGENTS.md`.

product-created = private repo { $repo } created and added to the products of { $project }
product-created-only = private repo { $repo } created; it was among the products of { $project } already
product-registered = the private repo { $repo } was there already: added to the products of { $project }
product-done = done already: the private repo { $repo } is there, and among the products of { $project }
product-products = products: { $products }

## Why nothing was proposed, or nothing created, on stderr.

product-not-own = “{ $value }” is not a repo name of { $owner }: give <name>, with letters, digits, dots and dashes, or { $owner }/<name>
product-unknown-project = unknown project: “{ $project }”
product-repo-exists = the repo { $repo } exists already: nothing proposed. If it is the project's code, add it with `{ -product } project set --products`; otherwise propose another name with --name
product-name-too-long = the name { $repo } is too long to be shown whole in the question to the owner: propose a shorter one with --name
product-unfinished = the proposal is #{ $number }, but it was left half done ({ $reason }): run the same command again to complete it
product-no-issue = issue #{ $number } does not exist
product-no-proposal = #{ $number } has no proposal of `{ -product } product propose` to answer: no repo created
product-changed = the proposal of #{ $number } is no longer the one the owner answered (the project or the repo's name changed): no repo created
product-no-status = #{ $number } has no status in the Project: no repo created. Run `{ -product } product propose` again to complete the proposal, then retry
product-closed = #{ $number } is closed: no repo created. If it is still needed, reopen it
product-no-answer = #{ $number } still waits for the owner's answer: no repo created
product-discarded = #{ $number } was discarded: no repo created
product-declined = on #{ $number } the owner chose to have no repo for now: no repo created
product-answer-unreadable = the last answer on #{ $number } does not start with A, B or C, or it is not clear whose it is: “{ $answer }”. No repo created: ask the owner to answer with the letter
product-name-needed = the answer on #{ $number } is not the letter A alone: “{ $answer }”. No repo created: read it, and if it asks for a repo run again with --name and the name written as in the answer
product-name-not-in-the-answer = the name “{ $name }” is not in the answer on #{ $number }: no repo created
product-no-registry = the Objective of { $project } has no registry of the project: no repo created
product-products-twice = the registry of { $project } has two lines of products: no repo created. Fix it by hand in the Objective
product-products-unreadable = the products in the registry of { $project } do not read (“{ $value }”): no repo created. Fix them with `{ -product } project set --products`
product-repo-public = the repo { $repo } exists and is public: it is not added to the products, and not touched
product-repo-moved = { $repo } leads to { $found } now: it is not added to the products, and not touched
product-not-registered = the repo { $repo } is there, but not among the products yet ({ $reason }): run the same command again to add it

## `project new --objective-file` and `--definition-of-done-file`, on stderr: nothing was written.

project-text-file-unreadable = { $option }: the file { $file } cannot be read ({ $reason })
project-text-file-empty = { $option }: the file { $file } is empty
project-text-twice = { $option } and { $file-option } give the same text: use one of them, once
project-text-no-file = { $option }: the file's name is missing

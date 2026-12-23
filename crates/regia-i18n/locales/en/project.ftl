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

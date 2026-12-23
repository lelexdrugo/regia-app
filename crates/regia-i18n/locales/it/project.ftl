## `setup`, `project new` and `project set` (#452): the prototype's words, which the Italian side prints as it does.

## `setup`: the one line it prints.

setup-labels-ready = etichette di base pronte

## `project new`: `progetto <id>: obiettivo #<number>`, a line `  creato <path>` for each file of the scaffold, and with
## `--repo` `  repo privato <repo>, cartella <inizializzata | già un repo>, origin <url>` and `  primo push: <outcome>`.

project-new-project = progetto { $project }:
project-new-objective = obiettivo #{ $number }
project-new-created = creato { $path }
project-new-repo = repo privato { $repo },
project-new-folder-init = cartella inizializzata,
project-new-folder-existing = cartella già un repo,
project-new-origin = origin { $url }
project-new-first-push = primo push: { $outcome }

## The outcome of the first push, a sentence the JSON carries too (`first_push`), and the first commit's message.

project-first-push-pushed = pushato { $sha }
project-first-push-nothing = niente da committare
project-first-push-no-branch = commit non fatto: { $reason }
project-first-push-add-failed = git add non riuscito: { $reason }
project-first-push-commit-failed = git commit non riuscito: { $reason }
project-first-push-push-failed = commit locale fatto, git push non riuscito: { $reason }
project-first-commit = { $project }: avvio del progetto

## The Objective's sections, after its registry, and its mandate when none is given.

project-objective-heading = Obiettivo
project-definition-of-done-heading = Definizione di fatto
project-mandate-heading = Mandato
project-mandate-to-come = Da definire alla prima proposta.

## Warnings on stderr: the project exists, and what follows did not happen.

project-new-topic-not-added = avviso: topic non aggiunto al repo { $repo }

## `project set`: `progetto <id> (#<number>): repo=… prodotti=… wip=… priorita=…`, `(dry-run, nulla scritto)` on a
## dry run, and `  leve cambiate: <lever> <before> → <after>, …` when a lever changed. The comment on the Objective
## is `Leve: <lever> <before> → <after>, …`.

project-set-project = progetto { $project }
project-set-repo = repo={ $value }
project-set-products = prodotti={ $value }
project-set-wip = wip={ $value }
project-set-priority = priorita={ $value }
project-set-dry-run = (dry-run, nulla scritto)
project-set-levers-changed = leve cambiate: { $changes }
project-levers-comment = Leve: { $changes }
project-levers-comment-failed = avviso: leve scritte, commento di traccia non pubblicato

## `project set --products`: the products' line of the dossier's `AGENTS.md`, realigned with the registry. On stdout,
## after the line of the project, `  AGENTS.md del dossier: riga dei prodotti <action>`, then ` (dry-run, nulla scritto)`
## on a dry run or `; <not-committed>` otherwise; on stderr, when it was not realigned, the warning with its reason.

project-agents-line = AGENTS.md del dossier: riga dei prodotti { $action }
project-agents-replaced = sostituita
project-agents-added = aggiunta
project-agents-removed = tolta
project-agents-not-committed = non è committato: passalo a `{ -product } checkpoint --project { $project } --file AGENTS.md` (o a `step finish --file`)
project-agents-not-realigned = avviso: riga dei prodotti di AGENTS.md non riallineata: { $reason }

## The Project's field that mirrors the project label (ADR 0021 of the dossier). On stderr, after `task new`,
## `task move` and `project new`: the command did its work, and the field was not written. The engine composes
## `<not-written> (<reason>); <label-source>`, and for `project new` `<not-updated> (<reason>); <label-stays>`. The
## field's name is the vocabulary's (`tracker_v1.toml`), spelled here as the prototype spells it.

project-field-not-written = avviso: campo «Progetto» non scritto
project-field-label-source = l'etichetta { $label } resta la fonte, `{ -product } project mirror` lo riallinea
project-field-not-updated = avviso: campo «Progetto» non aggiornato per il progetto { $project }
project-field-label-stays = l'etichetta resta la fonte, `{ -product } project mirror` lo riallinea
project-field-ids-changed = avviso: GitHub ha cambiato gli id delle opzioni di «Progetto»: ripasso il riempimento

## Why the field was not written, when the reason is the mirror's own: a refusal of the tracker is in its own words.

project-field-not-configured = il campo «Progetto» non è in tracker.json ({ $keys })
project-field-no-option = il campo «Progetto» non ha l'opzione '{ $project }'
project-field-issue-missing = issue #{ $number } non trovata
project-field-config-invalid = configurazione non valida (mancano { $keys }): non scritta

## `project mirror`, on stdout: `<head>[ <dry-run>]: <items>, <right>, <to-write>[, <written>]`, then each list that
## is not empty, indented by two spaces; in a dry run, `<to-write-list>` with `#<n> (<value or —> → <project>)` for
## the first twenty writes, and ` <more>`. On stderr, `  <failed>: <reason>` for each failure, then `  <failures>`.

project-mirror-head = campo «Progetto»
project-mirror-dry-run = (dry-run)
project-mirror-items = { $count } issue nel Project
project-mirror-right = { $count } già giuste
project-mirror-to-write = { $count } da scrivere
project-mirror-written = { $count } scritti
project-mirror-options-to-add = opzioni da aggiungere: { $names }
project-mirror-options-added = opzioni aggiunte: { $names }
project-mirror-unlabeled = senza etichetta progetto (restano senza valore): { $numbers }
project-mirror-unknown-label = etichetta senza progetto nel registro (saltate): { $items }
project-mirror-to-write-list = da scrivere: { $items }
project-mirror-more = … e altre { $count }
project-mirror-failed = fallito #{ $number }
project-mirror-failures = { $count } falliti: ripassa `{ -product } project mirror`

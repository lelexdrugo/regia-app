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

## `product propose` and `product create` (#697): the repo of a project's code. The memo and the issue are written on the
## tracker in the user's language; the names of the memo's fields and of the spec's are the format's, not these. The title
## of the option that creates (`product-memo-create`) ends at its first colon and must hold the repo's name; the other
## two options have no title apart, so no colon, dash or full stop.

product-issue-title = Il repo del codice: { $repo }
product-issue-goal = Il progetto { $project } ha del software che non ha ancora un repo. Il commento con la domanda propone un nome: il repo nasce solo dopo la risposta del titolare.
product-issue-target = l'Obiettivo del progetto (#{ $objective }), con il suo registro, e l'`AGENTS.md` del dossier.
product-issue-change = quando il titolare ha risposto, lancia `{ -product } product create --decision { $number }`. Con la risposta A il comando crea `{ $repo }`, privato, e lo aggiunge ai prodotti del progetto. Se il titolare ha scelto un altro nome, o ha aggiunto parole sue, leggile e aggiungi `--name <nome>`, con il nome scritto come nella risposta. Se ha scelto C non c'è nulla da creare: `{ -product } task status { $number } discarded`.
product-issue-constraints = nessun repo senza la risposta del titolare, e sempre privato. Il repo nasce vuoto: il clone e il primo commit spettano al primo task che ci lavora.
product-issue-ownership = il repo nuovo, i prodotti nel registro del progetto e la loro riga nell'`AGENTS.md` del dossier.
product-issue-acceptance = `{ -product } projects` elenca il repo fra i prodotti di { $project }, e lo stesso comando, rilanciato, dice che è già fatto.

product-memo-question = creare il repo privato `{ $repo }` per il codice di { $project }?
product-memo-context = Il progetto { $project } ha del software che non ha ancora un repo. La regia può prepararlo, ma solo con il tuo sì.
product-memo-fact = finora non è stato creato nulla, e il nome proposto è libero.
product-memo-create = creare `{ $repo }`, privato: nasce vuoto ed entra fra i prodotti del progetto
product-memo-other-name = un altro nome, da scrivere nella risposta
product-memo-none = nessun repo per ora
product-memo-advice = perché tiene il codice separato dai documenti, e nessun altro lo vede. Per dire di sì basta la lettera A.
product-memo-silence = resto fermo, e il repo non nasce

product-repo-description = Il codice di { $title }

## `product propose`, on stdout: one line, `#<number> <proposed | proposed-already | proposed-finished>`.

product-proposed = in Decisione: il repo privato { $repo } aspetta la risposta del titolare; finora non è stato creato nulla
product-proposed-already = è già la proposta aperta di { $project }, per il repo { $repo }: non ne apro un'altra
product-proposed-finished = era rimasta a metà e ora è completa, in Decisione: il repo privato { $repo } aspetta la risposta del titolare

## `product create`, on stdout: `<created | registered | done>`, then the line of the products and of `AGENTS.md`.

product-created = repo privato { $repo } creato e aggiunto ai prodotti di { $project }
product-created-only = repo privato { $repo } creato; era già fra i prodotti di { $project }
product-registered = il repo privato { $repo } c'era già: aggiunto ai prodotti di { $project }
product-done = già fatto: il repo privato { $repo } c'è, ed è fra i prodotti di { $project }
product-products = prodotti: { $products }

## Why nothing was proposed, or nothing created, on stderr.

product-not-own = «{ $value }» non è un nome di repo di { $owner }: serve <nome>, con lettere, cifre, punti e trattini, o { $owner }/<nome>
product-unknown-project = progetto sconosciuto: «{ $project }»
product-repo-exists = il repo { $repo } esiste già: nessuna proposta. Se è il codice del progetto, aggiungilo con `{ -product } project set --products`; altrimenti proponi un altro nome con --name
product-name-too-long = il nome { $repo } è troppo lungo per comparire intero nella domanda al titolare: proponine uno più corto con --name
product-unfinished = la proposta è la #{ $number }, ma è rimasta a metà ({ $reason }): rilancia lo stesso comando per completarla
product-no-issue = la issue #{ $number } non esiste
product-no-proposal = la #{ $number } non ha una proposta di `{ -product } product propose` a cui rispondere: nessun repo creato
product-changed = la proposta della #{ $number } non è più quella a cui il titolare ha risposto (il progetto o il nome del repo sono cambiati): nessun repo creato
product-no-status = la #{ $number } non ha uno stato nel Project: nessun repo creato. Rilancia `{ -product } product propose` per completare la proposta, poi riprova
product-closed = la #{ $number } è chiusa: nessun repo creato. Se serve ancora, riaprila
product-no-answer = la #{ $number } aspetta ancora la risposta del titolare: nessun repo creato
product-discarded = la #{ $number } è stata scartata: nessun repo creato
product-declined = sulla #{ $number } il titolare ha scelto di non avere un repo per ora: nessun repo creato
product-answer-unreadable = l'ultima risposta sulla #{ $number } non comincia con A, B o C, oppure non è chiaro di chi sia: «{ $answer }». Nessun repo creato: chiedi al titolare di rispondere con la lettera
product-name-needed = la risposta sulla #{ $number } non è la sola lettera A: «{ $answer }». Nessun repo creato: leggila, e se chiede un repo rilancia con --name e il nome scritto come nella risposta
product-name-not-in-the-answer = il nome «{ $name }» non compare nella risposta sulla #{ $number }: nessun repo creato
product-no-registry = l'Obiettivo di { $project } non ha il registro del progetto: nessun repo creato
product-products-twice = il registro di { $project } ha due righe dei prodotti: nessun repo creato. Correggilo a mano nell'Obiettivo
product-products-unreadable = i prodotti nel registro di { $project } non si leggono («{ $value }»): nessun repo creato. Correggili con `{ -product } project set --products`
product-repo-public = il repo { $repo } esiste ed è pubblico: non lo aggiungo ai prodotti e non lo tocco
product-repo-moved = { $repo } ora porta a { $found }: non lo aggiungo ai prodotti e non lo tocco
product-not-registered = il repo { $repo } c'è, ma non è ancora fra i prodotti ({ $reason }): rilancia lo stesso comando per aggiungerlo

## `project new --objective-file` and `--definition-of-done-file`, on stderr: nothing was written.

project-text-file-unreadable = { $option }: il file { $file } non si legge ({ $reason })
project-text-file-empty = { $option }: il file { $file } è vuoto
project-text-twice = { $option } e { $file-option } danno lo stesso testo: usane una sola, una volta sola
project-text-no-file = { $option }: manca il nome del file

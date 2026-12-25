### The moviola: the projects' story on a timeline.

moviola-title = Moviola
moviola-sub = { $n ->
        [one] { $n } momento su { $p } progetti, in sola lettura.
       *[other] { $n } momenti su { $p } progetti.
    }
moviola-sub-empty = Ancora nessun momento. Il primo compare a fine giornata.
moviola-readonly = Sola lettura. Scritta dal cronista ogni sera: ultimo giro { $when }
moviola-search-clear = Svuota la ricerca
moviola-filter-clear = Togli i filtri
moviola-then = Poi
moviola-search = Trova un momento
moviola-search-placeholder = Trova un momento: una parola, un #numero
moviola-filter-type = Filtra per tipo
moviola-filter-all = Tutti
moviola-moments = Momenti
moviola-col-when = Quando
moviola-col-type = Tipo
moviola-col-what = Che cosa
moviola-col-project = Progetto
moviola-noresult = Nessun momento corrisponde. Prova una parola sola.
moviola-empty-table = Nessun momento ancora.
moviola-detail = Momento scelto
moviola-nothing-title = Scegli un momento
moviola-nothing-body = Clicca un segno sulla linea del tempo, o un momento in un elenco, per vederne il perché e i numeri.
moviola-why = Perché
moviola-numbers = I numeri
moviola-health = Andamento del progetto
moviola-round = Round
moviola-defects = Difetti
moviola-defects-value = { $found } trovati, { $closed } chiusi a questa data
moviola-from = Viene da
moviola-refs = Riferimenti
moviola-copy = Copia per la chat
moviola-copied = Pacchetto copiato: incollalo in una chat.
moviola-discuss = Discutine in una sessione
moviola-playhead = Testina di lettura
moviola-prev = Momento precedente
moviola-next = Momento successivo
moviola-zoom-in = Avvicina
moviola-zoom-out = Allontana
moviola-state-at = A questa data: momenti { $moments } · gate aperti { $gates } · a rischio { $risk } · worker in parallelo { $workers }
moviola-package = { -product } · { $project } · nodo { $id } ({ $type }, { $when })
    Sto guardando: { $title }. { $why }
    Riferimenti: { $refs }
    Domanda:
    Carica la skill { -product } e leggi i riferimenti prima di rispondere.
type-milestone = Traguardo
type-decision = Decisione presa
type-gate = Decisione chiesta
type-exception = Problema
type-exploration = Esplorazione
type-return = Rientro
type-abandoned = Abbandono
health-healthy = procede
health-at-risk = a rischio
health-waiting = aspetta te

## The moviola of #486: the projects (L0), then a project's lanes by direction, the playhead and the tape.

moviola-projects-sub = { $n ->
        [one] Un progetto con una cartella su questo computer.
       *[other] { $n } progetti con una cartella su questo computer.
    }
moviola-projects-empty = Nessun progetto ha ancora una cartella su questo computer.
moviola-projects-note = Apri un progetto per vederne la storia: una riga per ogni direzione che ha preso.
moviola-error-lead = Impossibile leggere la moviola:
moviola-project-none = ancora nessun momento
moviola-project-counts = { $milestones ->
        [one] un momento
       *[other] { $milestones } momenti
    } · { $directions ->
        [one] una direzione
       *[other] { $directions } direzioni
    }
moviola-project-span = { $from } → { $to }
moviola-project-last = Ultimo
moviola-back = Tutti i progetti
moviola-timeline-sub = { $n ->
        [one] Un momento
       *[other] { $n } momenti
    } in { $lanes ->
        [one] una direzione
       *[other] { $lanes } direzioni
    }, in sola lettura.
moviola-lanes-directions = Linea del tempo, una riga per direzione
moviola-stage = La linea del tempo del progetto, una riga per direzione: trascina per spostarla, scorri per avvicinare, le frecce vanno da un momento all'altro.
moviola-stage-hint = Scegli un momento: clicca un segno, o usa le frecce.
moviola-fit = Mostra tutta la storia
moviola-lane-main = principale
moviola-lane-active = attiva
moviola-lane-abandoned = abbandonata
moviola-lane-rejoined = rientrata

## Il fotogramma di un momento (#487): prima la sintesi, poi il perché, che cosa è cambiato, come ci si è arrivati, i riferimenti.

moviola-frame-close = Chiudi il momento
moviola-in-brief = In breve
moviola-changed = Che cosa è cambiato
moviola-open-decisions = Decisioni aperte
moviola-risks = Rischi
moviola-next-step = Prossimo passo
moviola-claims = Affermazioni cambiate
moviola-deviations = Deviazioni dal piano
moviola-deviation = { $plan } → { $deviation }: { $reason } ({ $impact })
moviola-none = nessuna voce
moviola-not-declared = non dichiarato
moviola-opens-lane = Apre la direzione «{ $lane }». { $reason }
moviola-closes-lane = Chiude la direzione «{ $lane }» ({ $status }). { $reason }
moviola-process = Processo
moviola-checks = Controlli
moviola-found = Difetti trovati
moviola-closed = Chiusi
moviola-work = Come ci si è arrivati
moviola-work-sub = Chi ha lavorato, task per task.
moviola-no-tasks = Il momento non cita nessun task.
moviola-no-aggregate = Nessuna traccia del lavoro su questo task: il suo processo non è dichiarato.
moviola-task-head = #{ $task } · round { $round } · sottoagenti { $subagents }
moviola-model-use = { $agent } · { $model } · effort { $effort } · { $sessions ->
        [one] un avvio
       *[other] { $sessions } avvii
    }
moviola-model-cited = { $agent } · { $model } · effort { $effort } · { $sessions ->
        [one] una sessione citata dal report, lavoro in sessione
       *[other] { $sessions } sessioni citate dal report, lavoro in sessione
    }
moviola-no-session = Nessuna sessione registrata su questo computer: chi ha lavorato non si sa.
moviola-check = controllo { $kind }: { $outcome }
moviola-check-model = controllo { $kind }: { $outcome } · { $model }
moviola-task-defects = difetti trovati { $found } · chiusi { $closed }
moviola-task-closes = chiude { $refs }
moviola-tokens = token: in { $input } · out { $output } · cache letta { $read } · cache scritta { $written }
moviola-no-tokens = Nessun conteggio di token qui: vengono dalle sessioni registrate su questo computer.
moviola-issues = Issue
moviola-commits = Commit
moviola-reports = Report
moviola-not-here = non presente su questo computer
moviola-tracker-project = Mostra l'indirizzo della bacheca su GitHub
moviola-notes-loading = Caricamento delle note…
moviola-notes-failed = Impossibile leggere le note:
moviola-notes-none = Nessuna nota per questo momento.
moviola-link-note = Copia l'indirizzo per aprirlo nel browser:

## La ricerca di un momento (#487): una parola, un #numero; Esc la svuota, Invio apre il primo trovato.

moviola-search-count = { $n ->
        [one] un momento su { $total }
       *[other] { $n } momenti su { $total }
    }
moviola-results = Momenti trovati
moviola-search-none = Nessun momento corrisponde a «{ $query }». Ogni parola deve comparire nel titolo, nel tipo o nella direzione di un momento, e ogni #numero fra i task che cita.
moviola-search-none-task = Nessun momento cita il task #{ $task }.

## «Copia per la chat» nel fotogramma (#487): cinque righe, solo puntatori, sotto i 1.500 caratteri.

moviola-pack-head = { -product } · { $project } · nodo { $id } ({ $kind }, { $day })
moviola-pack-looking = Sto guardando: { $what }
moviola-pack-references = Riferimenti: { $list }
moviola-pack-none = nessuno
moviola-pack-more = … e altri { $n }
moviola-pack-question = Domanda: <da completare>
moviola-pack-skill = Carica la skill { -product } e leggi i riferimenti prima di rispondere.
moviola-pack-label = Il pacchetto per la chat
moviola-pack-note = Il testo è selezionato: copialo e incollalo in una chat.

## La parte della moviola nell'aiuto su ? (#487): i suoi tasti e i segni del palco, come li aveva la guida del prototipo.

moviola-help-title = La moviola
moviola-keys-arrows = Sulla linea del tempo: il momento prima o dopo
moviola-keys-lanes = Sulla linea del tempo: il momento più vicino nella riga sopra o sotto
moviola-keys-ends = Sulla linea del tempo: il primo o l'ultimo momento
moviola-keys-zoom = Sulla linea del tempo: avvicina, allontana, tutta la storia
moviola-keys-enter = Nella ricerca: apre il primo momento trovato
moviola-keys-escape = Svuota la ricerca; sulla linea del tempo o nel fotogramma, deseleziona il momento
moviola-word-kinds-term = I sette tipi
moviola-word-kinds = Un cerchio pieno è un traguardo, un rombo una decisione presa, un quadrato ambra una decisione che aspetta te, un triangolo rosso un problema, un cerchio tratteggiato un'esplorazione, una punta di freccia un rientro nella linea principale, una croce una direzione abbandonata.
moviola-word-health-term = Andamento del progetto
moviola-word-health = Come andava il progetto in quel momento: procede, a rischio, o aspetta te. Gli ultimi due hanno un alone attorno al segno. Parla del progetto intero, non di quel solo momento.
moviola-word-rings-term = Anelli
moviola-word-rings = Un anello per ogni round di ciascun task che il momento cita, sopra e sotto il segno; tratteggiato quando il task non dichiara il round. Il lavoro in parallelo allarga la riga.
moviola-word-badges-term = Accanto al segno
moviola-word-badges = ✓ un controllo riuscito, ? un controllo non concluso, 1/3 un difetto chiuso su tre trovati, ?/3 tre difetti trovati, e nessuno ha dichiarato quanti sono stati chiusi.
moviola-word-undeclared-term = Non dichiarato
moviola-word-undeclared = Un valore che nessuno ha scritto: non vuol dire mai zero. Si legge «non dichiarato», oppure «?» come in ?/3, o si vede come un anello tratteggiato.
moviola-word-lanes-term = Direzioni
moviola-word-lanes = Le strade che il progetto ha preso, una per riga della linea del tempo: la linea principale, e ogni altra che ha provato. Lungo una riga, una linea piena è una direzione che nessuno ha chiuso, una tratteggiata è stata abbandonata, una punteggiata è rientrata nella linea principale. Le curve tenui fra due righe mostrano dove una direzione è partita e dove è rientrata.
moviola-word-playhead-term = Testina
moviola-word-playhead = La linea ambra con la sua data e la sua ora: il punto della storia in cui sei. «A questo punto della storia», sotto la linea del tempo, dice com'era il progetto in quel momento. Trascinala sulle righe o lungo le date sotto, oppure usa il cursore.
moviola-word-joint-term = Giunta
moviola-word-joint = ✂ sul nastro: giorni senza momenti, tagliati come in un montaggio.

## La panoramica di un progetto (#598): i filtri, la finestra temporale, lo stato alla testina, le direzioni.

moviola-filters = Filtri
moviola-filter-mode = Quanto filtrare
moviola-filter-basic = Base
moviola-filter-advanced = Avanzati
moviola-filter-who = Chi ha lavorato
moviola-filter-who-any = Chiunque
moviola-filter-who-use = { $agent } · { $model }
moviola-filter-who-cited = { $agent } · { $model } (in sessione)
moviola-filter-lane = Direzione
moviola-filter-lane-any = Tutte le direzioni
moviola-filter-lane-option = { $lane } · { $status }
moviola-filter-health-any = Qualunque andamento
moviola-filter-declared = Con controlli o difetti dichiarati
moviola-filter-hidden = I filtri nascondono tutti i momenti che la ricerca trova.
moviola-window = Finestra temporale
moviola-window-range = { $from } → { $to }
moviola-window-whole = Tutta la storia, { $from } → { $to }
moviola-window-hint = Trascina sulla striscia per una finestra di tempo, i suoi capi per allargarla, il centro per spostarla; un doppio clic mostra tutta la storia.
moviola-at = A questo punto della storia
moviola-at-counts = { $before ->
        [one] un momento
       *[other] { $before } momenti
    } fin qui · { $after } dopo
moviola-at-then = in quel momento
moviola-at-none = Ancora nessun momento
moviola-at-last = Ultimo momento
moviola-at-open = Direzioni aperte
moviola-at-open-hint = Una direzione si chiude al primo abbandono o rientro.
moviola-at-open-none = nessuna
moviola-at-undeclared = Direzioni di stato non dichiarato
moviola-at-decisions = Decisioni aperte in quel momento
moviola-at-decisions-count = { $n ->
        [one] { $first }
       *[other] { $n } · la prima: { $first }
    }
moviola-at-decisions-none = nessuna nelle note
moviola-at-decisions-reading = caricamento delle note…
moviola-at-decisions-failed = impossibile leggere le note
moviola-directions = Direzioni
moviola-direction-main-title = Linea principale
moviola-direction-main = La linea del progetto: le altre direzioni partono da qui, e alcune vi rientrano.
moviola-direction-count = { $n ->
        [one] un momento
       *[other] { $n } momenti
    }
moviola-direction-opened = Aperta da
moviola-direction-abandoned = Abbandonata con
moviola-direction-rejoined = Rientrata con
moviola-direction-no-reason = Nessun motivo registrato.
moviola-direction-no-record = Questa direzione si conosce solo dai suoi momenti.
moviola-direction-empty = Ancora nessun momento in questa direzione.
moviola-groups = { $moments ->
        [one] Un momento in vista, disegnato come gruppo: ingrandisci per vederlo con i suoi anelli.
       *[other] { $moments } momenti in vista, disegnati in { $groups ->
            [one] un gruppo
           *[other] { $groups } gruppi
        } per direzione: ingrandisci per vederli uno per uno, con i loro anelli.
    }
moviola-list-group = Gruppo { $position } di { $total }
moviola-list-moments = { $n ->
        [one] un momento
       *[other] { $n } momenti
    }
moviola-list-span = da { $from } a { $to }
moviola-list-kind = { $kind }: { $n }
moviola-list-at-risk = { $n ->
        [one] uno a rischio
       *[other] { $n } a rischio
    }
moviola-list-waiting = { $n ->
        [one] uno aspetta te
       *[other] { $n } aspettano te
    }
moviola-list-level-groups = Da lontano: i momenti sono disegnati in gruppi per direzione, e l'elenco va di gruppo in gruppo.
moviola-list-level-detail = Da vicino: ogni momento è disegnato, e l'elenco va da un momento all'altro nel tempo.
moviola-keys-pages = Sulla linea del tempo: dieci momenti indietro o avanti; da lontano, il gruppo prima o dopo
moviola-text-title = La storia come testo
moviola-text-loading = Sto leggendo la storia…
moviola-text-failed = Impossibile leggere la storia:

## La scheda del momento sotto il puntatore (#618), e che cosa vogliono dire i suoi segni, che dicono anche l'elenco e la riga di stato.

moviola-card-direction = Direzione
moviola-card-open = Clic per aprirlo
moviola-direction-undeclared = stato non dichiarato
moviola-sign-passed = un controllo riuscito
moviola-sign-unfinished = un controllo non concluso
moviola-sign-found = { $found ->
        [one] 1 difetto trovato; nessuno ha dichiarato se è stato chiuso
       *[other] { $found } difetti trovati; nessuno ha dichiarato quanti sono stati chiusi
    }
moviola-sign-closed = { $closed ->
        [one] 1 difetto chiuso
       *[other] { $closed } difetti chiusi
    } su { $found ->
        [one] 1 trovato
       *[other] { $found } trovati
    }
moviola-list-direction = direzione «{ $name }», { $state }
moviola-list-health = andamento del progetto: { $health }

## La legenda sotto il palco (#619): i segni accanto ai momenti, ciascuno con un esempio preso dalla storia. In una riga:
## la scheda, l'elenco e l'aiuto li dicono per esteso.

moviola-legend-closed = { $closed ->
        [one] 1 difetto chiuso su { $found }
       *[other] { $closed } difetti chiusi su { $found }
    }
moviola-legend-found = { $found ->
        [one] 1 difetto, non si sa se chiuso
       *[other] { $found } difetti, non si sa quanti chiusi
    }
moviola-legend-passed = controllo riuscito
moviola-legend-unfinished = controllo non concluso

## `moviola consolidate` (#491): ciò che dice su stderr, con exit 1. Il suo JSON su stdout è il contratto. Un messaggio
## prende al più una variabile: il codice aggiunge il motivo del lettore dopo ": ". Le frasi sono quelle del prototipo.

moviola-error = errore: { $reason }
moviola-unknown-project = progetto sconosciuto o senza cartella: { $project }
moviola-registry-unreadable = registro dei progetti illeggibile ({ $file })
moviola-registry-not-a-list = il registro dei progetti deve essere una lista
moviola-registry-tracker = non riesco a leggere il registro dei progetti: { $reason }
moviola-store-temporary = lo store non può stare in { $folder }: Storage Sense lo svuota
moviola-store-no-folder = nessuna cartella per lo store dell'attività: imposta { $variable }

## `moviola due`, `moviola collect` e `moviola record` (#492): il perché di `due` nel suo JSON, e ciò che dicono su
## stderr, con exit 1. Un messaggio prende al più una variabile: il codice compone le frasi del prototipo, parola per
## parola, unendo i pezzi con ": ", " " o "; ".

moviola-due-manual = richiesta manuale
moviola-due-failed = report failed di #{ $task }
moviola-due-defects = difetti trovati in #{ $task }
moviola-due-stall = stallo: #{ $issue } In corso senza aggiornamenti da
moviola-due-stall-hours = { $hours } ore
moviola-due-rounds = ha { $round } round
moviola-due-cap = tetto { $cap }
moviola-due-daily-cap = tetto giornaliero: uno snapshot è già stato registrato oggi ({ $id })
moviola-due-no-change = nessun delta dall'ultima milestone
moviola-due-end-of-phase = fine fase: chiusa la issue padre { $issues }
moviola-due-changes-since-last = delta dall'ultima milestone
moviola-due-changes-since-start = delta dall'inizio (nessuna milestone)
moviola-due-issues = { $n } issue
moviola-due-reports = { $n } report
moviola-due-commits = { $n } commit
moviola-since-invalid = --since «{ $since }» non è né una milestone di questo progetto né una data (AAAA-MM-GG o ISO)
moviola-issues-unreadable = elenco delle issue illeggibile ({ $file })
moviola-issues-not-a-list = l'elenco delle issue deve essere una lista
moviola-issues-not-objects = ogni voce dell'elenco delle issue deve essere un oggetto
moviola-issues-tracker = non riesco a leggere le issue dalla regia: { $reason }
moviola-not-a-whole-number = non è un numero intero: { $value }
moviola-record-unreadable = non riesco a leggere { $file }
moviola-record-not-json = JSON non valido ({ $reason })
moviola-invalid-record = record non valido:
moviola-problem-not-an-object = deve essere un oggetto
moviola-problem-produced = lo produce la moviola, non va fornito dal cronista
moviola-problem-unknown = campo sconosciuto nello schema v0
moviola-problem-missing = campo obbligatorio mancante
moviola-problem-numeric = campo numerico fornito dal cronista; i numeri li produce la moviola
moviola-problem-url = contiene un URL; i link li produce la moviola (si indicano rif.issue, rif.commit, rif.report)
moviola-problem-too-long = testo troppo lungo ({ $length } caratteri)
moviola-problem-not-a-string = deve essere una stringa
moviola-problem-empty = non può essere vuoto
moviola-problem-not-a-list-of-strings = deve essere una lista di stringhe
moviola-problem-not-a-non-empty-string = deve essere una stringa non vuota
moviola-problem-not-a-list-of-objects = deve essere una lista di oggetti
moviola-problem-issue-numbers = deve essere una lista di numeri di issue (interi positivi)
moviola-problem-duplicate-numbers = numeri duplicati
moviola-problem-commit-hashes = deve essere una lista di hash esadecimali minuscoli (7–40 caratteri)
moviola-problem-no-commit = { $hash } non esiste nel repo del progetto
moviola-problem-report-paths = deve essere una lista di percorsi
moviola-problem-report-outside = «{ $report }» deve stare in .regia/report/ ed essere un .md
moviola-problem-no-report = { $report } non esiste
moviola-problem-one-of = deve essere uno tra { $words }
moviola-problem-string-or-null = deve essere una stringa o null
moviola-problem-slug = slug minuscolo (a-z, 0-9, trattino, max 64) diverso da «principale»
moviola-problem-direction-exists = la direzione «{ $direction }» esiste già
moviola-problem-parent-ids = deve essere una lista di id di milestone
moviola-problem-no-parent = la milestone { $id } non esiste in questo progetto
moviola-problem-duplicate-ids = id duplicati
moviola-problem-no-parents = vuoto, ma il progetto ha già milestone (solo la prima è senza genitori)
moviola-problem-direction-mismatch = con apre_direzione deve coincidere con l'id della direzione che si apre
moviola-problem-no-direction = «{ $direction }» non esiste (si usa «principale», una direzione registrata o apre_direzione)
moviola-problem-not-a-milestone = deve essere l'id di una milestone esistente
moviola-problem-reason-required = obbligatorio quando la direzione è abbandonata o rientrata
moviola-problem-immutable = non si modifica su una direzione esistente (cambiano solo stato e motivo)
moviola-problem-not-an-instant = --ts «{ $ts }» non è un orario ISO 8601
moviola-undo-not-found = milestone { $id } non trovata in
moviola-undo-parent = è genitore di { $children }: annulla prima quelle
moviola-undo-direction-opened = la direzione «{ $direction }» aperta da
moviola-undo-direction-used = è usata da { $users }

## `moviola export`: la storia di un progetto come documento Markdown, le parole del prototipo (`esporta.py`).
## Ogni messaggio è una riga del documento o un suo pezzo; la struttura (`####`, gli elenchi annidati) la scrive il nucleo.
moviola-export-title = # Storia del progetto { $project }
moviola-export-lead = Esportazione dallo store della moviola (`.regia/moviola/`): { $shown } milestone su { $total }, { $directions } direzioni registrate. Generata in modo deterministico, senza modello.
moviola-export-filters = Filtri: { $filters }.
moviola-export-filter-from = dal { $date }
moviola-export-filter-to = al { $date }
moviola-export-filter-direction = direzione `{ $direction }`
moviola-export-how = Come leggerla: le milestone sono i momenti scelti dal cronista, non ogni fatto. I percorsi sono relativi alla cartella del dossier; ciò che su questa macchina manca è segnato «{ $absent }». Le etichette M01, M02… numerano l'intera storia e restano uguali con i filtri. I genitori dicono da quale milestone si discende: più genitori sono una confluenza, un genitore di un'altra direzione è un ramo.
moviola-export-index = ## Indice cronologico
moviola-export-index-empty = Nessuna milestone nel periodo o nella direzione richiesti.
moviola-export-direction = ## Direzione: { $title } (`{ $id }`)
moviola-export-main = Linea principale
moviola-export-implicit = La linea da cui partono le altre: non ha un record in `direzioni.jsonl`.
moviola-export-status = - **Stato:** { $status }
moviola-export-opened-by = - **Aperta da:** { $label } «{ $title }», { $ts }
moviola-export-opened-by-missing = - **Aperta da:** `{ $id }` (non nello store)
moviola-export-reason = - **Motivo:** { $reason }
moviola-export-no-milestone = Nessuna milestone.
moviola-export-when = - **Quando:** { $ts } (UTC)
moviola-export-in-brief = - **In breve:** { $text }
moviola-export-kind = - **Tipo:** { $kind } · **salute:** { $health } · **direzione:** `{ $direction }` · **id:** `{ $id }`
moviola-export-parent = { $label } «{ $title }»
moviola-export-parent-elsewhere = { $label } «{ $title }» (direzione `{ $direction }`)
moviola-export-parent-missing = `{ $id }` (non nello store)
moviola-export-parents = - **Genitori:** { $list }
moviola-export-parents-rejoin = - **Genitori:** { $list } — confluenza
moviola-export-parents-branch = - **Genitori:** { $list } — ramo
moviola-export-no-parents = - **Genitori:** nessuno (inizio della storia)
moviola-export-process = - **Processo:** { $parts }
moviola-export-round = round { $round }
moviola-export-checks = controlli: { $list }
moviola-export-defects = difetti trovati { $found }
moviola-export-defects-closed = difetti trovati { $found }, chiusi { $closed }
moviola-export-issues = - **Issue:** { $list }
moviola-export-commits = - **Commit:** { $list }
moviola-export-reports = - **Report:**
moviola-export-snapshot = - **Snapshot:** { $path }
moviola-export-decisions = - **Decisioni di quel periodo** (puntatori, non copiate):
moviola-export-decision-one = `{ $file }`, riga { $lines } (1 voce, { $when })
moviola-export-decision-many = `{ $file }`, righe { $lines } ({ $n } voci, { $when })
moviola-export-dates = { $first } … { $last }
moviola-export-decisions-after = ## Decisioni dopo l'ultima milestone
## Le parole delle liste chiuse nel documento: in italiano sono quelle dei record (`formats/moviola_v1.toml`).
moviola-export-kind-milestone = milestone
moviola-export-kind-decision = decisione
moviola-export-kind-gate = gate
moviola-export-kind-exception = eccezione
moviola-export-kind-exploration = esplorazione
moviola-export-kind-rejoin = rientro
moviola-export-kind-abandonment = abbandono
moviola-export-health-healthy = in salute
moviola-export-health-at-risk = a rischio
moviola-export-health-waiting-on-owner = in attesa del titolare
moviola-export-status-active = attiva
moviola-export-status-abandoned = abbandonata
moviola-export-status-rejoined = rientrata
## Un riferimento che non è un percorso: le cinque forme del risolutore, come le scrive `rendi` del prototipo.
moviola-export-not-a-path-link = non è un percorso (link)
moviola-export-not-a-path-command = non è un percorso (comando)
moviola-export-not-a-path-location = non è un percorso (sede della macchina)
moviola-export-not-a-path-name-placeholder = non è un percorso (segnaposto <nome>)
moviola-export-not-a-path-placeholder = non è un percorso (segnaposto sconosciuto)
moviola-export-empty = nessuna milestone né direzione in { $folder }
moviola-export-unknown-direction = direzione sconosciuta: { $direction } (note: { $known })
moviola-export-not-a-date = «{ $value }» non è una data (AAAA-MM-GG) né un orario ISO 8601
moviola-export-no-folder = cartella del progetto { $project } non trovata: { $folder }

### The brief: what waits for the owner, what is ready, what runs.

## Shared with the CLI, which prints the same brief.

brief-waiting = Ti aspettano
brief-session = Serve una sessione con te
brief-ready = Pronti da eseguire
brief-in-progress = In corso
brief-by-project = Per progetto
brief-nothing = (niente)
brief-loading = Caricamento del brief…
brief-error = Impossibile leggere il brief: { $reason }
brief-cycle = Task che dipendono l'uno dall'altro in un ciclo: { $reason }
brief-truncated = Dipendenze lette solo in parte: { $reason }

## The CLI's own (#450): the words of each entry of the JSON. The code joins the parts of a line, and what others
## wrote (titles, folders, reasons, prompts) is shown beside these words, never inside them.

brief-blocked-by = bloccato da { $tasks }
brief-parent = padre #{ $n }
brief-codex = Codex: { $warning }
brief-controller-held = Non aperta oggi:
brief-controller-held-why = la chat aperta il { $day } non ha ancora il suo file di chiusura. Chiudila, oppure apri subito la nuova con `{ -product } dailies start --force`.
brief-child-waits = #{ $child } aspetta il padre #{ $parent }, ma l'arco dal figlio al padre chiuderebbe un ciclo, o ne allargherebbe uno già scritto, quindi non conta.
brief-dossier-repo = in { $repo }
brief-dossier-never-pushed = mai inviato
brief-dossier-expected = atteso: aspetta il gate
brief-dossier-clone-site = atteso dove lo dice il registro
brief-dossier-clone-beside = atteso accanto alla cartella del progetto
brief-standup = Standup del { $date }:
brief-standup-done = fatto
brief-standup-checks_failed = controlli falliti
brief-standup-summary_failed = sintesi fallita
brief-standup-script_failed = copione fallito
brief-standup-collection_failed = raccolta fallita
brief-standup-skipped_for_budget = saltato per il budget

## The app's own.

brief-title = Brief
brief-finding = { $n ->
        [0] Niente ti aspetta. Gli agenti proseguono da soli.
        [one] { $n } voce ti aspetta. Comincia da #{ $top }{ $unlocks ->
            [0] .
           *[other] : sblocca { $unlocks } task.
        }
       *[other] { $n } voci ti aspettano. Comincia da #{ $top }{ $unlocks ->
            [0] .
           *[other] : sblocca { $unlocks } task.
        }
    }
brief-updated = Aggiornato alle { $when }
brief-to-daily = Fai i giornalieri
brief-ready-empty = Nessun task pronto.
brief-running-empty = Nessun agente al lavoro.
brief-dossiers = Cartelle dei progetti da sistemare
brief-offtracker = Fuori dal tracker
brief-offtracker-more = … e altre { $n }
brief-offtracker-note = Indizi, non decisioni: alcuni possono essere sbagliati.
# Il titolo di quel blocco nell'app (#619). La riga di comando tiene il suo: brief-offtracker.
brief-forgotten = Possibili dimenticanze
brief-range = { $from }–{ $to } di { $total }
brief-more = Mostra altre
brief-empty = Nessuna decisione in attesa.
brief-empty-done = Hai risposto a tutte.
brief-empty-sessions = Restano solo le voci che chiedono una sessione con te.
brief-done = Fatte oggi
brief-done-choice = { $outcome ->
        [approve] approvata
        [discard] scartata
        [discard_option] scelta { $choice }, per scartare il task
        [discard_words] risposta a parole, per scartare il task
        [defer] rimandata
        [words] risposta a parole
       *[option] scelta { $choice }
    }
brief-done-writing = mando la tua risposta al tracker…
brief-done-written = la tua risposta è sul tracker
brief-done-waiting = in attesa
brief-done-partial = la tua risposta è sul tracker, ma lo stato del task potrebbe non essere cambiato: controllalo lì
brief-done-failed = il tracker non ha confermato la tua risposta: controllala lì
brief-done-declined = non confermata: al tracker non è arrivato niente
brief-done-changed = nel frattempo il task è cambiato, quindi al tracker non è arrivato niente: rileggilo
brief-done-deferred = torna in coda domani
brief-stopped-link = Vedi la console
brief-empty-title = La coda è vuota
brief-empty-body = Agenti al lavoro: { $running }. Task pronti: { $ready }. Quando serve una tua scelta, compare qui con un consiglio.
brief-empty-console = Guarda la console
brief-empty-moviola = Rivedi la moviola
queue-unlocks = sblocca { $n }
queue-chain = catena { $n }
dossier-unpushed = { $n ->
        [one] { $n } commit non inviato
       *[other] { $n } commit non inviati
    }
dossier-noremote = senza remoto
dossier-missing = cartella mancante

## The app's queue, its blocks and their states. What others wrote (titles, projects, reasons, folders) is
## shown next to these words, never inside them.

brief-error-lead = Impossibile leggere il brief:
brief-not-read = Non disponibile.
brief-checking = Sto controllando le cartelle dei progetti e se qualcosa è stato dimenticato…
brief-checking-failed = Impossibile controllare le cartelle dei progetti e se qualcosa è stato dimenticato:
queue-due = entro il { $day }
queue-overdue = scaduto il { $day }
queue-unlocks-total = sblocca { $n } ({ $total } con Inbox e Proposte)
queue-cycle = in ciclo
brief-due-ignored = #{ $n }: la scadenza non è una data valida AAAA-MM-GG, quindi è ignorata:
brief-controller = Dal controller
brief-controller-round = Ultimo giro: { $when }.
brief-controller-stale = Ultimo giro: { $when }. Da allora è fermo, quindi queste informazioni potrebbero essere vecchie.
brief-controller-budget = { $rounds ->
        [one] La quota è sconosciuta da { $rounds } giro: niente parte da solo finché non si legge.
       *[other] La quota è sconosciuta da { $rounds } giri: niente parte da solo finché non si legge.
    }
brief-controller-budget-since = Sconosciuto dal { $when }.
brief-controller-open = Da aprire a mano, oggi:
brief-controller-resume = Fermata, da riprendere a mano:
brief-controller-release = Non la riprendo
brief-controller-release-what = { $others ->
        [no] Dal prossimo giro il controller smette di aspettarla e torna a far partire agenti.
       *[yes] Dal prossimo giro il controller smette di aspettarla, ma resta fermo finché in questo elenco ce n'è un'altra.
    } La chat resta dov'è e non si cancella niente. Se la riapri dopo quel giro e si ferma per un nuovo limite, la ritrovi qui.
brief-controller-release-confirm = Conferma: non la riprendo
brief-controller-release-cancel = Annulla
brief-controller-release-failed = Non è cambiato niente:
brief-controller-released = { $state ->
        [off] Hai detto che non la riprendi. Il controller è fermo: quando lo riaccendi, non la aspetta più.
        [paused] Hai detto che non la riprendi. Il controller è in pausa: quando lo fai ripartire, non la aspetta più.
       *[on] Hai detto che non la riprendi: dal prossimo giro il controller non la aspetta più.
    }
brief-controller-held-next = { $dated ->
        [no] La chat di prima è ancora aperta: manca il suo file di chiusura.
       *[yes] La chat di prima ({ $when }) è ancora aperta: manca il suo file di chiusura.
    } Chiudi quella, poi avvia tu quella di oggi: da sola non si apre.
brief-controller-held-link = Avviala dalle impostazioni
brief-why = Perché
brief-how = Come
brief-where = Dove
brief-prompt = Prompt
brief-session-id = Sessione
brief-resumes = Si può riprendere
dossier-not-repo = la cartella non è la radice di un repo git
dossier-no-upstream = il branch non ha un upstream
dossier-detached = HEAD staccato: nessun branch
dossier-git-failed = git non ha risposto
dossier-on-branch = sul branch

## A task's measure in the app's own words (#949): on the row what it unblocks, and on hover or with a press the rest of what
## the core measures. `$n` is the approved work that waits for the task, directly or through another; `$more` the tasks that
## wait and are not approved yet; `$after` the tasks after this one in the longest chain of tasks that wait one for another,
## which the strip draws (#932). The command line keeps its short words: queue-unlocks, queue-unlocks-total and queue-chain.

brief-unblocks = sblocca { $n } task
brief-unblocks-why = { $n ->
        [one] Un task approvato aspetta questo.
       *[other] { $n } task approvati aspettano questo, direttamente o attraverso un altro.
    }{ $more ->
        [0] {""}
        [one] {" "}Un task in più aspetta, ma non è contato perché non è ancora approvato.
       *[other] {" "}{ $more } task in più aspettano, ma non sono contati perché non sono ancora approvati.
    } I rettangolini accanto a «sblocca» disegnano la fila più lunga di task che aspettano uno dopo l'altro, al massimo otto: il primo, pieno, è questo.
brief-unblocks-later = { $more ->
        [one] sblocca { $more } task non ancora approvato
       *[other] sblocca { $more } task non ancora approvati
    }
brief-unblocks-later-why = { $more ->
        [one] Un task aspetta questo, ma non è ancora approvato.
       *[other] { $more } task aspettano questo, ma nessuno è ancora approvato.
    } I rettangolini accanto a «sblocca» disegnano la fila più lunga di task che aspettano uno dopo l'altro, al massimo otto: il primo, pieno, è questo.
brief-cycle-why = Questo task e altri si aspettano a vicenda, quindi nessuno può partire. Togli sul tracker uno dei legami fra loro.

## What the checks behind «Off the tracker» could not look at (#932), one message a cause: what was skipped, and what may be
## missing from the list below. What the source said is shown under it, as text of others.

brief-unchecked-thresholds = Impossibile leggere i limiti che hai scelto per questi controlli, quindi valgono quelli predefiniti: qui possono comparire più voci del solito, o meno. Per tornare ai tuoi, correggi il file in cui li hai scritti (il nome è qui sotto), poi riapri il brief.
brief-unchecked-checks = Il tracker non ha risposto, quindi nessuno di questi controlli è stato fatto. Qui non compare niente, ma non vuol dire che sia tutto a posto.
brief-unchecked-host = Orca, l'app in cui lavorano i tuoi agenti, non ha risposto, quindi un controllo è saltato. Qui possono mancare i lavori rimasti aperti lì da oltre una settimana senza un task nel tracker.
brief-unchecked-git = Git non è riuscito a leggere le cartelle dei progetti, quindi alcuni dei loro controlli sono saltati. Qui possono mancare file che sembrano contenere una password, cose da fare cancellate dalle note di un progetto e istruzioni degli agenti ancora da aggiornare dopo una decisione più recente.
brief-unchecked-closed-tasks = Impossibile leggere i task chiusi, quindi un controllo è saltato. Qui può mancare ciò che i report lasciano da fare.
brief-unchecked-tag = controllo incompleto
brief-unchecked-project = progetto
brief-unchecked-reason = motivo tecnico:
brief-unchecked-reservations = Impossibile leggere su quali task c'è un agente, quindi un controllo è saltato. Qui possono mancare task in corso rimasti fermi.
brief-unchecked-again = Ricontrollo…
brief-unchecked-still = Ricontrollato alle { $when }: ancora incompleto.

## Why git did not read, when it is one the person can do something about (#954): what to do, under the sentence of the cause.
## The projects it holds for, `$n` of them, are named above it. What git said stays in the closed details.

brief-unchecked-git-program-missing = Il motivo: Git non è su questo computer, o l'app non lo trova. Installalo da git-scm.com, poi premi Riprova.
brief-unchecked-git-program-unconfirmed = Il motivo: l'app non avvia Git finché non confermi che è il programma che ti aspetti. Non l'hai ancora fatto, oppure Git è cambiato da allora, per esempio con un aggiornamento. Confermalo, poi torna qui.
brief-unchecked-git-programs = Apri Impostazioni › Programmi
brief-unchecked-git-not-a-repo = { $n ->
        [one] Il motivo: la cartella di questo progetto non è un repository Git, quindi Git non tiene la cronologia dei suoi file. Se lo era, ripristinala dalla sua copia online. Se non lo è mai stata, apri un terminale nella cartella e scrivi «git init»: i file restano come sono. Poi premi Riprova.
       *[other] Il motivo: le cartelle di questi progetti non sono repository Git, quindi Git non tiene la cronologia dei loro file. Per ciascuna: se lo era, ripristinala dalla sua copia online; se non lo è mai stata, apri un terminale nella cartella e scrivi «git init», e i file restano come sono. Poi premi Riprova.
    }
brief-unchecked-git-remote-silent = { $n ->
        [one] Il motivo: su questo computer c'è solo una parte della cronologia di questo progetto, e l'app non scarica il resto da sola. Apri un terminale nella cartella e scrivi «git fetch --refetch --no-filter»: Git scarica ciò che manca dal repository online, e i file restano come sono. Poi premi Riprova.
       *[other] Il motivo: su questo computer c'è solo una parte della cronologia di questi progetti, e l'app non scarica il resto da sola. Per ciascuno, apri un terminale nella sua cartella e scrivi «git fetch --refetch --no-filter»: Git scarica ciò che manca dal repository online, e i file restano come sono. Poi premi Riprova.
    }
brief-unchecked-details = Dettagli tecnici

### The dailies: the story since last time, then one question at a time.

daily-title = Giornalieri
daily-since = { $n ->
        [one] Dall'ultima volta, le { $when }: novità su { $n } progetto.
       *[other] Dall'ultima volta, le { $when }: novità su { $n } progetti.
    }
daily-start = { $n ->
        [one] Rispondi a { $n } domanda
       *[other] Rispondi a { $n } domande
    }
daily-only-story = Solo il racconto
daily-story = Che cosa è successo
daily-story-empty = Nessuna novità dall'ultima volta.
daily-still = Fermi:
daily-queue = Coda
daily-queue-empty = Nessuna domanda per te oggi.
daily-closed = { $n ->
        [one] { $n } task chiuso
       *[other] { $n } task chiusi
    }
daily-reports = { $n ->
        [one] { $n } report
       *[other] { $n } report
    }
daily-commits = { $n ->
        [one] { $n } commit
       *[other] { $n } commit
    }
report-gate = decisione
report-failed = interrotto
report-done = fatto
report-proposal = proposta
daily-per-project = Per progetto
daily-warnings = Avvisi
daily-warn-dossiers = { $n ->
        [one] { $n } dossier da sistemare.
       *[other] { $n } dossier da sistemare.
    }
daily-warn-off = { $n ->
        [one] { $n } voce fuori dal tracker.
       *[other] { $n } voci fuori dal tracker.
    }
daily-questions = Una domanda alla volta
daily-progress = { $done } su { $total } risposte
daily-position = Domanda { $i } di { $total }
daily-back-story = Torna al racconto
daily-finish = Chiudi qui
daily-end-title = Giornalieri chiusi
daily-end-sub = Decise: { $n }. Restano in coda: { $left }.
daily-to-brief = Vai al brief
daily-end-applied = Applicate
daily-end-none = Nessuna risposta applicata.
daily-end-left = In coda per la prossima volta
daily-end-nothing = Niente: hai svuotato la coda.
daily-end-file = La nota
daily-loading = Leggo il racconto dall'ultima volta…
daily-error-lead = Non sono riuscito a leggere i giornalieri:
daily-since-week = { $n ->
        [one] Ancora nessuna nota dei giornalieri: il racconto parte dal { $date }, sette giorni fa. Novità su { $n } progetto.
       *[other] Ancora nessuna nota dei giornalieri: il racconto parte dal { $date }, sette giorni fa. Novità su { $n } progetti.
    }
daily-story-since = dal { $when }
daily-changed = { $n ->
        [one] { $n } task cambiato
       *[other] { $n } task cambiati
    }
daily-decisions = { $n ->
        [one] { $n } decisione registrata
       *[other] { $n } decisioni registrate
    }
daily-in-brief = In breve:
daily-unread = Non letto:
daily-unread-folder = la sua cartella non è su questo computer.
daily-about = Di che si tratta:
daily-about-none = Né la spec né un report dicono di più.
daily-discussed = da discutere
daily-last = Era l'ultima domanda. Per chiudere i giornalieri, torna al racconto.
daily-col-project = Progetto
daily-col-waiting = Aspetta te
daily-col-ready = Pronti
daily-col-running = In corso
daily-close-title = Chiudi i giornalieri
daily-close = Chiudi e salva la nota
daily-close-note = Il pulsante salva una nota di questi giornalieri, con le tue risposte e ciò che hai lasciato per la prossima volta: su questo computer e, se la cartella delle note ha una copia online, anche lì. Non cambia nessun task e non scrive altri file. La prossima volta «Che cosa è successo» parte da questa nota.
daily-close-file = Nella cartella delle note, come file { $name }: il nome è il minuto in cui hai aperto i giornalieri, in UTC (le { $local } su questo computer). Se la cartella ha una copia online, Git prima porta qui ciò che lì è più recente, poi aggiunge la nota e rimanda la storia della cartella.
daily-close-where = Dove va la nota
daily-close-home = La nota va nella cartella della tua scrivania, e l'app non la trova su questo computer. La scrivania è il posto dell'app per le idee che non sono ancora un progetto. Se la tua è su un altro computer, chiudi i giornalieri lì. Se non ne hai una, scrivi «{ -product }: crea la mia scrivania» a un agente in una chat, poi torna qui.
daily-close-home-first = La nota va nella cartella della tua scrivania, e non ne hai ancora una. È il posto dell'app per le idee che non sono ancora un progetto, e l'app la crea con la tua prima idea. Scrivila, poi torna qui a chiudere i giornalieri.
daily-close-wait = { $n ->
        [one] Una tua risposta sta ancora andando al tracker. Potrai chiudere appena arriva, così la nota la comprende.
       *[other] { $n } tue risposte stanno ancora andando al tracker. Potrai chiudere appena arrivano, così la nota le comprende.
    }
daily-closing = Salvo la nota…
daily-close-failed = La nota non è stata salvata:
daily-read-again = Rileggi i giornalieri
daily-end-commit = Commit
daily-end-pushed = Salvata su questo computer e nella copia online. La prossima volta «Che cosa è successo» parte da questa nota.
daily-end-local = Salvata su questo computer. Non è arrivata alla copia online: { $reason }
daily-end-noremote = Salvata su questo computer. La cartella delle note non è collegata a una copia online, quindi non c'era dove mandarla.
daily-end-nothing-new = Salvata. Git non ha trovato niente di nuovo da registrare.
daily-end-unavailable = Salvata, ma Git non l'ha registrata: { $reason }
daily-end-text = Leggi la nota
daily-new = Apri i prossimi giornalieri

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
        [one] { $n } chiusa
       *[other] { $n } chiuse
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
report-done = done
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
daily-end-file = Il resoconto
daily-loading = Leggo il racconto dall'ultima volta…
daily-error-lead = Non sono riuscito a leggere i giornalieri:
daily-since-week = { $n ->
        [one] Ancora nessuna nota dei giornalieri: il racconto parte dal { $date }, sette giorni fa. Novità su { $n } progetto.
       *[other] Ancora nessuna nota dei giornalieri: il racconto parte dal { $date }, sette giorni fa. Novità su { $n } progetti.
    }
daily-story-since = dal { $when }
daily-changed = { $n ->
        [one] { $n } issue cambiata
       *[other] { $n } issue cambiate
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
daily-last = Era l'ultima domanda. Il racconto e la chiusura sono nella pagina dei giornalieri.
daily-col-project = Progetto
daily-col-waiting = Aspetta te
daily-col-ready = Pronti
daily-col-running = In corso
daily-close-title = Chiusura
daily-close = Chiudi e scrivi la nota
daily-close-note = La chiusura scrive la nota { $name } nel dossier e la committa da sola: non scrive nient'altro. Il nome è il minuto in cui i giornalieri si sono aperti, in UTC (le { $local } su questo computer). Il prossimo racconto parte da lì.
daily-close-home = Su questo computer non c'è un dossier noto, quindi la nota non ha dove andare.
daily-close-wait = { $n ->
        [one] Una decisione è ancora nei suoi secondi o in scrittura. La chiusura la aspetta, così la nota dice che cosa è stato scritto.
       *[other] { $n } decisioni sono ancora nei loro secondi o in scrittura. La chiusura le aspetta, così la nota dice che cosa è stato scritto.
    }
daily-closing = Scrivo la nota…
daily-close-failed = La nota non è stata scritta:
daily-read-again = Rileggi i giornalieri
daily-end-commit = Commit
daily-end-pushed = Scritta, committata da sola e pushata. Il prossimo racconto parte da qui.
daily-end-local = Scritta e committata da sola. Il push non è andato: { $reason }
daily-end-noremote = Scritta e committata da sola. Il dossier non ha dove pusharla.
daily-end-nothing-new = Scritta. Git non ha trovato niente di nuovo da committare.
daily-end-unavailable = Scritta, ma non committata: { $reason }
daily-end-text = La nota com'è scritta
daily-new = Apri i prossimi giornalieri

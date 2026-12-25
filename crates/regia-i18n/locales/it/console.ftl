### The console: the controller, its steps and the quota.

console-title = Console
console-sub-on = Controller acceso. Ultimo passo alle { $when }, prossimo controllo alle { $next }. Agenti al lavoro: { $running }.
console-sub-off = Controller fermo: nessun passo parte finché non lo accendi. Gli agenti già partiti finiscono.
console-project = Apri il Project
console-start = Accendi il controller
console-stop = Ferma il controller
console-steps = Passi di oggi
console-steps-empty = Nessun passo oggi.
console-col-when = Quando
console-col-project = Progetto
console-col-outcome = Esito
console-col-what = Che cosa
outcome-dispatched = lanciato
outcome-gate = decisione
outcome-idle = in attesa
outcome-failed = interrotto
console-workers = Agenti al lavoro
console-workers-empty = Nessun agente al lavoro.
console-steps-ended = { $n ->
    [one] Finiti negli ultimi sette giorni: { $n } agente
   *[other] Finiti negli ultimi sette giorni: { $n } agenti
}
console-steps-ended-more = … e altri { $n }
console-watch = Guarda
console-budget = Quota
console-budget-five = Finestra di 5 ore
console-budget-week = Settimana
console-budget-reset = riparte { $when }
console-policy = Sopra il { $pct } % della finestra di 5 ore nessun avvio automatico.
console-locks = Lock
console-locks-empty = Nessun lock attivo.
console-locks-until = fino alle { $when }
console-log = Registro
console-log-empty = Registro vuoto.

## The controller in the app (#481): its native questions and its icon in the notification area.

console-confirm-title = { -product }: il controller
console-confirm-start = Accendere il controller? Ogni { $minutes } minuti cerca del lavoro e avvia un passo per ogni progetto che ne ha, finché non lo metti in pausa o lo spegni.
console-confirm-resume = Riprendere il controller? Il prossimo giro parte adesso, se nessun altro controller tiene il lock.
console-confirm-round = Fare un giro adesso? Se un progetto ha del lavoro, parte un passo.
console-permission-mode = I worker partono senza chiedere approvazioni e senza sandbox: possono leggere e modificare ogni file che il tuo utente può toccare, eseguire qualunque programma e usare la rete.
console-permission-flags = In termini tecnici: { $flags }.
console-consent-first = È la prima accensione del controller su questo computer: confermando, dai il consenso a questa modalità dei permessi. Se la modalità cambia, l'app lo chiede di nuovo.
console-close-told = La finestra si chiude e il controller continua nell'area di notifica. Per fermarlo, scegli «Esci» dal menu della sua icona.
console-tray-open = Apri
console-tray-pause = Pausa
console-tray-resume = Riprendi
console-tray-quit = Esci

## La schermata della console (#481): lo stato del controller e i suoi pulsanti, la quota, i passi, i lock, i progetti
## e il registro, in parole semplici. Una parola del controller che il catalogo non conosce resta come il controller l'ha scritta.

console-state = { $state ->
    [on] Acceso: un giro ogni { $minutes } minuti.
    [paused] In pausa: nessun giro parte finché non lo riprendi.
    [blocked] Non partito: un altro controller tiene il lock.
    [failed] Fermato da un errore.
   *[off] Spento: nessun giro parte finché non lo accendi.
}
console-state-label = Controller
console-stopping = Finisce il giro in corso, poi si ferma.
console-round-running = È in corso un giro.
console-blocked-by = Lock tenuto da:
console-error-lead = Che cosa è successo:
console-pause = Pausa
console-resume = Riprendi
console-round = Fai un giro
console-acting = In attesa della tua risposta nella finestra di sistema…
console-act-failed = Il controller non ha risposto:
console-consent-given = Hai dato il consenso a questa modalità dei permessi il { $when }.
console-consent-missing = Nessun consenso per ora: ti verrà chiesto alla prima accensione.
console-mode = Modalità dei permessi dei worker
console-agent = I passi usano:
console-close-note = Mentre il controller è acceso o in pausa, chiudere la finestra non lo ferma: l'app resta nell'area di notifica.
console-loading = Caricamento della console…
console-error = Impossibile leggere la console:
console-updated = Aggiornata alle { $when }
console-budget-not-measured = non misurata
console-budget-probe-off = Il rilevamento dell'uso è spento nelle impostazioni degli agenti, quindi non si misura niente.
console-budget-left = { $left } % rimasto
console-budget-reset-in = riparte alle { $when }, fra { $in }
console-budget-not-open = non ancora iniziata: parte con il primo messaggio
console-budget-unknown = sconosciuta:
console-budget-reading = Caricamento della quota…
console-budget-error = Impossibile leggere la quota:
console-budget-plan = piano { $plan }
console-steps-col-agent = Agente
console-steps-col-state = Stato
console-steps-col-started = Partito
console-lock-state = { $state ->
    [held] tenuto
    [expired] scaduto
    [busy] occupato in questo momento
    [unreadable] illeggibile
   *[free] libero
}
console-lock-controller = il lock del controller
console-lock-expires = scade fra { $in }
console-projects = Progetti
console-projects-empty = Ancora nessun progetto.
console-projects-reading = Caricamento dei progetti…
console-projects-error = Impossibile leggere i progetti:
console-dossier-ok = tutto in ordine
console-project-last = Ultimo giro: { $what }
dossier-branch-not-pushed = un branch di un worker non inviato
dossier-product-without-clone = un repository di prodotto non clonato su questo computer
console-log-filter = Mostra
console-log-all = Tutto
console-log-controller = Giri del controller
console-log-you = Le tue azioni
console-log-failures = { $n ->
    [one] 1 fallimento
   *[other] { $n } fallimenti
}
console-log-failures-only = Solo i fallimenti
console-log-everything = Tutto
console-log-more = Giri precedenti
console-log-details = Dettagli
console-log-none = Niente da mostrare con questo filtro.
console-log-round = Giro { $round }
console-log-by-controller = controller
console-log-by-you = tu
console-decision = { $name ->
    [launch] Ha avviato un passo.
    [no_launch] Nessun passo avviato.
    [precheck_broken] Il precheck non è riuscito: non è partito niente.
    [idle] Niente da fare.
    [error] Il precheck ha risposto con un errore: non è partito niente.
    [unexpected_exit] Il precheck si è interrotto in modo inatteso: non è partito niente.
    [incoherent] La risposta del precheck non tornava: non è partito niente.
    [truncated] La risposta del precheck è arrivata tagliata: non è partito niente.
    [resumed] Ha ripreso una sessione ferma.
    [resume_error] Impossibile riprendere una sessione.
    [suspended] In attesa: una sessione è sospesa finché la sua quota non riparte.
    [to_resume] In attesa: una sessione ferma la riprendi tu.
   *[other] Il giro è finito, nelle parole del controller:
}
console-round-failed = Il giro non è riuscito:
console-round-wakeup = Giro subito dopo il risveglio del computer.
console-round-budget = Impossibile leggere la quota: niente parte da solo finché non si legge.
console-why = Perché:
console-reason = { $name ->
    [new_activity-ready] ci sono task pronti
    [new_activity-reports] sono arrivati report nuovi
    [new_activity-answers] hai risposto a una decisione
    [new_activity-inbox] ci sono idee nuove nell'Inbox
    [new_activity-leases] alcune prenotazioni di task sono scadute
    [new_activity-backlog] ci sono idee da trasformare in proposte
    [new_activity-silent_workers] un worker tace
    [idle-no_event] niente di nuovo dall'ultimo giro
    [idle-busy] un passo è già in corso
    [idle-wip_limit] i progetti sono al limite del lavoro in corso
    [idle-budget] la quota ha passato il limite degli avvii automatici
    [idle-proposals_exhausted] il limite delle proposte è raggiunto
    [idle-waiting_on_owner] tutto aspetta te
    [idle-work_in_progress] c'è lavoro in corso
    [terminal_state-objective_done] l'obiettivo è fatto
    [terminal_state-stall] il progetto è in stallo
    [error-tracker] il tracker non ha risposto: il computer può essere offline
    [error-runtime] il runtime non è riuscito
    [error-unreadable] un file non si è potuto leggere
    [error-internal] un errore interno
   *[other] nelle parole del controller
}
console-row-action = { $name ->
    [launched] passo avviato
    [skipped_alive] saltato: il suo passo è ancora in corso
    [skipped_suspended] saltato: sospeso
    [postponed] rinviato: il giro ha raggiunto il suo limite di passi
    [launch_error] l'avvio non è riuscito
   *[other] nelle parole del controller
}
console-step-state = { $name ->
    [launched] in corso
    [alive] in corso
    [finished] finito
    [suspended] sospeso finché la sua quota non riparte
    [resuming] in ripresa
    [to_resume] fermato, da riprendere a mano
   *[other] nelle parole del controller
}
console-journal = { $action ->
    [start] Hai acceso il controller.
    [pause] Hai messo in pausa il controller.
    [resume] Hai ripreso il controller.
    [stop] Hai spento il controller.
    [round] Hai chiesto un giro.
   *[quit] Hai chiuso l'app.
}
console-journal-outcome = { $outcome ->
    [not_confirmed] Non confermato: non è partito niente.
    [blocked] Un altro controller teneva il lock: non è partito niente.
    [not_now] Non possibile in quello stato.
    [failed] Non è riuscito:
   *[done] Fatto.
}
console-journal-consent = Hai dato anche il consenso alla modalità dei permessi.

## The sessions the app opened (#478, #439/D24): «Watch» shows the one at work, and offers no second one.

console-sessions = Sessioni aperte da qui
console-sessions-empty = Nessuna sessione aperta da qui.
console-session-open-label = Apri una sessione sul task #
console-session-open = Apri

## Gli avvii che il controllo dei programmi confermati ha rifiutato da quando l'app è partita.
console-refused = Avvii rifiutati
console-refused-lead = I programmi che l'app ha fermato perché non confermati, da quando è partita, l'ultima volta per ciascuno. Non sono partiti, e chi li aveva chiesti è andato avanti senza: per esempio un passo partito con claude -p al posto di Orca.
console-refused-row = { $program }: rifiutato il { $time }, { $why }.
console-refused-programs = Confermalo nell'area dei programmi

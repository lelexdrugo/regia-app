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
console-watch = Guarda
console-budget = Quota
console-budget-five = Finestra di 5 ore
console-budget-week = Settimana
console-budget-reset = riparte { $when }
console-policy = Sopra il { $pct } % della finestra di 5 ore nessun avvio automatico.
console-locks = Lock
console-locks-empty = Nessun passo aperto.
console-locks-until = fino alle { $when }
console-log = Registro
console-log-empty = Registro vuoto.

## The controller in the app (#481): its native questions and its icon in the notification area.

console-confirm-title = { -product }: il controller
console-confirm-start = Accendere il controller? Fa un giro ogni { $minutes } minuti e avvia un passo per ogni progetto con del lavoro, finché non lo metti in pausa o lo spegni.
console-confirm-resume = Riprendere il controller? Il prossimo giro parte adesso, se nessun altro controller tiene il lock.
console-confirm-round = Fare un giro adesso? Se un progetto ha del lavoro, parte un passo.
console-permission-mode = I worker partono senza chiedere approvazioni e senza sandbox: possono leggere e modificare ogni file che il tuo utente può toccare, eseguire qualunque programma e usare la rete.
console-permission-flags = In termini tecnici: { $flags }.
console-consent-first = È la prima accensione del controller su questo computer: il tuo sì resta come consenso a questa modalità dei permessi. Se la modalità cambia, l'app lo chiede di nuovo.
console-close-told = La finestra si chiude e il controller continua: è l'icona nell'area di notifica. Per fermarlo, scegli «Esci» dal menu di quell'icona.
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
console-stopping = Finisce il giro in corso, poi rilascia il lock.
console-round-running = È in corso un giro.
console-blocked-by = Chi tiene il lock:
console-error-lead = Che cosa è successo:
console-pause = Pausa
console-resume = Riprendi
console-round = Fai un giro
console-acting = Aspetto la tua risposta nella finestra del sistema…
console-act-failed = Il controller non ha risposto:
console-consent-given = Hai dato il consenso a questa modalità dei permessi il { $when }.
console-consent-missing = Nessun consenso per ora: la prima accensione lo chiede, in una finestra del sistema.
console-mode = La modalità dei permessi dei worker
console-agent = L'agente dei passi:
console-close-note = Mentre il controller è acceso o in pausa, chiudere la finestra non lo ferma: l'app resta nell'area di notifica.
console-loading = Leggo la console…
console-error = La console non si è letta:
console-updated = Aggiornata alle { $when }
console-budget-not-measured = non misurata
console-budget-probe-off = Le sonde dell'uso sono spente nelle impostazioni degli agenti: non si chiede niente, quindi non si misura niente.
console-budget-left = { $left } % rimasto
console-budget-reset-in = riparte alle { $when }, fra { $in }
console-budget-not-open = non aperta: parte con il primo messaggio
console-budget-unknown = sconosciuta:
console-budget-reading = Leggo la quota…
console-budget-error = La quota non si è letta:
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
console-projects-empty = Nessun progetto conosciuto per ora.
console-projects-reading = Leggo i dossier…
console-projects-error = I dossier non si sono letti:
console-dossier-ok = dossier in ordine
console-project-last = L'ultimo giro: { $what }
dossier-branch-not-pushed = un branch di worker non pushato
dossier-product-without-clone = un prodotto senza clone qui
console-log-filter = Mostra
console-log-all = Tutto
console-log-controller = I giri del controller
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
    [no_launch] Non ha avviato passi.
    [precheck_broken] Il precheck si è rotto: non è partito niente.
    [idle] Niente da fare.
    [error] Il precheck ha risposto con un errore: non è partito niente.
    [unexpected_exit] Il precheck è finito come non doveva: non è partito niente.
    [incoherent] La risposta del precheck non tornava: non è partito niente.
    [truncated] La risposta del precheck è arrivata tagliata: non è partito niente.
    [resumed] Ha ripreso una sessione ferma.
    [resume_error] Una ripresa non è riuscita.
    [suspended] Aspetta: una sessione è sospesa finché la sua quota non riparte.
    [to_resume] Aspetta: una sessione ferma la riprendi tu.
   *[other] Il giro è finito, nelle parole del controller:
}
console-round-failed = Il giro non è riuscito:
console-round-wakeup = Al ritorno da una sospensione del computer: subito un giro.
console-round-budget = La quota non si è letta: niente parte da solo finché non si legge.
console-why = Perché:
console-reason = { $name ->
    [new_activity-ready] ci sono task pronti
    [new_activity-reports] sono arrivati report nuovi
    [new_activity-answers] hai risposto a una decisione
    [new_activity-inbox] ci sono idee nuove nell'Inbox
    [new_activity-leases] alcune lease sono scadute
    [new_activity-backlog] ci sono idee da formulare
    [new_activity-silent_workers] un worker tace
    [idle-no_event] niente di nuovo dall'ultimo giro
    [idle-busy] un passo è già in corso
    [idle-wip_limit] i progetti sono al limite del lavoro in corso
    [idle-budget] la quota ha passato la soglia degli avvii automatici
    [idle-proposals_exhausted] il tetto delle proposte è raggiunto
    [idle-waiting_on_owner] tutto aspetta te
    [idle-work_in_progress] c'è lavoro in corso
    [terminal_state-objective_done] l'obiettivo è fatto
    [terminal_state-stall] il progetto è in stallo
    [error-tracker] il tracker non ha risposto: il computer può essere offline
    [error-runtime] il runtime non è riuscito
    [error-unreadable] un file non si è letto
    [error-internal] un errore interno
   *[other] nelle parole del controller
}
console-row-action = { $name ->
    [launched] passo avviato
    [skipped_alive] saltato: il suo passo è ancora vivo
    [skipped_suspended] saltato: sospeso
    [postponed] rinviato: il giro ha raggiunto il suo limite di passi
    [launch_error] l'avvio non è riuscito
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
console-journal-consent = Con questo, il tuo consenso alla modalità dei permessi.

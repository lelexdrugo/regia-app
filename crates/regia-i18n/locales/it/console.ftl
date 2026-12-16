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

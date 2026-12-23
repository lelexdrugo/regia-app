### Settings.

settings-title = Impostazioni: { $area }
settings-saved = Salvato.
settings-saved-fallback = Salvato. Il ripiego ora è { $service }, perché un servizio non può fare da ripiego a sé stesso.
settings-services-quota-line = { $service } ha usato il { $pct } % della finestra di 5 ore: oltre il 75 % nessun avvio automatico, e parte il ripiego.
settings-services-running = Vale dal prossimo avvio: gli agenti già al lavoro finiscono con il servizio con cui sono partiti.
settings-area-services = Servizi di agenti
settings-area-general = Generali
settings-area-github = GitHub
settings-area-projects = Progetti
settings-area-about = Informazioni
settings-services-lead = Il principale è il servizio che l'orchestratore fa partire. Il ripiego parte quando il principale non risponde entro la scadenza.
settings-services-legend = Scegli il servizio principale
settings-services-make = Rendi { $service } il servizio principale
settings-services-principal = principale
settings-services-status-ready = pronto
settings-services-status-noauth = accesso da fare
settings-services-status-missing = non installato
settings-services-install = Installalo per poterlo scegliere.
settings-services-login = Lancia { $cli } e accedi.
settings-services-quota = { $service } è oltre la soglia: adesso partirebbe il ripiego.
settings-services-fallback = Ripiego
settings-services-fallback-none = Nessuno: mi fermo e te lo dico
settings-services-fallback-none-short = nessuno
settings-services-fallback-help = Parte se il principale non risponde o ha superato il 75 % della finestra di 5 ore.
settings-services-timeout = Scadenza
settings-services-timeout-help = Vale anche per la revisione con un altro modello.
settings-services-produces = Che cosa cambia
settings-services-sentence = L'orchestratore farà partire { $principal }. Se dopo { $min } minuti non risponde, passa a { $fallback }.
settings-services-sentence-none = Nessun servizio è pronto: gli orchestratori non possono partire.
settings-services-skill = La skill legge questa scelta: gli agenti non hanno i nomi dei servizi scritti nel testo.
settings-jobs = Chi fa che cosa
settings-jobs-orchestrator = Orchestratore
settings-jobs-writing = Scrittura e codice
settings-jobs-review = Revisione con un altro modello
settings-jobs-principal = il principale
settings-jobs-other = un servizio diverso dallo scrittore
settings-language = Lingua
settings-language-help = Vale per l'app e per la CLI. Gli agenti rispondono nella tua lingua.
settings-density = Densità
settings-density-compact = Compatta
settings-density-comfortable = Comoda
settings-look = Aspetto
settings-look-help = Scuro per le stanze in penombra; Chiaro per la luce del giorno.
dir-montaggio = Scuro
dir-foglio = Chiaro
dir-nero = Nero
settings-github-account = Account
settings-github-account-help = L'accesso è quello di gh su questa macchina.
settings-github-ok = connesso
settings-github-tracker = Tracker
settings-github-tracker-help = Il repo delle issue e il Project degli stati.
settings-github-private = Privato
settings-github-plan = Controllo del tracker
settings-github-plan-help = Rilegge che cosa esiste e che cosa manca. Non scrive niente senza chiederlo.
settings-github-recheck = Ricontrolla il tracker
settings-projects-name = Progetto
settings-projects-folder = Cartella
settings-projects-wip = Worker in parallelo
settings-about-version = Versione
settings-about-network = Rete
settings-about-network-help = L'app parla solo con GitHub e con i servizi che hai scelto.

## The shell of #475: the three directions, and a save that did not happen.

settings-save-failed = Impossibile salvare: { $reason }

## Apri all'accesso (#481).

settings-login = Apri all'accesso
settings-login-on = Apri { -product } quando accedo

## Updates, from the settings (#812): the round the app runs at start, run now.

settings-updates = Aggiornamenti
settings-updates-help = Versione { $version }
settings-updates-check = Cerca aggiornamenti
settings-updates-checking = Ricerca di aggiornamenti…
settings-updates-current = Hai l'ultima versione.
settings-updates-busy = Ricerca di aggiornamenti già in corso…
settings-updates-unavailable = Questa copia di { -product } non può cercare aggiornamenti.
settings-updates-failed = Impossibile cercare aggiornamenti. Riprova più tardi.
settings-updates-ready = { -product } { $version } è pronta da installare.

## What happens to the tabs of the steps and the workers in Orca at the end of their work (#478, R06): shown only with Orca.

settings-host-tabs = A fine lavoro, in Orca
settings-host-tabs-help = Per i worker dei task che finiscono da ora in poi: una scheda chiusa lascia com'erano il suo worktree e il suo branch.
settings-host-tabs-keep_open = Tieni aperte le schede, con il loro transcript
settings-host-tabs-close = Chiudi le schede

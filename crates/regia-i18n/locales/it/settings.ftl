### Settings.

settings-title = Impostazioni: { $area }
settings-saved = Salvato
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
settings-density-help = Compatta mostra di più su uno schermo; comoda è più ariosa, per chi la apre di rado.
settings-density-compact = Compatta
settings-density-comfortable = Comoda
settings-look = Aspetto
settings-look-help = La sala è scura; il foglio serve di giorno, con molta luce.
dir-montaggio = Sala
dir-foglio = Foglio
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

settings-look-help-three = La sala è scura e calda, ed è quella di serie; il foglio serve di giorno, con molta luce; il nero è nero puro, con tratti bianchi.
settings-save-failed = Non salvato: { $reason }
settings-language-help-app = Vale subito per l'app, senza ricaricare. La riga di comando segue ancora la lingua del sistema.

## Apri all'accesso (#481).

settings-login = Apri all'accesso
settings-login-help = Il sistema apre l'app quando accedi. Non accende il controller: per quello serve il tuo consenso nella console.
settings-login-on = Apri l'app quando accedo

## Updates, from the settings (#812): the round the app runs at start, run now.

settings-updates = Aggiornamenti
settings-updates-help = Questa è la versione { $version }. Gli aggiornamenti arrivano dalle release pubbliche dell'app su GitHub, senza bisogno di un account, e niente si installa finché non dici di sì.
settings-updates-check = Cerca aggiornamenti
settings-updates-checking = Controllo in corso…
settings-updates-current = È l'ultima versione.
settings-updates-declined = Non installato. L'app lo chiede di nuovo al prossimo avvio.
settings-updates-installed = Installato: l'app riparte.
settings-updates-busy = Un controllo è già in corso.
settings-updates-unavailable = Questa build non si aggiorna da sola.
settings-updates-failed = Controllo non riuscito: { $reason }

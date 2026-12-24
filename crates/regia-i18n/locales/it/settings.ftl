### Settings.

settings-title = Impostazioni: { $area }
settings-saved = Salvato.
settings-saved-fallback = Salvato. Il ripiego ora è { $service }, perché un servizio non può fare da ripiego a sé stesso.
settings-services-quota-line = { $service } ha usato il { $pct } % della sua finestra di 5 ore.
settings-services-running = Vale dal prossimo avvio: gli agenti già al lavoro finiscono con il servizio con cui sono partiti, e un controller già acceso tiene il suo finché non lo spegni e lo riaccendi.
settings-area-services = Servizi di agenti
settings-area-general = Generali
settings-area-github = GitHub
settings-area-projects = Progetti
settings-area-about = Informazioni
settings-services-lead = Il principale è il servizio che fa girare l'orchestratore, la scrittura e il codice. La revisione con un altro modello va a un servizio diverso da chi ha scritto.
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
settings-language-help = Vale per l'app. La CLI segue la lingua del sistema.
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

## The agents' services, and the levers of projects and budget: the principal changes after the system's
## confirmation, whose summary the core writes; the levers write what the CLI writes.

settings-area-budget = Budget
settings-areas = Aree delle impostazioni
settings-loading = Lettura…
settings-services-disabled = non attivo
settings-services-enabled-help = Solo un servizio attivo nelle impostazioni degli agenti può fare da principale.
settings-services-usage = { $used } % della finestra di 5 ore usato
settings-services-usage-off = uso non misurato
settings-services-usage-unknown = uso non letto
settings-services-probes-off = Le sonde dell'uso sono spente: la quota non si misura e non parte nessuna chiamata. Si accendono nelle impostazioni degli agenti, con il tuo consenso.
settings-services-error = Le impostazioni degli agenti non si leggono: { $reason }. Finché non le correggi a mano, il principale non si cambia da qui.
settings-services-threshold = Oltre il { $pct } % della finestra di 5 ore di Claude non parte nessun lavoro automatico, qualunque sia il principale.
settings-services-apply = Rendi { $service } il principale
settings-services-confirm-note = Prima del cambio il sistema ti chiede conferma, con questo riepilogo.
settings-services-changed = Il principale ora è { $service }.
settings-jobs-now = Adesso
settings-jobs-after = Con { $service }
settings-jobs-code = Codice
settings-jobs-fallback = Ripiego della revisione
settings-jobs-fallback-after = { $service }, dopo { $minutes } minuti
settings-jobs-degraded = { $service }, in un contesto pulito
settings-projects-lead = Il cambio riscrive il registro dell'Obiettivo del progetto e lo commenta con il prima e il dopo, come fa la CLI.
settings-projects-priority = Priorità
settings-projects-priority-help = 1 è la prima.
settings-projects-wip-help = Da 1 a 10.
settings-projects-save = Salva
settings-projects-save-project = Salva le leve di { $project }
settings-projects-saved = Salvato: { $changes }.
settings-projects-unchanged = Niente da cambiare: i valori erano già questi.
settings-projects-warning = Salvato, ma il commento sull'Obiettivo non è partito: { $reason }
settings-projects-failed = Non salvato: { $reason }
settings-projects-error = I progetti non si leggono: { $reason }
settings-projects-empty = Nessun progetto ha un Obiettivo aperto.
settings-budget-lead = Le soglie e gli interruttori della politica di budget su questa macchina. Un cambio scrive lo stesso file della CLI e si toglie con un clic.
settings-budget-automatic = Soglia del lavoro automatico
settings-budget-automatic-help = Oltre questa quota della finestra di 5 ore di Claude non parte nessun lavoro automatico.
settings-budget-backfill-on = Il riempimento ha una soglia sua
settings-budget-backfill = Soglia del riempimento
settings-budget-backfill-help = I passi mossi solo da idee nuove o dall'arretrato partono sotto questa soglia, che non supera quella del lavoro automatico.
settings-budget-caps-on = Tetti delle Proposte
settings-budget-open = Proposte aperte per progetto
settings-budget-new = Proposte nuove in 7 giorni
settings-budget-expiry = Durata del cambio
settings-budget-expiry-keep = Come adesso
settings-budget-expiry-never = Senza scadenza
settings-budget-expiry-12h = 12 ore
settings-budget-expiry-1d = 1 giorno
settings-budget-expiry-3d = 3 giorni
settings-budget-expiry-7d = 7 giorni
settings-budget-note = Nota
settings-budget-note-help = Perché, per chi rilegge la politica dopo.
settings-budget-save = Salva le leve
settings-budget-reset = Torna ai valori di base
settings-budget-failed = Non salvato: { $reason }
settings-budget-error = La politica non si legge: { $reason }
settings-budget-source-file = Valori di base: il file della politica del dossier.
settings-budget-source-default = Valori di base: quelli del prodotto.
settings-budget-file-unreadable = Il file della politica non si legge ({ $reason }): valgono i valori del prodotto.
settings-budget-override-until = Cambio attivo fino al { $until }.
settings-budget-override-unbounded = Cambio attivo, senza scadenza.
settings-budget-override-expired = Il cambio è scaduto: valgono i valori di base.
settings-budget-override-ignored = Il cambio non si applica: { $reason }
settings-budget-override-unreadable = Il cambio non si legge: { $reason }
settings-budget-override-none = Nessun cambio: valgono i valori di base.
settings-budget-override-note = Nota: { $note }
settings-budget-drain = Lo scodamento è acceso nel file della politica.
settings-budget-quota-unread = Le sonde hanno il tuo consenso, ma l'uso di Claude non è stato letto.
settings-budget-quota = { $service }: { $used } % usato, { $left } % rimasto nella finestra di 5 ore.
settings-principal-confirm-title = Cambiare il servizio principale?
settings-principal-confirm-lead = { $service } diventa il servizio principale, al posto di { $before }.
settings-principal-confirm-jobs = I passi dell'orchestratore vanno a { $orchestrator }, la scrittura a { $writing }, il codice a { $code }; la revisione con un altro modello va a { $review }.
settings-principal-confirm-degraded = Con un solo servizio attivo, la revisione gira su { $service }, in un contesto pulito.
settings-principal-confirm-fallback = Oltre la sua scadenza di { $minutes } minuti, la revisione passa a { $fallback }, come adesso.
settings-principal-confirm-fallback-changed = Oltre la sua scadenza di { $minutes } minuti, la revisione ora passa a { $fallback }, non più a { $before }.
settings-principal-confirm-quota = { $service } ha usato il { $used } % della sua finestra di 5 ore.
settings-principal-confirm-quota-off = Le sonde dell'uso sono spente: la quota di { $service } non si misura.
settings-principal-confirm-quota-unknown = L'uso di { $service } non è stato letto.
settings-principal-confirm-threshold = Oltre il { $pct } % della finestra di 5 ore di Claude non parte nessun lavoro automatico, qualunque sia il principale.
settings-principal-confirm-agents = Gli agenti già al lavoro finiscono con il servizio con cui sono partiti; un controller già acceso tiene { $before } finché non lo spegni e lo riaccendi.
settings-principal-confirm-question = Vuoi cambiare il principale?
settings-principal-declined = Il principale non è cambiato: il sistema non ha avuto conferma.

## I programmi che l'app avvia, come li ha confermati il titolare (modello delle minacce T06): la loro area delle
## impostazioni, la domanda del sistema, il cui testo lo scrive il nucleo, e i rifiuti che mostra la console.
settings-area-programs = Programmi
settings-programs-lead = L'app avvia questi programmi per te, e il controller li avvia per i suoi worker. Ognuno parte solo dal percorso, e con il file, che hai confermato: un programma in un percorso nuovo, o un file nuovo nello stesso percorso (come dopo un aggiornamento), aspetta la tua conferma.
settings-programs-name = Programma
settings-programs-path = Percorso
settings-programs-state = Stato
settings-programs-confirmed = Confermato
settings-programs-to-confirm = Da confermare
settings-programs-not-found = Non trovato
settings-programs-change-new = mai confermato
settings-programs-change-moved = un percorso nuovo; quello confermato era { $from }
settings-programs-change-replaced = lo stesso percorso con un file nuovo, come dopo un aggiornamento
settings-programs-refused = Rifiutato il { $time }: non è partito.
settings-programs-confirm = Conferma…
settings-programs-confirm-help = La finestra del sistema elenca tutti i programmi da confermare. Finché non dici sì non partono, e il resto dell'app va avanti.
settings-programs-nothing = Tutti i programmi trovati sono confermati.
settings-programs-unreadable = Il file delle conferme non si legge, quindi si chiede di nuovo tutto.
settings-programs-error = I programmi non si leggono: { $reason }
settings-programs-no-folder = Questo computer non ha una cartella di configurazione, quindi la conferma non si può conservare.
settings-programs-declined = Nessuna conferma: il sistema non ha avuto un sì.
settings-programs-question-title = Programmi da confermare
settings-programs-question-intro = { -product } avvia questi programmi per te. Conferma che sono quelli che ti aspetti:
settings-programs-question-item = • { $program }: { $path } ({ $change })
settings-programs-question-missing = Non trovati su questo computer: { $programs }.
settings-programs-question-after = Se dici no, questi programmi non partono; puoi confermarli più tardi in Impostazioni › Programmi.
settings-programs-console-title = Programmi rifiutati
settings-programs-console-item = { $program } non è partito alle { $time }: { $path }, { $change }.
settings-programs-console-help = Partono quando li confermi in Impostazioni › Programmi.

## L'area GitHub, in sola lettura: l'account con cui gh è entrato, e il tracker della configurazione.
settings-github-lead = L'account con cui l'app lavora su GitHub, attraverso gh, e il tracker su cui lavora. Qui si leggono: li cambiano gh e il setup della regia.
settings-github-reading = Leggo l'account di gh…
settings-github-signed-in = gh è entrato come { $login }.
settings-github-signed-out = gh non è entrato su questo computer: lancia gh auth login in un terminale.
settings-github-refused = GitHub ha rifiutato l'accesso di gh, forse scaduto o revocato: lancia di nuovo gh auth login.
settings-github-missing = gh non è su questo computer: l'area dei programmi dice dove l'app l'ha cercato.
settings-github-unconfirmed = gh non è confermato, quindi l'app non lo avvia: confermalo nell'area dei programmi.
settings-github-late = gh non ha risposto entro { $seconds } secondi. Va avanti da solo: leggi di nuovo fra poco.
settings-github-failed = gh non ha detto con quale account lavora.
settings-github-retry = Leggi di nuovo
settings-github-programs = Apri l'area dei programmi
settings-github-repo = L'app lavora sul tracker { $repo }.
settings-github-project = Il suo Project, di cui l'app non conosce il titolo: { $url }
settings-github-not-configured = Su questo computer non c'è un tracker configurato: lo scrive il setup della regia.
settings-github-unreadable = La configurazione del tracker non si legge: { $reason }
settings-github-error = L'area GitHub non si legge: { $reason }

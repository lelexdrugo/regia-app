### The keyboard help and the glossary.

keys-title = Tastiera
words-title = Glossario
words-gate-term = Gate
words-gate = Una decisione che passa sempre da te: il lavoro si ferma finché non rispondi.
words-chain-term = Catena
words-chain = La fila più lunga di task che aspettano uno dopo l'altro, a partire da quello che vedi. Nel brief la striscia accanto a un task è lunga quanto la sua catena, e accende un fotogramma per ogni task approvato che aspetta.
words-unblocks-term = Sblocca
words-unblocks = Quanti task approvati aspettano quello che vedi, direttamente o attraverso un altro.
words-moviola-term = Moviola
words-moviola = La storia dei progetti su una linea del tempo. Il nome viene dalla macchina con cui si rivede la pellicola.
words-dailies-term = Giornalieri
words-dailies = La rassegna quotidiana: che cosa è successo, poi le domande una alla volta.
words-dossier-term = Dossier
words-dossier = La cartella di un progetto, con il suo repo.
words-offtracker-term = Fuori dal tracker
words-offtracker = Impegni scritti altrove che sembrano non avere un task nel tracker. Sono indizi, e possono essere sbagliati.
words-orchestrator-term = Orchestratore
words-orchestrator = L'agente che ripianifica un progetto e fa partire gli altri.
words-controller-term = Controller
words-controller = La parte che ogni tanto guarda se c'è lavoro da fare e fa partire l'orchestratore.
words-worker-term = Worker
words-worker = Un agente al lavoro su un task.
words-round-term = Round
words-round = Un tentativo di un worker su un task.
words-lock-term = Lock
words-lock = Il segno che un posto è preso: un solo orchestratore alla volta su ogni progetto, e un solo controller su questo computer. Un lock rimasto indietro scade da solo.
words-fallback-term = Ripiego
words-fallback = Il servizio che parte quando il principale non può.
keys-close = Chiudi
keys-g = Vai a brief, giornalieri, moviola, console, impostazioni; g i lascia un'idea
keys-jk = Voce successiva o precedente
keys-choose = Scegli un'opzione del memo
keys-confirm = Conferma la scelta
keys-defer = Rimanda
keys-discuss = Discutiamone
keys-undo = Annulla l'ultima decisione, finché c'è il tempo
keys-search = Trova un momento
keys-moments = Momento precedente o successivo
keys-help = Mostra questo aiuto

## #475: the Esc key, the words #439/D31 found missing, and the difference between a Decision and a gate.

keys-escape = Chiudi questa finestra o esci da un campo
words-decision-term = Decisione
words-decision = Lo stato di un task che aspetta la tua risposta, nel tracker e nel brief. Un gate è un tipo di Decisione: una scelta che passa sempre da te, perché non si può disfare, esce verso l'esterno o cambia un contratto. Qui arriva anche ogni altra domanda che solo tu puoi chiudere.
words-memo-term = Memo
words-memo = Che cosa dice una decisione che ti aspetta: di che si tratta, le opzioni, il consiglio e che cosa succede se non rispondi.
words-chronicler-term = Cronista
words-chronicler = L'agente che ogni sera scrive i momenti della moviola, da quello che è successo nella giornata.
words-idle-term = Fermi
words-idle = Nei giornalieri, i progetti in cui dall'ultima volta non si è mosso niente.
words-project-term = Project
words-project = La bacheca di GitHub che tiene lo stato di ogni task. «Apri il Project» la apre nel browser.
words-precheck-term = Precheck
words-precheck = Il controllo rapido con cui il controller guarda un progetto prima di far partire un orchestratore. «Niente da fare» vuol dire che non è partito nessuno.
words-session-term = ctx_…
words-session = L'identificativo della sessione di un agente, come ctx_8f21c0a7: quella che tiene un lock, o che ha scritto un report.
words-behalf-term = --on-behalf-of-owner
words-behalf = Il segno sul commento che porta la tua decisione: lo firma come tuo, e il controller lo prende come tua risposta.

## #949: two words the first readers of the app found with no explanation.

words-proposal-term = Proposta
words-proposal = Un lavoro nuovo che un agente suggerisce, con le sue ragioni. Non comincia finché non lo approvi.
words-permissions-term = Modalità dei permessi
words-permissions = Che cosa gli agenti possono fare su questo computer senza chiedertelo. Quelli che avvia il controller non chiedono approvazioni: possono leggere e modificare ogni file che puoi toccare tu, eseguire qualunque programma e usare la rete. Per questo l'app ti chiede il consenso prima che il controller parta per la prima volta.

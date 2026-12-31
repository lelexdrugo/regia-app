### The guided setup and the tracker's plan.

## The guided setup (#483): six steps, before the control room. Written for someone who has never seen the app.

setup-steps = Passi del setup
setup-leave = Esci dal setup per ora
setup-leave-help = Puoi riaprirlo dalle Impostazioni.
setup-step-welcome = Lingua
setup-step-tools = Strumenti
setup-step-github = GitHub
setup-step-tracker = Tracker
setup-step-services = Servizi di agenti
setup-step-finish = Fine
setup-back = Indietro
setup-next = Continua
setup-begin = Comincia
setup-retry = Rileggi
setup-reading = Leggo questo computer e il tuo account GitHub…
setup-read-done = Lettura finita. Il passo mostra ciò che ha trovato.
setup-running = Aspetto la tua risposta nella finestra del sistema, poi scrivo…
setup-read-failed = Il setup non è riuscito a leggere ciò che gli serve.
setup-welcome-title = Prepariamo { -product }
setup-welcome-lead = Qui decidi che cosa fanno gli agenti sui tuoi progetti e rivedi come ci sono arrivati. Prima servono pochi controlli su questo computer.
setup-language = Lingua dell'app
setup-density-question = Quanto spesso userai l'app?
setup-density-often = Più volte al giorno: compatta, più cose in ogni schermata
setup-density-sometimes = Ogni tanto: comoda, più spazio intorno alle cose
setup-density-help = Puoi cambiarla dopo, nelle Impostazioni.
setup-promise-time = Circa 3 minuti.
setup-promise-nowrite = Non scrive niente né su GitHub né nei file degli agenti prima che tu abbia visto l'elenco e detto di sì. Le scelte di queste schermate, come la lingua, si salvano subito.
setup-promise-secrets = Le sonde dell'uso leggono i token di accesso di Claude Code, per ogni account in uso su questo computer (la cartella predefinita, quella di CLAUDE_CONFIG_DIR e i profili di Orca), e quello di Codex. Li mandano solo ai loro endpoint, per leggere la quota. Non li rinnovano e non li scrivono da nessuna parte. Partono solo se le permetti.
setup-tools-title = Che cosa c'è su questo computer
setup-tools-lead = Sono i programmi che l'app avvia per te. Serve gh; gli altri sono facoltativi.
setup-tools-lead-missing = Manca gh, il programma che parla con GitHub. Installalo, poi ricontrolla.
setup-tools-gh-where = Installa gh da cli.github.com, poi ricontrolla. Gli altri restano come sono.
setup-tools-gh-open = Apri cli.github.com
setup-tools-recheck = Ricontrolla
setup-tools-blocked = Serve gh per continuare.
setup-tools-codex = Se usi Codex, è consigliata la versione 0.180.0 o più recente. Con una più vecchia funziona, ma ogni agente che avvia parte due volte.
setup-github-title = Il tuo account GitHub
setup-github-lead = Il tracker vive su GitHub. L'app ci arriva attraverso gh, con il tuo account: non vede mai né la tua password né il tuo token.
setup-github-done = gh ha fatto l'accesso. Il token resta a gh.
setup-github-account = Account
setup-github-run-login = gh non ha fatto l'accesso. Lancia questo comando in un terminale, poi ricontrolla:
setup-github-run-refresh = Al tuo token manca un permesso che serve al setup. Lancia questo comando in un terminale, poi ricontrolla:
setup-github-terminal = Il comando apre il browser per l'accesso. L'app non lo lancia al posto tuo.
setup-github-recheck = Ricontrolla
setup-github-blocked = Fai l'accesso con gh per continuare.
setup-cli-lead = Il setup guidato si ferma qui, e non scrive niente. Fai questo passo dalla riga di comando:
setup-cli-title = il titolo del Project su GitHub
setup-tracker-title = Il tracker su GitHub
setup-tracker-for = Il tracker:
setup-tracker-lead = { $n ->
        [one] Manca una cosa. Eccola, prima di scrivere qualunque cosa.
       *[other] Mancano { $n } cose. Eccole, prima di scrivere qualunque cosa.
    }
setup-tracker-private = { " " }Il repo nasce privato.
setup-tracker-lead-config = Il tracker { $repo } ha già tutto. Resta da scrivere solo la configurazione di questo computer.
setup-tracker-lead-existing = Il tracker { $repo } ha già tutto. Niente da scrivere.
setup-tracker-lead-unchecked = Il tracker si legge quando gh ha fatto l'accesso.
setup-tracker-lead-cli = Questo tracker chiede un passo che il setup guidato non fa.
setup-tracker-lead-blocked = Qualcosa nell'elenco ferma il setup. Non scrive niente finché non è risolto.
setup-tracker-where = Dove scriverà
setup-place-tracker = Su GitHub, in { $repo }: { $n ->
        [one] una scrittura
       *[other] { $n } scritture
    }
setup-place-folder = Su questo computer, una copia della skill che gli agenti leggono, in
setup-place-file = Su questo computer, il file
setup-tracker-apply = { $n ->
        [one] Crea { $n } cosa e installa la skill
       *[other] Crea { $n } cose e installa la skill
    }
setup-tracker-apply-local = Installa la skill e scrivi la configurazione
setup-tracker-apply-config = Scrivi la configurazione su questo computer
setup-tracker-confirm-note = Prima di scrivere, il sistema ti chiede di confermare.
setup-tracker-applied = Scritto. Il piano, riletto, non trova niente che manchi.
setup-tracker-fix = Risolvi ciò che dice l'elenco, poi ricontrolla.
setup-desk-label = Il nome della tua scrivania
setup-desk-help = La scrivania è il posto dell'app per le idee che non sono ancora un progetto. Gli agenti la conoscono con questo nome. Solo lettere minuscole, cifre e trattini.
setup-desk-suggested = scrivania
setup-desk-pending = Esci dal campo, o premi Invio, per rileggere l'elenco con questo nome.
setup-desk-invalid = Il nome della scrivania ha solo lettere minuscole, cifre e trattini, non comincia con un trattino e ha al massimo { $max } caratteri.
setup-desk-unusable = La skill su questo computer chiama la tua scrivania «{ $desk }», e una scrivania non può avere questo nome. L'app non cambia nulla da sola: scrivi qui un altro nome, e l'elenco dice che cosa installare.
plan-scope-environment = Ambiente
plan-scope-tracker = Tracker
plan-scope-local = Su questo computer
plan-scope-manual = A mano
plan-outcome-present = presente
plan-outcome-missing = manca
plan-outcome-different = diverso
plan-outcome-error = errore
plan-action-create = da creare
plan-action-update = da aggiornare
plan-action-manual = a mano
plan-action-install = da installare
setup-services-title = Con quali agenti lavori
setup-services-lead = Il principale è l'agente che l'orchestratore fa partire. Lo cambi quando vuoi dalle Impostazioni.
setup-probes-question = L'app può leggere la quota degli agenti?
setup-probes-why = Con le sonde dell'uso, l'app mostra quanta quota resta a ogni agente, e non fa partire lavoro quando sta finendo.
setup-probes-no = Se dici di no, nessuna sonda parte e nessun token viene letto. La quota appare allora come non misurata.
setup-probes-grant = Sì, permetti le sonde
setup-probes-refuse = No, non ora
setup-probes-granted = La tua risposta: le sonde sono permesse.
setup-probes-refused = La tua risposta: le sonde non sono permesse.
setup-probes-blocked = Rispondi alla domanda sulle sonde per continuare.
setup-controller-title = Il controller resta spento
setup-controller-text = Il controller è la parte che fa partire gli agenti da sola, giro dopo giro. Il setup non lo accende. Lo accendi tu dalla Console, quando vuoi che gli agenti lavorino senza di te.
setup-finish-title = È tutto pronto
setup-finish-title-pending = Ci siamo quasi
setup-finish-lead = La sala di regia è pronta. Resta un passo a te, e puoi farlo dopo.
setup-finish-lead-pending = Un passo prima di questo non è ancora fatto.
setup-finish-step-done = fatto
setup-finish-step-open = non ancora fatto
setup-finish-step-go = Vai al passo
setup-finish-controller = Il controller è spento. Lo accendi dalla Console.
setup-finish-go = Apri la sala di regia
# Le voci del piano come le nomina l'app (#944): ognuna sta in una riga dell'elenco, e in setup-missing-item e
# setup-run-write-failed.
setup-item-github = Accesso a GitHub
setup-item-repo = Repo
setup-item-project = Bacheca «Project» di GitHub
setup-item-status = Campo Status
setup-item-project-field = Campo dei tuoi progetti
setup-item-label = Etichetta { $name }
setup-item-skill = Skill per gli agenti
setup-item-views = Viste della bacheca
setup-finish-board = Apri la bacheca su GitHub
# I dettagli del piano che l'app dice a modo suo, dove quelli del terminale nominano un comando o un'opzione.
setup-detail-repo-public = { $repo } esiste ma è pubblico, e il setup non lo rende privato da solo. Per proseguire rendilo privato su GitHub (Settings → Danger Zone → Change visibility), poi ricontrolla.
setup-detail-skill-install = Il setup la installa insieme al resto dell'elenco.
setup-detail-skill-keep = Il setup non sostituisce una copia che non è come l'ha scritta lui. Per avere quella dell'app, sposta altrove quella cartella, poi ricontrolla.
setup-detail-skill-desk = La skill nomina la tua scrivania: scrivine il nome nel campo sopra l'elenco.
setup-detail-skill-tracker = La skill nomina il tracker, che si conosce quando gh ha fatto l'accesso.
setup-detail-skill-var = Alla skill serve la cartella indicata da { $var }: imposta quella variabile d'ambiente, poi riapri l'app.
setup-detail-skill-broken = La skill contenuta nell'app ha un errore e non si può installare: { $why }. Una versione più recente dell'app può correggerlo.
setup-detail-views = L'app non può creare le viste della bacheca. Aprila su GitHub, dove si chiama Project, e crea quelle che usi: per esempio una tabella raggruppata per Status, e una con una colonna per ogni Status.
setup-missing-unchecked = Si controlla dopo il passo «{ $step }».
setup-missing-program = { $program } non si trova su questo computer.
setup-missing-unconfirmed = gh non è ancora confermato, quindi l'app non lo avvia. Torna a Strumenti e confermalo.
setup-missing-plan = Non è stato possibile leggere il piano.
setup-missing-item = Manca: { $item }.
setup-missing-login = gh ha fatto l'accesso come { $login }, e il tracker è di { $owner }. Il setup guidato scrive solo su un tracker dell'account con cui gh ha fatto l'accesso.
setup-missing-configuration = La configurazione di questo computer non si legge. Il setup non ci scrive sopra.
setup-missing-local-different = La configurazione di questo computer nomina un altro tracker. Il setup non la sostituisce.
setup-missing-local-to-write = La configurazione di questo computer si scrive dopo il tracker.
setup-missing-settings = Le impostazioni degli agenti non si leggono. Il setup non ci scrive sopra.
setup-missing-probes = La domanda sulle sonde dell'uso non ha ancora una risposta.
setup-missing-other-tracker = Il tracker trovato non è quello con cui questo computer è configurato: la bacheca non corrisponde.
setup-run-done = Scritto.
setup-run-nothing = Niente da scrivere.
setup-run-declined = Niente scritto: la finestra del sistema non ha avuto un sì.
setup-run-changed = Niente scritto: il tracker è cambiato da quando hai visto l'elenco. Ecco l'elenco riletto.
setup-run-blocked = Niente scritto: l'elenco dice che cosa lo ferma.
setup-run-failed = La scrittura si è fermata: { $reason }
setup-run-unread = Il setup non ha ancora letto questo computer.
setup-run-write-failed = una scrittura non è riuscita ({ $item })
setup-confirm-apply-title = Scrivere ciò che il setup ha trovato mancante?
setup-confirm-apply-intro = Il setup scriverà:
setup-confirm-grant-title = Permettere le sonde dell'uso?
setup-confirm-grant-intro = Le sonde leggeranno i token di accesso degli agenti, solo per chiedere la quota ai loro endpoint. La tua risposta si scrive in:
setup-confirm-refuse-title = Spegnere le sonde dell'uso?
setup-confirm-refuse-intro = Nessuna sonda partirà e nessun token sarà letto. La tua risposta si scrive in:
setup-confirm-tracker = • su GitHub, nel tracker { $repo }: { $n ->
        [one] una scrittura
       *[other] { $n } scritture
    }
setup-confirm-folder = • la skill che gli agenti leggono, in { $path }
setup-confirm-file = • il file { $path }
setup-confirm-after = Se dici di no, non si scrive niente.

## The way back to the guided setup, in Settings › General (#483/V12): for whoever left it before its end.

settings-setup = Setup guidato
settings-setup-help = I passi del primo avvio: i programmi, il tuo account GitHub, il tracker, gli agenti e le sonde dell'uso. Riaprilo per vedere quali passi sono ancora aperti.
settings-setup-open = Apri il setup guidato

## `init plan` and `init derive` in the terminal: the detail of each item of the plan, in the prototype's words, and
## the lines of the text. A message takes one variable at most: the code joins the parts of a detail. A repo is
## `owner/repo`. A part that starts with a blank starts with `{" "}`, which Fluent keeps.

init-gh-signed-out = gh non è autenticato o non risponde: { $said }
init-gh-sign-in = . Esegui `gh auth login -s { $scopes }`.
init-gh-unreadable = risposta di `gh api user` illeggibile: { $error }
init-gh-signed-in-as = autenticato come { $login }
init-gh-scopes-hidden = ; scope non esposti dal token (a grana fine?): non verificati
init-gh-scopes = , scope { $scopes }
init-gh-scope-missing = , manca lo scope { $scopes }
init-gh-scope-or = o
init-gh-scopes-seen = { " " }(scope: { $scopes })
init-gh-refresh = . Esegui `gh auth refresh -s { $scopes }`.
init-gh-exit = gh esce con { $code }
init-unchecked-signed-out = non verificabile: gh non è autenticato
init-repo-missing = { $repo } non esiste; si creerebbe privato
init-repo-public = { $repo } esiste ma è pubblico: la { -product } non lo rende privato da sola, decide il titolare (Settings → Danger Zone → Change visibility) o sceglie un altro nome con --repo
init-repo-private = { $repo }, privato
init-project-named = Project «{ $title }»
init-of-owner = { " " }di { $owner }
init-unchecked-project-unread = non verificabile: il Project non si è potuto leggere
init-project-none = nessun Project «{ $title }»
init-owner-unknown = owner { $owner } sconosciuto
init-would-create = ; si creerebbe
init-status-needs-project = dipende dal Project, che manca
init-project-field-born = il campo «{ $field }» nasce con il primo progetto (un campo a scelta singola vuole almeno un'opzione)
init-projects-titled = più Project intitolati «{ $title }»
init-projects-rename = : rinomina o elimina quelli in più
init-unchecked-ambiguous = non verificabile: Project ambiguo
init-status-field-missing = il Project non ha il campo Status; si creerebbe
init-status-field-kind = il campo Status è un { $kind }, non a scelta singola
init-status-options-missing = mancano o hanno un altro nome: { $names }
init-status-options-found = { " " }(trovate: { $names })
init-status-options-extra = ; opzioni in più, non toccate: { $names }
init-field-options = { $count } opzioni
init-field-named = il campo «{ $field }»
init-field-kind = { " " }è un { $kind }, non a scelta singola
init-project-field-missing = il Project non ha il campo «{ $field }»
init-would-create-with = ; si creerebbe con { $options }
init-unchecked-repo-unread = non verificabile: il repo non si è potuto leggere
init-label-needs-repo = dipende dal repo, che manca
init-labels-of = etichette di { $repo }
init-label-color = { " " }(colore { $color })
init-no-home = nessuna cartella home in cui installare la skill: la dà HOME (USERPROFILE su Windows)
init-skill-copies-same = copie uguali in ~/.claude/skills e ~/.agents/skills
init-copy-missing = mancante
init-copy-same = uguale
init-copy-older = di un'altra versione
init-copy-other-values = con altri valori
init-copy-changed = cambiata dopo l'installazione
init-copy-foreign = non installata da { -product }
init-skill-install = . Esegui `{ $command }`.
init-skill-keep = . `init apply` non le sostituisce senza --overwrite-skills.
init-skill-unrenderable = la skill di questo binario non si può rendere: { $error }
init-skill-unknown = segnaposto sconosciuto { $name }
init-skill-no-value = nessun valore per { $name }
init-skill-malformed = parentesi graffe doppie rimaste dopo la sostituzione (segnaposto malformato)
init-skill-give-desk = ; dallo con --desk-project
init-skill-give-owner = ; dallo con --owner, o accedi a gh
init-skill-give-var = ; imposta { $var }
init-project-views = Le viste del Project non si creano né si leggono via API (ADR 0013 §3): apri il Project su GitHub e crea a mano le viste che usi (per esempio una tabella raggruppata per Status e una bacheca).

## The plan in text: `piano di init: <owner>/<repo>, Project «<title>»`, then per item
## `  [<outcome>] <item>  (azione: <action>)` and its detail on the next line.

init-plan-header = piano di init: { $tracker }
init-plan-project = , Project «{ $title }»
init-plan-action = (azione: { $action })
init-outcome-present = presente
init-outcome-missing = mancante
init-outcome-different = diverso
init-outcome-error = errore
init-action-none = nessuna
init-action-create = crea
init-action-update = aggiorna
init-action-manual = manuale
init-action-install = installa

## `init derive`: what happened to the local configuration, on stdout, or on stderr with `--json`; the refusals
## always on stderr.

init-derive-not-ready = niente da ricavare: il tracker non è tutto presente.
init-derive-same = { $path }: già uguale, non toccato
init-derive-different = errore: { $path } esiste ed è diverso; usa --overwrite per sostituirlo
init-derive-written = { $path }: scritto
init-derive-would-write = { $path }: sarebbe scritto (a secco)
init-anchor-mismatch = { $file } indica un tracker diverso da quello a cui è ancorata l'app
init-anchor-file = {" "}({ $anchor })
init-anchor-found = nel file:  { $tracker }
init-anchor-anchored = ancorata: { $tracker }
init-anchor-again = se il tracker è cambiato davvero, rilancia `init derive` per ancorare l'app al nuovo
init-anchor-status-mismatch = { $file } lega gli stati in modo diverso dall'ancora dell'app
init-anchor-invalid = l'ancora dell'app non si legge: { $anchor }
init-anchor-rewrite = rilancia `init derive` per riscriverla

## `init apply`: what stops every write (the items joined by `; `, each `<item>: <detail>`), a write that failed (the
## code adds `: ` and what gh said), each write made or that a dry run would make (the code adds the command line on
## the next line), the steps left to the user (the code adds `: ` and the detail). The placeholders are the ids a
## dry run answers its writes with, inside the command lines it prints; `$name` is an option of the status field of
## a new Project, as GitHub names it.

init-apply-blocked = niente da scrivere: { $items }
init-apply-failed = errore: scrittura fallita ({ $item })
init-apply-replanned = ecco che cosa manca ancora (piano rilanciato):
init-apply-written = scritto: { $item }
init-apply-would-write = sarebbe scritto: { $item }
init-apply-nothing = nessuna scrittura da fare: il tracker è già completo.
init-apply-by-hand = da fare a mano ({ $item })
init-apply-skill-written = skill installata: { $item }
init-apply-skill-would-write = skill da installare (a secco): { $item }
init-apply-skill-files = scrive { $count } file
init-apply-skill-removed = , toglie { $count } file
init-apply-skill-refused = errore: { $item }: una copia non è come l'ha scritta l'installazione, e resta com'è; usa --overwrite-skills per sostituirla
init-apply-no-node-id = node_id di { $repo } non disponibile: il Project non si può collegare al repo
init-apply-no-project = createProjectV2 non ha restituito il Project
init-apply-placeholder-repo = <node_id del repo>
init-apply-placeholder-owner = <node_id dell'owner>
init-apply-placeholder-project = <id del Project>
init-apply-placeholder-status-field = <id del campo Status del Project nuovo>
init-apply-placeholder-option = <id di { $name }>

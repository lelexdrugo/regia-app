### A decision's memo, and a Proposal's two buttons.

memo-options = Opzioni
memo-recommended = consigliata
memo-other = Altro: scrivo io la risposta
memo-other-placeholder = La tua risposta, così come va nel commento
memo-confirm = Decidi: { $choice }
memo-confirm-none = Scegli un'opzione
memo-confirm-change = Cambia in: { $choice }
memo-confirm-same = Già deciso: { $choice }
memo-already = Hai già deciso { $choice }. Se cambi, scrivo un nuovo commento che sostituisce il primo.
memo-deferred = L'hai rimandata: torna in coda domani. Puoi decidere anche adesso.
memo-proof-open = Apri il file
memo-will-write = Che cosa scriverà
memo-will-comment = Un commento firmato per te, come sarà scritto:
memo-will-comment-again = Un nuovo commento firmato per te, come sarà scritto:
memo-will-restart = il task riparte con questa scelta (stato { $state })
memo-will-close = il task si chiude (stato { $state })
memo-will-nothing = Niente, finché non scegli.
memo-waiting = arrivata { $when }
memo-irreversible = Irreversibile: esce verso l'esterno. Nessuna opzione è preselezionata e il silenzio non decide.
memo-context = Di che si tratta
memo-fact = Fatto
memo-gaps = Che cosa sai solo tu
memo-criterion = Criterio
memo-advice = Consiglio
memo-advice-none = Nessun consiglio: la scelta è tua.
memo-why-toggle = Aggiungi il perché (facoltativo)
memo-why-placeholder = Finisce nel commento e aiuta l'agente che prosegue il lavoro
memo-proofs = Prove
memo-silence-label = Se non rispondi:
memo-silence-hold = resto fermo.
memo-defer = Rimanda
memo-discuss = Discutiamone
proposal-approve = Approva
proposal-discard = Scarta
session-road-A = Apri la sessione con me, in una chat
session-road-B = Rispondi qui alle prime tre lacune

## «Copy for chat» (#477): the pack's first line, with the task as the core writes it: project · #N (state, day).
memo-pack-head = { -product } · { $task }

## The native confirmation of an irreversible decision (#477, threat model §3.8): the core writes it from the task it read
## again, never from what the webview sent. { $body } is the comment as it will be written; { $status } a state's name.
decide-confirm-title = Una decisione irreversibile
decide-confirm-comment = Scrive il commento firmato: { $body }
decide-confirm-status = Poi lo stato: { $status }
decide-confirm-no-status = Lo stato resta com'è.
decide-confirm-question = La spec dice che non si può annullare. Procedo?

## The memo's pane in the app (#477): its link back, its states, and what a choice writes when the core writes nothing.
memo-back = Torna al brief
memo-loading = Leggo il task…
memo-error = Il task non è stato letto:
memo-none = Nessun memo nei commenti: la domanda può essere nel testo del task, qui sotto. Rispondi con parole tue.
memo-none-bare = Nessun memo nei commenti: rispondi con parole tue.
memo-question-many = Questo memo fa più domande: rispondi con parole tue.
memo-confirm-words = Decidi con le tue parole
memo-will-chat = Niente qui: la sessione si apre in una chat.
memo-will-status-same = Lo stato resta com'è.
memo-blocks = Che cosa sblocca
memo-copy = Copia per la chat
memo-copy-failed = Non copiato: gli appunti del sistema non hanno risposto.
memo-next = Avanti
memo-discuss-copy = Discutiamone: copia per la chat
memo-discussed = Copiato per la chat. Resta in coda.

## A memo with several questions, and what it asks beyond its options (#969). { $numbers } are the questions still without an
## answer, by the number the memo gives them; { $number } the number of the first point that is no question here.
memo-confirm-missing = { $count ->
        [one] Rispondi alla domanda { $numbers }
       *[other] Rispondi alle domande { $numbers }
    }
memo-whole = Leggi tutto il memo
memo-points = Questo memo ha altri punti numerati: leggili prima di confermare.
memo-points-answer = Risposta agli altri punti (facoltativa)
memo-points-placeholder = Comincia dal numero del punto, per esempio «{ $number }: …»
memo-too-long = La risposta è troppo lunga: accorciala per confermare.

## A Proposal's own words (#949): its work has not started, so nothing restarts; and what a Decision's memo calls done so
## far is, in a Proposal, the plan and what it costs.

proposal-will = Che cosa fa la tua risposta
proposal-will-start = il lavoro può cominciare (stato { $state })
proposal-will-close = non comincia niente, e il task si chiude (stato { $state })
proposal-fact = Che cosa comporta

## The task's own text, and the answers it takes (#972). { $button } is the name of the button that discards, as it stands on
## the screen; after memo-will-discard comes the line itself, as the core writes it.

task-text = Il testo del task su GitHub
task-text-none = Questo task non ha un testo su GitHub.
memo-not-to-do = Se la tua scelta è di non fare il lavoro, usa «{ $button }».
memo-discard = Decidi { $choice } e scarta il task
memo-discard-words = Decidi con le tue parole e scarta il task
memo-discard-none = Decidi e scarta il task
memo-will-discard = il task si chiude (stato { $state }), e in fondo al commento c'è anche:
proposal-answer = Rispondi con parole tue
proposal-answer-label = Se il testo ti fa una domanda, rispondi qui
proposal-answer-placeholder = Per esempio «B», oppure «1: A; 2: B»
proposal-will-answer = un commento firmato per te, poi il lavoro può cominciare (stato { $state })
proposal-will-close-alone = senza quel commento: non comincia niente, e il task si chiude (stato { $state })
proposal-unsent = «Approva» e «Scarta» non manderebbero quello che hai scritto: per usarli, svuota il campo.
proposal-unsent-discard = «Scarta» non manderebbe quello che hai scritto: per usarlo, svuota il campo.
proposal-session = Questa proposta chiede una sessione con te: si apre in una chat, non da qui.

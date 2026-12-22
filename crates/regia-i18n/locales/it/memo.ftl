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
memo-deferred = L'hai rimandata: resta per i prossimi giornalieri. Puoi decidere anche adesso.
memo-proof-open = Apri il file
memo-will-write = Che cosa scriverà
memo-will-comment = un commento firmato: { $body }
memo-will-comment-again = un nuovo commento firmato: { $body }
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
memo-why-placeholder = Finisce nel commento e aiuta il passo successivo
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

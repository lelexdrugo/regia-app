### Il testo di `controller run`: una riga per giro, come la sintesi del giro del prototipo, e ciò che il residente
### dice al suo utente. Un messaggio prende al più una variabile: le parti le unisce il codice. Le parole del formato
### del controller (decisioni, esiti, azioni) sono dati, e restano come sono.

# Un giro: "<giro> <istante>: <precheck> -> <decisione>", poi fra parentesi quadre i lanci, le operazioni, la
# sveglia, e il risveglio dopo una sospensione.
controller-round = giro { $round }
controller-precheck = precheck exit { $exit }
controller-no-precheck = precheck non eseguito
# Dopo la decisione, perché il precheck è fallito, su una riga sola (#768).
controller-precheck-error = [errore: { $error }]
controller-operations = [operazioni: { $list }]
# "[sveglia: <esito>]": l'esito è "ok" o "fallita (<errore>)", poi ", token rinnovato".
controller-wake = [sveglia: { $outcome }]
controller-wake-ok = ok
controller-wake-failed = fallita ({ $error })
controller-wake-renewed = , token rinnovato
controller-after-suspension = (risveglio)
# The end of a round's line in a run that starts nothing, --shadow or --launcher fake (#769).
controller-dry-run = [a secco: niente è stato lanciato, ripreso o inviato]
# "<allarme> <dal><ferma> <motivo>".
controller-budget-alarm = ATTENZIONE: budget di Claude sconosciuto da { $rounds } giri
controller-budget-since = (dal { $since })
controller-budget-stand-still = : { -product } non lancia nulla finché la sonda non risponde.
controller-budget-reason = Motivo: { $reason }
# "<giro>: errore: <errore>".
controller-round-failed = giro { $round }: errore:
controller-wakeup = risveglio dopo una sospensione: giro subito
controller-log-not-written = controller: log non scritto: { $error }
controller-status-not-written = controller: stato non scritto: { $error }
# Le uscite.
controller-stopped = controller: interrotto
# "<altro> <titolare>".
controller-another = controller: un altro controller è attivo
controller-another-holder = ({ $holder })
controller-lock-lost = controller: { $error }
controller-failed = controller: { $error }
controller-bad-option = controller: uso errato: l'intervallo, i passi di un giro, il tetto del passo e il timeout del precheck devono essere positivi
controller-fixed-clock = { $variable } ferma l'orologio: vale per un solo giro (--once)
# Un giro in ombra.
controller-shadow = giro in ombra: una copia nuova dello stato in { $folder }, e non si lancia nulla
controller-shadow-released = nella copia, il lock del controller di { $holder } è rilasciato
# Le sessioni fermate dal limite d'uso (#470): "[ripresa: <sessione> (<adapter>), ...]" dopo i lanci, poi
# "[messaggio di ripresa: <sessione> (<canale>: <esito>), ...]" se il giro ha tentato messaggi alle sessioni dell'app
# (#576), e "[sospese fino a <istante>]" prima delle operazioni.
controller-resumes = [ripresa: { $list }]
controller-resume-messages = [messaggio di ripresa: { $list }]
controller-suspended-until = [sospese fino a { $until }]
# Il motivo in da-riprendere.json di una sessione dell'app il cui tentativo di messaggio il registro ha scartato per più
# giri di fila (#764): il record salvato cambiava fra la lettura e il salvataggio, e il messaggio non partiva.
controller-resume-not-kept = messaggio di ripresa mai partito: il registro ha scartato il tentativo per { $rounds } giri di fila (il record salvato cambiava fra la lettura e il salvataggio), serve il titolare
# L'errore della manutenzione, nel registro e nel file di stato (#768).
controller-maintenance-closures = impossibile leggere i task chiusi: { $error }

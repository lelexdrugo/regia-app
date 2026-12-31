### Text written by others, as a view shows it (threat model §3.7): who wrote it, and what stands in for
### what is not shown. `$host` is an address in ASCII.

content-origin = { $origin ->
        [agent] Scritto da un agente
        [owner] Scritto da te
       *[unknown] Autore sconosciuto
    }
content-image = Immagine non mostrata ({ $host })
content-image-nohost = Immagine non mostrata
content-link-refused = { $reason ->
        [scheme] collegamento non aperto: non è https
        [credentials] collegamento non aperto: contiene una password
        [too_long] collegamento non aperto: troppo lungo
       *[invalid] collegamento non aperto
    }

## A link that opens in the system's browser (#820). `$url` is its address and `$host` the host in it, as the core wrote
## them. The question is in the system's own window.
content-link-open = Apri nel browser
content-link-open-url = Apri nel browser: { $url }
content-link-failed = { $why ->
        [refused] L'app non apre questo indirizzo. Eccolo, da copiare:
       *[failed] Il browser non si è aperto. Copia l'indirizzo:
    }
content-link-busy = un altro collegamento aspetta la tua risposta
content-link-confirm-title = Apro questa pagina?
content-link-confirm = Questo collegamento apre una pagina di { $host }.

    Indirizzo: { $url }

    La apro nel tuo browser?

content-truncated = Qui si vedono solo i primi { $limit } del testo.

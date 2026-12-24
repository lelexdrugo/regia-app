# La chat dei giornalieri: l'avvio a mano (`dailies start`, e il pulsante delle impostazioni) e l'orario.

dailies-start-launched = Giornalieri avviati: chat aperta in Orca ({ $session }).
dailies-start-no-session = sessione non indicata
dailies-start-held = Giornalieri NON avviati: la chat aperta il { $launched } non ha ancora il file di chiusura ({ $file }). Chiudila, oppure `{ -product } dailies start --force`.
dailies-start-unavailable = Giornalieri NON avviati: nessuna chat aperta. { $reason } (la chat dei giornalieri si apre solo in Orca).
dailies-start-failed = Giornalieri: il lancio è caduto dopo l'effetto, la chat potrebbe esistere già: guarda in Orca prima di riprovare ({ $reason }).

# L'area delle impostazioni della chat dei giornalieri.
settings-area-dailies = Chat dei giornalieri
settings-dailies-lead = All'ora e nei giorni che scegli, il controller apre una chat dei giornalieri in Orca, che lì ti aspetta. Finché una chat non ha il suo file di chiusura, non se ne apre un'altra.
settings-dailies-active = Apri la chat da sola
settings-dailies-hour = Ora (di questo computer)
settings-dailies-days = Giorni
settings-dailies-day-0 = Lunedì
settings-dailies-day-1 = Martedì
settings-dailies-day-2 = Mercoledì
settings-dailies-day-3 = Giovedì
settings-dailies-day-4 = Venerdì
settings-dailies-day-5 = Sabato
settings-dailies-day-6 = Domenica
settings-dailies-next-round = Un controller acceso legge il cambio al giro dopo, senza riavvio. Se la chat di oggi non è ancora partita e la nuova ora è già passata, parte a quel giro.
settings-dailies-save = Salva
settings-dailies-saved = Salvato: il controller lo legge al giro dopo.
settings-dailies-save-failed = Non salvato: { $reason }
settings-dailies-error = La chat dei giornalieri non si legge: { $reason }
settings-dailies-no-home = Questa app non ha una home della regia, quindi non c'è un orario del controller da cambiare.
settings-dailies-missing = La home della regia non ha la configurazione delle operazioni a orario del controller.
settings-dailies-unreadable = La configurazione delle operazioni a orario non si legge, e l'app non la cambia: { $reason }
settings-dailies-no-entry = La configurazione delle operazioni a orario non ha la voce dei giornalieri.
settings-dailies-now = Avvia i giornalieri ora
settings-dailies-start = Apri ora la chat dei giornalieri
settings-dailies-no-host = Orca non è su questa macchina: il pulsante non può aprire la chat, e quella di oggi resta «da aprire» nel brief.
settings-dailies-open = La chat aperta il { $launched } è ancora aperta: manca il suo file di chiusura { $file }. Chiudila prima: il pulsante non ne apre una seconda.
settings-dailies-launched = La chat è aperta in Orca.
settings-dailies-held = Nessuna chat aperta: quella del { $launched } non ha ancora il file di chiusura ({ $file }).
settings-dailies-unavailable = Orca non ha risposto: nessuna chat aperta, e quella di oggi resta «da aprire» nel brief. ({ $reason })
settings-dailies-launch-failed = Il lancio è caduto dopo l'effetto, la chat potrebbe esserci già: guarda in Orca prima di riprovare. ({ $reason })
settings-dailies-start-failed = La chat non si è aperta: { $reason }
settings-dailies-uncommitted = { $file } ha modifiche non committate: chiedi alla regia un checkpoint, o committalo tu. L'app non lo committa.

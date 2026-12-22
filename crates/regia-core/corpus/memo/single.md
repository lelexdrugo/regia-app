**Decisione richiesta: keep the cache of the synthetic reports?**
- **Contesto:** The task wanted faster reports; the cache works.
- **Fatto:** The cache is 40 MB.
  It is rebuilt every night.
- **Prove:** https://github.com/example/tracker/issues/7
- *(se serve)* **Criterio:** disk against speed
- **Opzioni:** A) drop the cache now · B) keep it for a week: the reports load at once and a week is enough to compare · C) drop it
- **Consiglio:** B, because a week is enough to compare.
- **Se non rispondi:** resto fermo

— regia · orchestratore
<!-- regia:autore ruolo=orchestratore sessione=fixture -->

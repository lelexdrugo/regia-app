# Idea search

Only with the prototype (SKILL §1): the material and the check of the duplicates are its scripts; without it, say that the idea search needs the Python prototype, which is not on this machine. A session that looks for what a project is **missing**. It opens in two ways: **on request, in chat** ("regia: look for ideas for X", «regia: cerca idee per X»), or **from the controller, on a schedule and unattended** (action `cerca-idee`: once a week on the watched projects). The reconnaissance agent and the plan review look backwards; this one looks forward. It produces **at most 3 ideas** on request (the number from the prompt in unattended mode), always in **Inbox**. It does not formulate them as tasks and does not deep-dive them: the orchestrator does that, later, with [deep-dive.md](deep-dive.md).

## What you do and what you don't

- **You write only:** at most 3 new issues in Inbox (`regia task new --project X --title … --body-file <file> --status inbox`), the files under `runtime/cerca-idee-X-<AAAA-MM-GG>/` and the report in `.regia/report/` of the dossier.
- **The cap belongs to the session** and holds even with `proposal_caps=off`: that switch does not remove it. It is 3 on request; unattended it is the number the prompt gives (the controller's `idee` lever, from 1 to 5), never more.
- **Never** Proposal or Approved, never a status change or a comment on an existing issue, never the spec of an existing task. A candidate that extends an open task is discarded with «extends #N».
- **The raw material is raw**, not digested: papercuts, checkboxes of `open-questions.md`, «Off the tracker» (`outside_tracker`), `failed` and `gate` reports, transcripts (`orca search`) and, for a paper, the venue and the citations. Not `stato.md`, not the summaries.

## Phase 0: budget

First of all, even if the controller has already checked, a single call to `regia budget`: it is the double guard for the sessions launched by hand, and for those of the controller if the budget rose between the launch and the start.

- **Threshold.** Idea search is a **backfill** operation: the threshold is the one the controller's prompt says; on request, that of backfill in `regia policy show` (`backfill_max_pct`; 50 % of Claude's 5 hours by default, more with a local override).
- **Over the threshold** (Claude, 5-hour window): search nothing and create nothing. Write a short report (`tipo: done`, `resta: nessuno`, `riassunto` that starts with «Sessione cerca idee su X (non chiude #<N>): non eseguita, budget oltre soglia.» (Idea search session on X (does not close #<N>): not run, budget over threshold.), with the budget reading and the threshold) in `.regia/report/AAAA-MM-GG-<N>-cerca-idee-X.md`, run `regia checkpoint --project X --file <report>` and stop. On request also tell the owner in one line.
- **Budget not known** (the reading fails or gives «sconosciuto», unknown): on request, tell the owner and ask whether to go on. Unattended, the controller has already read a known budget under the threshold before launching you (it is in the prompt): proceed on that reading, without calling `regia budget` again in search of a second answer.

## Unattended («senza nessuno davanti»)

It holds when the prompt says «modo: senza nessuno davanti» (mode: unattended; the controller launched the session). Nobody answers during the session: what you would ask on request, here you decide on your own and write in the report.

- **No final question and no chat message** (step 8): the report and the Inbox issues remain. The report is the only trace the owner and the orchestrator will read.
- **The number of ideas** is the prompt's: at most that, often fewer. Zero ideas is a valid outcome, if no candidate is worth the cost: the report says so and lists the discarded ones.
- **The report's `<N>` is the number the prompt gives** (its line «`<N>` del nome del report»).
- **If something fails** (a command exits with an error, a project has no material), there is nobody to help: write in the report what happened and stop without inventing. Commit and push only with `regia checkpoint` at step 8, as the prompt says; the global commit and push instructions do not apply.
- **All the rest of the procedure stays as it is.**

## The steps

1. **Declare** `regia declare --project X` (local only). If X is not in the registry, stop.
2. **Material.** From `<prototype>`: `python -m tools.cerca_idee materiale --progetto X --uscita runtime/cerca-idee-X-<AAAA-MM-GG>`; read `materiale.md`. The papercut lines are frictions of all the sessions: those that repeat or cost a lot count.
3. **Friction log → opportunities → ideas.** Frictions (facts with the source, at most fifteen) → opportunities (the uncovered need that groups more than one of them, one sentence, without a solution) → ideas (one or two per opportunity). Throw away most of them and write why.
4. **Compare with 2–3 nearby tools**, each with the link to the source. Without a link it does not count.
5. **Check the duplicates.** Write `candidate.json` (`[{"titolo", "testo", "fonti": [...]}]`: title, text, sources) and run `python -m tools.cerca_idee duplicati --progetto X --candidate <file> --json`. It exits 1 if a candidate repeats an open or closed issue of the project or does not cite a source (`#N`, URL, file, commit, transcript): discard it with the reason or rewrite it on a real source. The check does not recognise synonyms: compare each candidate yourself with the closest issue it reports, even if it says `ok`. Do not change words to pass the check.
6. **Create at most the number of ideas of the cap** (3 on request, the `idee` lever unattended). Raw body: the idea in 2–4 lines; **Comes from:** the sources; **Not already in the tracker because:** the outcome of `duplicati` with the closest issue; **Unblocks:** what changes; **Comparison:** the link; last line `Origine: cerca idee (AAAA-MM-GG)` (Origin: idea search).
7. **Report** in `.regia/report/AAAA-MM-GG-<N>-cerca-idee-X.md` (`tipo: done`, `resta: nessuno`, `riassunto` that starts with «Sessione cerca idee su X (non chiude #<N>).»): frictions, opportunities, ideas, comparison with the links and the table of **all** the candidates (`title | outcome | reason`), discarded ones included: `duplicates #N`, `extends #N`, `no source`, `over the cap`, `not worth the cost`. A later session reads it and does not propose them again. `<N>` is the task that asked for the session, or else the number the controller's idea-search prompt gives (its line «`<N>` del nome del report»).
8. **Close.** `regia checkpoint --project X --file <report>`. **On request**, then tell the owner in 3–5 lines what you found, the ideas created **each with the complete link of the issue** and the most interesting discarded ones. **Unattended** no message: the checkpoint is the last act.

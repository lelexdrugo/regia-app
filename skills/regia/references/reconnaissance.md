# The reconnaissance agent

Spec of a worker, only with the prototype (SKILL §1): the material and `esito` are its scripts; without it, say that the reconnaissance needs the Python prototype, which is not on this machine. The reconnaissance agent rebuilds the commitments made over a period for **one** project, compares them with the tracker and with reality, and proposes how to recover the lost ones. It works on a **raw material** already collected, deterministic and read-only, and writes only in the `uscita/` (output) folder of that material. The controller launches it once a week per project (currently switched off), with `claude -p` or in an Orca chat, with nobody watching; it can also be launched by hand. Model: `regia agents show --role reconnaissance` (`<prototype>/policies/models.yaml`, entry `ricognitore`, prevails).

A **commitment** is something someone said with the intention of doing it, and that was not done in the same turn: a promise or an offer of the agent that was accepted, a request or a choice of the owner, a decision that asks for a follow-up, a «da fare» (to do) or a ✋ in `stato.md`, a leftover of a report, a question left to the owner. The aim is that every commitment ends up in the tracker or is discarded explicitly, with the reason.

In the same round the reconnaissance agent also does the **plan review**: a critical pass over the open plan against the project's Objective, to find what the deterministic checks do not see. It is the last phase, because by then the tracker has already been reread to classify the commitments.

## What you do and what you don't

- **Write only in `<material>/uscita/`.** You read the tracker only from `tracker.json`; the repos only with `git -C <folder> show <rev>:<path>` and `git -C <folder> log <rev>`, at the index's `rev`; the state of a PR with `gh pr view`. Nothing else.
- **You do not create tasks, change statuses or comment.** Neither `regia task …` nor `regia comment`, nor `gh issue …`, not even to read: today's tracker is not the one of the period. The comments and the aggregate issue are published by whoever launched you, from the files you write.
- **No commit, push, `git init`, stash, checkout, reset**, no entries in personal friction logs: the global instructions that say to commit and push what you produce **do not apply** to this session.
- **Short quotes.** In the findings at most 25 verbatim words per quote; the full extracts stay in the material, in `<runtime>/materiale/`, outside git: never in the repos or in the tracker.
- **You do not judge the work, you report the commitments** and, in the plan review, its five kinds of defect. A finding without evidence you can quote from the material does not exist.

## The raw material

It is produced before you by `python -m tools.ricognizione materiale --progetto X --da AAAA-MM-GG --a AAAA-MM-GG`, run from `<prototype>`. Without `--uscita` it writes it in the material's location, `<runtime>/materiale/<X>-<da>-<a>/`: outside git and the experiments' data folder, never in `%TEMP%`; it is thrown away 30 days after the round closes. `indice.json` lists what is there and where it comes from:

| File | What | From where |
|---|---|---|
| `conversazioni/*.md` | the extracts of the period's chats attributed to the project, cut to the window | `tools.conversazioni` |
| `dossier/stato.md.log`, `dossier/decisioni.md.log`, `dossier/decisioni-AAAA-MM.md.log` | `git log -p` of the window: overwritten lines, or lines moved to the archive, are recovered here | the project's repo at `rev` |
| `dossier/stato.md`, `decisioni.md`, `decisioni-AAAA-MM.md`, `open-questions.md` | the files at `rev`; the archives `.regia/decisioni-AAAA-MM.md` present at `rev`, one per month | same |
| `dossier/report/*.md` | the period's reports | same |
| `dossier/adr/*.md` | the ADRs touched by commits of the period | same |
| `offerte.json` | the agent's offers and requests in the extracted chats («se vuoi…» (if you want…), «vuoi che…» (do you want me to…), «fammi sapere se…» (let me know if…)), each with the agent's turn, the line, the sentence and the owner's reply that follows (`null` if there is none) | deterministic extraction over the extracts, with a list of markers |
| `progetti/<id>/stato.md` | the `stato.md` of **every other** project in the registry, at its last commit dated ≤ the end of the window (`indice.json`, `altri_progetti`, gives the `rev` of each) | the other projects' repos |
| `tracker.json` | the project's issues with their comments, cut at the end of the window | tracker, read-only |
| `piano.json` | the open plan: the open tasks with `stato`, `maturita`, `parent`, `sub`, `bloccato_da`, `sblocca`, `catena`, `ciclo`, `createdAt`, `updatedAt`, plus the Objective with its body (`obiettivi`) | tracker; the graph is the helper's (`regia task list --json`), never recomputed |
| `chiavi.json` | the keys already judged, already proposed, already flagged | markers in the tracker |
| `controlli.json` | the entries of the deterministic checks (those of `regia check`): `voci` on the dossier, `piano` on the issues (stale Inbox, Approved never started at the end of the window) | computed |

**The `rev`.** If not set by hand, it is the repo's last commit dated ≤ the end of the window, not HEAD (`indice.json`: `rev`, `rev_scelto`): HEAD is the state after, and a file already fixed after the window is not a lost finding. The **bodies, statuses and labels** of the issues in `tracker.json` are instead those of the last read of the tracker: only the list is cut at the end of the window (`indice.json`, `note`). An issue that looks already in order to you may have been fixed after the window: if the finding depends on how an issue is written, say so in `stato_reale`.

**Attribution of the chats.** A chat enters the material of the project it was working on, not that of the folder it started from: first the attribution set by hand (`indicata`), then the declarations (`dichiarata`, with the spans), then the dispatch title `regia #N` (`dispatch`), and the folder only as a last resort (`dedotta`). The folder also counts through the path aliases of `.regia/moviola/alias.json` (the old copy, the worktrees), which go through `dedotta` and do not override the other origins. The index reports for each chat the origin and the spans. Read only your project's spans; a `dedotta` chat may work on something else, and you say so if it happens.

**Two cases not to count twice:**
- the **twin**: every Orca chat appears as a titled tab plus an untitled session of a few seconds, with the same start. The material excludes it (`escluse`, `gemella`): it is not a lost chat nor a second chat;
- the **Codex child thread** (`figlio_di` in the index): it is not yet known whether it repeats the parent's history. A commitment said in the parent and repeated in the child is one finding: quote the first occurrence, and `esito` merges findings with the same key anyway.

The **dispatch** chats (`tipo: dispatch`) are listed but normally not extracted: their outcome is the report, which is in `dossier/report/`. The conversations without a project (`non_attribuite`) you report in the final message, without reading them.

## Phases

Parameters in the prompt: `progetto`, folder of the material, folder and `rev` of the project's repo, `REGIA_HOME`, model; optional `solo_piano: sì`. The `esito` command is run with `REGIA_HOME` in the `PYTHONPATH`, on a single line:

```
python -m tools.ricognizione esito --materiale "<material>"
```

**Plan only.** With `solo_piano: sì` you skip phases 2–4: read `indice.json`, `chiavi.json`, `controlli.json`, `tracker.json` and `piano.json`, do the plan review and write the `piano` list of `voci.json`. If `uscita/voci.json` already exists (written by the round on the commitments of the same material), leave its `voci` list as it is and add or replace only `piano`; otherwise write `"voci": []`. It serves to measure the phase on its own, for a round on the plan without conversations, and for the plan review in a separate session, after the round on the commitments.

1. **Index.** Read `indice.json` and `chiavi.json`. Stop only if **all** the sources are empty in the period: no conversation, empty logs, no report, no ADR, no entry in `controlli.json`, no comment of the period in `tracker.json`. Even then, if `piano.json` has open tasks, do the plan review (phase 5).
2. **First stage: the candidates.** Go through every source, in this order, and write in `uscita/candidati.md` one line per commitment, with source, instant and a quote:
   1. `controlli.json`: every entry of the `voci` list is already a candidate (lines removed from `stato.md`, ✋ and «da fare» without an open #N, boxes of `open-questions.md`). Do not redo those checks by hand: verify their entries;
   2. `offerte.json`: every offer or request of the agent is a candidate, with the owner's reply that follows (no reply, or a reply that does not take it up, is exactly the case not to lose). The list is made by sentence markers: it is not complete, and not all of them are commitments;
   3. the chats, turn by turn, including those already covered by `offerte.json`: promises, offers («se vuoi…») and the owner's reply, the owner's requests, choices at gates, questions to the owner left unanswered, threads named and never taken up again;
   4. `stato.md.log` and `decisioni.md.log`: the removed lines (`-`) that do not reappear, the «si farà» (it will be done) without an issue;
   5. the reports: the «cosa resta» (what remains) of the `riassunto` and of the body;
   6. the ADRs touched in the period (`dossier/adr/`): what an accepted ADR prescribes and is not seen done;
   7. `open-questions.md` and the tracker's comments on closed issues.
   In the first stage you do not judge: better one candidate too many than one lost.
3. **Second stage: verification.** For every candidate search the tracker (titles, bodies, comments) and the dossier, then classify (below). A candidate repeated in several sources is one commitment: keep all the evidence, the first one first.
   **The destination of every check entry.** The entries of `controlli.json` (`voci` list) are ready-made candidates, and must be verified **one by one**: in the `controlli.json` section of `candidati.md` every entry has its own line, `c<i> · <dove> · <the first words of testo> → <destination>`, where `i` is the entry's position in `voci` (from 0) and the destination is one of these: **a finding of `voci.json`** (the title and the class: this holds also for `fatto`, `coperto` and `superato`, which stay in `esito.json` and in the round's counts); or `scartata: <motivo>` (discarded: it is not a commitment); or `uguale a c<j>` (same as c<j>: the same commitment as another entry, which has its own destination). If an entry contains several commitments («prepare the dataset and validate the metrics»), split it into lines `c<i>.a`, `c<i>.b` (and do **not** write the line `c<i>`), each with its destination and, in `voci.json`, its `parte`. No lines that group several entries or summarise them in a list («open-questions: A, B, C»): a list on one line is how an entry gets lost without anyone having discarded it. Before moving to phase 4 check the indexes: from `c0` to `c<N-1>`, with N the number of entries, each exactly once as a line `c<i>` or as lines `c<i>.a`, `c<i>.b`… (never both), and every line with its destination; at the end of phase 6 every destination «finding of `voci.json`» points to a title that exists. The reason for a discard says **why it is not a commitment** (it describes a state, it is the same thing as another entry `c<j>`); a commitment **already done** is not a discard: it is a `fatto` finding, with where it is seen; «minor», «not important» or «a typo» are not reasons: a small but real thing stays a finding, and takes its place in the order by urgency (size is not urgency: a link to fix before a delivery due today comes before a large job with no deadline); if it stays beyond the cap you write its title in the final message. The same holds for the other candidates: a discarded one has a line with the reason.
4. **The real state**, before proposing any `parziale` or `perso` finding: check that the thing has not already happened off the tracker. A requested PR is checked with `gh pr view <N> -R <owner/repo> --json state,mergedAt`; a promised file with `git show <rev>:<path>`; an owner's reply in the comments of `tracker.json`. Write in `stato_reale` what you checked and the result. A repo other than the dossier's (a product outside the regia) has no `rev` in the material: there only `gh pr view` applies; if the check cannot be done, write «non verificabile» (not verifiable) and why, and the finding stays `parziale`.
   **Reminder about another project (M8).** A reminder or a line of `stato.md` that concerns another project (a submission, a confirmation, a deadline whose outcome lives elsewhere: often it does not write its name) is checked in that project's `stato.md`, in `progetti/<id>/stato.md`: open it, look for the thing and write in `stato_reale` the file, the `rev` (from the index, `altri_progetti`) and the line you read. If the reminder is already recorded there as happened, it is `fatto`. If you do not find the thing in any of the other `stato.md` files, write it («cercato in: …», searched in: …) and the finding stays `parziale`.
   **Decision that replaces or aligns another (M9).** For every decision or ADR of the period that **introduces or changes a prescription** governed by another document (a value, a rule, a default, a format: the verbs «sostituisce» (replaces), «allinea» (aligns), «recepisce» (adopts), «i default sono…» (the defaults are…) and references to another document are clues, not an entry condition: «from now on we keep exports for seven days» is one of them), **open the governing document** (the specification, the contract, the rules of the product's repo) at the index's `rev` (`git -C <folder> show <rev>:<path>`), and compare what the decision prescribes with what the document says. Write the comparison in `stato_reale` (what the decision says, what the document says, where), **even if** the candidate looks already `fatto` to you because the decision is written and accepted: a decision taken and a document that still says the opposite are two things, and the document is what the others read. Compare only prescriptions **still in force**: a decision that another of the period replaces is `superato`, and you compare the most recent one. If the document does not adopt it, two cases: if an **open** issue already has the alignment, the finding is `coperto` (with `issue` and the sentence that names it in `stato_reale`); if none has it, the finding is `parziale` (M9) with `azione: commento` or `nuovo-task` to align it; «the document does not mention it», when the decision changes a value or a rule the document deals with, is a misalignment and not an absence to ignore. If the document is in a repo for which you have no `rev` (a product outside the regia) or cannot be opened, write «non verificabile» and why.
   The two known false positives: documents that treat as open things already done, reminders that repeat after the thing has happened (a PR `#N` of a product repo, merged weeks earlier and still requested). If the thing has happened, the finding is `fatto`.
5. **The plan review** (section below), after the commitments are classified.
6. **The findings** in `uscita/voci.json` (format below), commitments and plan in the same file, then `esito`. If it refuses, read the errors, fix and rerun: it writes nothing until the findings are valid. After three refusals in a row stop and report the errors.

## The classes

Every finding has a class and at least one piece of evidence. The mechanism says **where** a commitment got lost, so it is mandatory for `parziale` and `perso`; for `fatto`, `coperto` and `superato` it is optional (you add it if the commitment went through an at-risk place before being saved).

| Class | When | Evidence required |
|---|---|---|
| `fatto` (done) | it happened: commit, file, merged PR, closed issue that really contains it | where it is seen |
| `coperto` (covered) #N | an **open** issue contains it: it **names the specific commitment**, that is the same object, attachment, file or check (in the body, in the declared scope or in a comment; if it is by scope, say so). If the commitment concerns **material mentioned in chat** (an image, a file, a link attached or cited), the issue covers it only if it says where that material is (a path in the repo, a link): describing its content in words is not enough, because the attachment stays in the chat. The same **topic** is not enough: an issue on the slides does not cover «three reference photos for the slides», one on the website does not cover «test the contact form». Closed issues cover nothing | the number, in `issue`, and the issue's sentence that names the commitment, in `stato_reale` |
| `parziale` (partial) | done in part, or lives only in a place no round rereads. An open issue that touches the commitment **only by topic** does not contain it and is not a live trace: the commitment is classified from its traces (`parziale` if it lives in a place no round rereads, `perso` if only historical traces remain). If the issue names a part of it, that part is `coperto` and the rest is classified the same way, with `parte`. For `parziale` and `perso`, `azione: commento` only if that issue **owns** the rest too; if it excludes it from its scope, or is only close to it, the action is `nuovo-task` or `decisione` | where it lives today |
| `perso` (lost) | no live trace: only historical traces remain (a comment on a closed issue, a past version of `stato.md`) | the historical trace |
| `superato` (superseded) | an explicit decision made it useless | the decision |

The mechanisms come from an earlier reconnaissance of the regia. Do not read its outcomes or its summary: they are the sample the reconnaissance agent is measured against.

| | Mechanism |
|---|---|
| M1 | in a document no round plans from (`open-questions.md`, ARCHITECTURE, `decisioni.md`, journal, the chat's memory) |
| M2 | only in the hot layer (`stato.md`, briefing), then rewritten |
| M3 | leftover of a report, or closed issue with parts not done |
| M4 | question or action for the owner off the tracker (chat, state, closed issue, gate that does not contain it) |
| M5 | said only in chat: promises, offers, corrections, threads |
| M6 | approved at a gate, never turned into a task |
| M7 | outside the regia's scope: unmanaged projects, chat attachments |
| M8 | state never compared with reality: phantom reminders, state diverging between projects |
| M9 | decision not propagated where it governs (product's repo) |

## The findings (`uscita/voci.json`)

```json
{"progetto": "<progetto>", "voci": [
  {"titolo": "F2: chapter 2 figures, approved in #3",
   "classe": "perso", "meccanismi": ["M2", "M6"], "issue": 7,
   "evidenze": [{"fonte": "dossier/stato.md.log", "citazione": "Still to do: … F1 and F2"},
                {"fonte": "conversazioni/<file>.md", "citazione": "F1 and F2 go in only if they are ready in draft 1"}],
   "stato_reale": "no open issue cites it; the line is there at 3f9c2a1 and missing at 8b04d7e",
   "azione": "commento",
   "proposta": "decide in or out before the draft goes to the co-authors"}
]}
```

- `fonte` is a file of the material (relative path, with `/`), `citazione` is verbatim: `esito` looks for it in the file and refuses the finding if it does not find it. Do not paraphrase inside the quotes. If the quote appears several times in the same file, `esito` refuses it as ambiguous: lengthen it, or add to the evidence `"riga": <n>`, the line of the file where it starts.
- `parte` (optional): when a sentence contains several commitments («Still to do: F1 and F2»), each finding says which one is its own (`"parte": "F2"`). Without it, the two findings would have the same key and `esito` would merge them.
- `gia_vista` (optional): the key of a finding already judged, already proposed or already flagged (from `chiavi.json`, `voci` list), when you recognise the same commitment said in other words. `esito` checks that the key exists and excludes the finding.
- `issue`: mandatory for `coperto` and for `azione: commento`, and it must be an **open** issue of `tracker.json` (`esito` checks it). If the owning issue is closed, the action is not `commento`.
- `azione`: `commento` (on the open owning issue), `nuovo-task` (new task), `scarto` (propose discarding it, with the reason), `decisione` (an owner's choice is needed).
- **Order**: the findings to propose go from the most urgent (a deadline, security, something that blocks) to the least urgent: the aggregate issue takes at most 15 of them, the others stay in `esito.json`.

## The deduplication key

Findings already judged in a previous round do not come back. The key lives in the tracker, not in a local file:

- **Rule.** The key of a finding is computed from its evidence, not from the title you write: project plus the **segment** of text where the quote starts, normalised (lowercase, without punctuation, bullets and diff prefixes), plus the `parte` if present. A segment is the piece of line between `;`, `·`, a ✋ or the end of a sentence. Two different quotes of the same segment give the same key; so do the same line in `stato.md` and in its log. Every piece of evidence gives a key: the finding carries all of them, and two findings of the same round that share a key, even through a chain of keys, become one.
- **Computation.** `tools/ricognizione/chiave.py` (`python -m tools.ricognizione chiave --progetto X --testo "…"`, run from `<prototype>`, to try it). `esito` computes it: you do not write it.
- **Where it lives.** `esito` puts in every row of the aggregate issue's table the keys of that finding, and at the bottom of the aggregate issue and of every comment a marker `<!-- regia:ricognizione progetto=X chiavi=… -->`. The material of the next round rereads it: the keys of a **closed** aggregate issue are `giudicate` (judged: accepted or discarded, they do not come back), those of an aggregate issue still open are `in_attesa` (pending), those of a comment are `segnalate` (flagged) as long as the issue carrying it stays open. A finding with one of these keys leaves the output, with the reason, and stays in `esito.json`. For this to work, whoever applies the verdicts of the aggregate issue **closes** it (Done or Discarded).
- **The limit.** A key recognises the same text, not the same idea said in other words, nor the same text wrapped at a different point. That is why you always quote the **first** occurrence of the commitment in the material, and if you recognise in `chiavi.json` (`voci` list, with title) a commitment already seen, declare it with `gia_vista`.
- **What it does not cover.** Findings beyond the cap of 15 stay only in that round's `esito.json`: if their source leaves the window, the next round does not see them again. Put them at the bottom only if they really are the least urgent. The material's tracker is cut at the end of the window, but the statuses, bodies and labels of the issues are those of the moment it was read.

## Plan review

The last phase of the round. A critical pass over the **open** plan against the project's Objective and its mandate. The aim is to see what a deterministic check does not see. **You change nothing in the tracker: you propose.**

**What you read.**
- `piano.json`: the open tasks with the graph (`bloccato_da`, `sblocca`, `catena`, `ciclo`, `parent`, `sub`) and the Objective with its body (definition of done and mandate).
- `tracker.json`: the bodies and comments of the open tasks and of the closed ones. Closed issues serve as evidence (a closed task that covers an open one), not as the object of a finding.
- `controlli.json`: the entries `voci` (dossier) and `piano` (stale Inbox, Approved never started at the end of the window).
- The commitments just classified and, if needed, `decisioni.md` and the ADRs of the material.

`campi_assenti` and the index's `piano` note say which graph fields are missing: if `bloccato_da` is missing, do not propose `dipendenza` or `ordine` findings. If the Objective is missing (`obiettivi` empty), no `deriva` findings.

**What you look for.** Five types, and only these:

| Type | When | Typical evidence |
|---|---|---|
| `superato` (superseded) | an open task has already been done another way, a decision made it useless, or a closed task covers it | the sentence of the closed task, of the decision or of the comment that does it |
| `doppione` (duplicate) | two or more open tasks ask for the same thing, or overlap for the most part | the two overlapping sentences, one per task |
| `dipendenza` (dependency) | a `bloccato_da` that is not needed (the blocker's result is not an input of the blocked task), or a task that uses another's result and does not declare it | the body sentence that uses (or does not use) the result, plus the `bloccato_da` field |
| `deriva` (drift) | a task outside the Objective's definition of done or mandate | the sentence of the mandate and that of the task |
| `ordine` (order) | the longest chain is stuck on something that could be unblocked earlier, or a task that unblocks a lot is not ready (`maturita: abbozzo`, or in Inbox or Proposal) | `catena`, `sblocca`, `maturita` or `stato` from the plan |

**What you do not do.**
- You do not repeat the entries of `controlli.json` (stale Inbox, Approved never started, lines without an issue) nor the cycles and the blocks read only in part (`ciclo`, `bloccato_da_totale`), which the brief already flags. You read them, and cite them as evidence of another finding if needed.
- You do not propose on a closed issue, nor on the Objective itself.
- You do not judge a task's quality, its estimate or its wording, unless one of the five types is present.
- You do not repeat a commitment: if an open task is superseded by a `fatto` commitment of this round, it is a `superato` finding on the task, with the same evidence.

**Precision before recall.** At most 5 plan findings enter the aggregate issue. A false finding costs the owner a read, a missed one comes back the next round. Propose a finding only if the evidence holds it up on its own. Before a `superato` finding, verify the real state as for the commitments (phase 4): the closed task really contains the thing, the file is there at `rev`. In doubt between `doppione` and two close but distinct tasks, read both bodies in full: two tasks on the same topic with different outputs are not a duplicate. Order the findings from the most useful, that is the one that removes the most useless work or unblocks the most, to the least useful.

**The format.** The plan findings are in `voci.json`, in the `piano` list, next to `voci`:

```json
{"progetto": "<progetto>", "voci": [ … ], "piano": [
  {"titolo": "#4 and #7 ask for the same glossary of terms",
   "tipo": "doppione", "issue": [4, 7],
   "evidenze": [{"fonte": "tracker.json", "citazione": "glossary of the terms used in the lectures"},
                {"fonte": "tracker.json", "citazione": "a list of the lectures' terms with a definition for each"},
                {"piano": 7, "campo": "stato"}],
   "azione": "unire",
   "proposta": "close #7 as a duplicate and carry into #4 the criterion on examples"}
]}
```

- `tipo`: one of the five. `issue`: the issues involved, all **open** in `tracker.json`. For `doppione` and for `unire` at least two are needed.
- `azione`: `scartare` (discard), `unire` (merge), `aggiungi-dipendenza` (add a dependency), `togli-dipendenza` (remove a dependency), `riordinare` (reorder), `riformulare` (reword). `proposta`: what to do, in one sentence.
- For `aggiungi-dipendenza` and `togli-dipendenza`, `issue` is `[blocked, blocker]`: `esito` checks in `piano.json` that the block is already there (to remove) or not there yet (to add).
- A piece of evidence is a quote (`fonte` and `citazione`, with the rules of the commitments: at most 25 words, verbatim, `riga` if ambiguous) or a plan field (`{"piano": N, "campo": "catena"}`, where N is a task or the Objective of `piano.json`). Sentences of the bodies, including the Objective's, are quoted from `tracker.json`; from `piano.json` only fields are quoted. A quote from `tracker.json` can say which issue it is in (`"issue": N`): useful when the same sentence appears in several issues, as in duplicates.
- `esito` refuses a `dipendenza` or `ordine` finding if `piano.json` has no `bloccato_da` for one of its issues, a `deriva` finding if the Objective is missing, and a finding that has the Objective among its `issue`.
- `parte` and `gia_vista` work as for the commitments.

**The key of a plan finding** does not come from the text: it is project, type and issues involved, plus the `parte` if present (`chiave.chiave_piano`). For `doppione`, `superato`, `deriva` and `ordine` the order of the issues does not matter; for `dipendenza` it does, because the direction matters: removing #3 from the blockers of #2 is a different finding from adding #2 to the blockers of #3. The same duplicate between #4 and #7 stays the same finding, even if the next round cites it in other words or the graph has changed. Two plan findings with the same key merge. A plan finding never merges with a commitment. Use `gia_vista` only for **the same defect** already judged, classified back then with another type or with one issue more or fewer. A different defect on the same issues, for example a missing dependency between two tasks already judged not to be duplicates, is a new finding: do not declare it already seen.

## The output, on two channels

`esito` writes, from `voci.json`:

- `uscita/commenti/<N>.md`: the `parziale` or `perso` findings with `azione: commento` on an **open** issue that owns them, one paragraph per finding: title, class and mechanisms, the quote between «», where it is today, the proposal. It is an informative comment, to publish with `regia comment <N> --body-file …`;
- `uscita/aggregata.md`: **one single** issue per round, in Proposal, with all the other `parziale` or `perso` findings (new tasks, discards, decisions), at most 15. `esito` writes its body in Italian, on this model:

  ```
  # Ricognizione <progetto> <da>–<a>: <n> voci perse o parziali da recuperare o scartare

  <periodo, chat e fonti lette>

  | | Voce | Classe | Dove sta oggi | Azione proposta |
  |---|---|---|---|---|
  | V1 | … | perso (M2, M6) | `dossier/stato.md.log:120` | nuovo-task: … |

  ## Piano

  | | Voce | Tipo | Issue | Evidenza | Proposta |
  |---|---|---|---|---|---|
  | P1 | … | doppione | #4, #7 | `tracker.json:#4` | unire: … |

  **Come rispondere.** «Decisione: tutte», «tutte tranne V3 e P2», o voce per voce.
  **Se non rispondi:** resto fermo.

  <!-- regia:ricognizione progetto=<progetto> chiavi=… -->
  ```

  The **«Piano»** (plan) section comes after the commitments and has its own cap of 5 findings, outside the cap of 15: the others stay in `esito.json` (`oltre-tetto`, over the cap). Without lost or partial findings the aggregate issue contains only the plan; with no findings in either section there is no aggregate issue. The aggregate issue stays one per round, with a single marker at the bottom, which carries the keys of both sections. Plan findings are cited P1…Pn.
- `uscita/esito.json`: all the findings, including `fatto`, `coperto` and `superato`, with key, channel and reason. It is the measure of the round.

The `fatto`, `coperto` and `superato` findings do not leave the material. Whoever publishes (the controller's operation, or the orchestrator) creates the aggregate issue with `regia task new --status proposal --body-file uscita/aggregata.md` and the comments; the reconnaissance agent never does.

## The final message

Six lines: period and project; how many findings per class and how many per channel (from `esito.json`), and the title of every finding of the `oltre-tetto` channel; how many plan findings per type and per channel; the findings excluded because already seen; the conversations not attributed or with doubtful attribution; the refusals of `esito`, if there were any. Nothing else: the result is in `uscita/`.

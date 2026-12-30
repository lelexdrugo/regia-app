# Contracts: templates to copy

## Task spec (the issue's description)

```yaml
progetto: <id>
tipo: <playbook/phase>       # e.g. paper/angle, software/adapter
dimensione: S | M | L        # S: can run without a proposal
irreversibile: false         # true ⇒ gate before the action
maturità: abbozzo | pronto
entro: AAAA-MM-GG            # optional: the date after which the task loses value or blocks something off the tracker
```

The **dispatch spec** adds (protocol §1.3):

```yaml
round: <N>
avvio: <AAAA-MM-GGTHH:MM:SSZ>   # the UTC instant at which the orchestrator writes the dispatch spec: the worker passes it to --since before the report (protocol §2 point 4)
isolamento: checkout | worktree-orca | worktree-sottoagente
dossier: <absolute path of the project's folder>   # the report goes there
push: ammesso | gate       # gate: shared repo (protocol §1.3) without instructions from the project; with gate the task goes into a worktree
integrazione: main | <parent's branch> | nessuna            # nessuna: the branch is the product, it is neither merged nor deleted
branch: "<name>@<sha>"     # only in round + 1 of an isolated task: the delivered sha to restart from (protocol §1.3, Integration, point 4); for a blocked worker or one stopped by a session error it is `sha_locale`
worktree: <path>           # only in round + 1 of an isolated task: the worktree to reuse, not a new one
sha_locale: <sha>          # only in round + 1 of a blocked worker or of one stopped by a session error: `git rev-parse HEAD` noted before the relaunch (protocol §1.3, «Blocked worker», point 3)
sha_remoto: <sha | assente>  # same: `git ls-remote origin <branch>`, «assente» (absent) if the branch was never pushed
git_status:                # same: the lines of `git status --porcelain` noted down (relative paths, no ids): the work left half done, which the worker decides, within its Ownership, whether to continue, commit or discard
  - "<XY> <path>"
```

**Target:** file, component or environment at stake.
**Change:** the concrete result to produce.
**Constraints:** invariants, things not to touch. The lines of the repo's `AGENTS.md` are not copied. Copy only:
- the rules that the dossier keeps for a product without the file ([agents-md.md](agents-md.md) §6);
- in an adopted project, the `regola` (rule) lines of «Ereditate» for the task's type, with the reference (below, «Inherited decisions»): they are rules of the product written outside its harness.

If the spec goes against a line of the repo's `AGENTS.md`, it says so here: the line and the #N that decides it (protocol §2 point 1).
**Ownership:** what whoever executes may modify; boundaries with other workers. If the task is isolated, also why (which shared file or suite). The task that creates or changes an `AGENTS.md` has in its Ownership that file and the `CLAUDE.md` next to it. It always includes the task's evidence folder, `.regia/prove/<N>/`, and for an evidence file over 50 MB `{archivio}/<N>/` (protocol §2 point 3 bis). In a worktree it holds for the files of the branch, plus its own report in the dossier and, if the worktree belongs to another repo, the evidence folder in the dossier: the rest is read only.
**Acceptance:** test or observable evidence that proves the result.
If the spec refers to another issue (the parent, a gate, a nearby task), it writes `regia task show M --comments`: the owner's answers are often in the comments, not in the body.
If the worker works on a product starting from another folder and the product has an `AGENTS.md`, the spec names it among the files to read first, with the link to the repo (protocol §1.3, «Where the worker starts from»).

*(Optional)*
- **Gate previsti:** … (expected gates)
- **Modello suggerito:** … (suggested model)
- **Budget:** …
- **Approfondimento** (deep dive; expected in Proposals and in M and L tasks; [deep-dive.md](deep-dive.md) §5), at most 12 lines:
  - Professionista: <what a professional would do that was not asked>
  - Materiale grezzo: <paths, data, primary sources>
  - Metodi e strumenti: <verifiable names of methods and tools>
  - Giudice esterno: <what, besides whoever executes and the owner, proves the result>
  - Assunzioni portanti: <ASSUNZIONE / source of each load-bearing assumption, and the contrary evidence found>
  - Lasciato fuori: <what was left out and why; if it deserves it, it is a separate Proposal>
  - Triage: avanti | chiarire | scartare  <!-- only Inbox → Proposal -->
- **Piano** (plan; expected in L Proposals, and in M ones that will become at least two issues or have a ✋ that blocks more than one task), at most 10 lines or a mermaid block of 15 nodes: template and rules in «Mandate».

A **draft** (`abbozzo`) can be a single line of intent. It becomes `pronto` (ready) when it has all five fields, its inputs are available and it fits in one unit of work. The Acceptance is observable evidence, not the judgment of whoever executes.

## Mandate (in the spec of a high-level task or in the Objective)

```markdown
## Mandato
- Obiettivo e definizione di fatto: …
- Perimetro: dentro … / fuori …
- Gate obbligatori: … (oltre a quelli del playbook)
- Budget: consumo massimo …; per i cicli, al massimo N iterazioni
- Domande anticipate (con default): 1) … [default: …]
```

```markdown
## Piano
*Previsione del <data>; dopo l'approvazione vale il tracker.*
- Linea principale: A → #N → ✋ <gate> → B (fino al fatto)
- C, in parallel with A; rejoins B
- D waits for #<external N>
```

**Plan** (`## Piano`). It is in every Mandate and in every L Proposal, and in the M Proposals that will become at least two issues or that have a ✋ that blocks more than one task. An M that stays one task writes only «Piano: un solo task» (Plan: a single task). At most 10 lines under the heading, or a mermaid block of at most 15 nodes.
- **Content:** the main line first, then one line per branch (or per several branches that start or end at the same node) with the node where it rejoins, the points where the work comes back together, the gates with what they block, the external dependencies with their #N.
- **Nodes:** a new task is a letter, an existing task its #N, a gate that is not a task ✋ and a name; a short name can go with a letter or a #N. No arrow between a container and one of its children. In the mermaid block the same nodes apply, with thick arrows (`==>`) for the main line.
- **Cap:** if it does not fit in the 10 lines, group (a container in place of its children), or split the work.

**On approval:**
- every letter becomes a sub-issue, with the letter in the title (`[#<parent> A] …`);
- every arrow becomes a `regia task block`; an arrow that goes through a ✋ of a single task is contracted (A → ✋ G → B becomes A → B; B → ✋ G does not become an edge), and G goes into B's spec;
- a ✋ that blocks more than one task becomes an issue of its own, while a ✋ that concerns a single task stays the Decision of that task: before it starts, if it comes before the task (the task stays a draft until the Decision), or at the phase it stops, with a `gate` report (protocol §1.2 point 4).

**After approval** the section admits a single change, the map in the heading: «## Piano (figli: A #N1, B #N2, …)» (children: …). Otherwise it is not updated: it is what the owner approved, and the current plan comes from the tracker (`regia plan --root <N>`).

## Worker report (`.regia/report/AAAA-MM-GG-<N>-<slug>.md`)

```yaml
---
tipo: done | gate | proposal | failed
task: <N>
riassunto: "<3 sentences: what I did, what I found, what remains (briefly: the list is in `resta`)>"
prove: ["<reference: section «References»; the task's evidence files are in .regia/prove/<N>/>", "<command or check run → outcome>"]
modello: "<model/effort used and why>"
# done only, required: one entry per line, or `resta: nessuno`
# destination: #N if an open issue already covers it, ? if not (the orchestrator reconciles it)
resta:
  - "V1: <what remains, at most 25 words> → #<N>"
  - "V2: <what remains> → ?"
# gate and failed, required; done, optional; never in proposal (a single value, definitions below)
stop_reason: runtime_error | blocked | budget_exhausted | falsified | stop_rule | no_viable_branch | decision_needed | objective_met | other
# gate only
domanda: "<the choice>"
opzioni: ["A: …", "B: …"]
consiglio: "B, because …"
se_silenzio: fermo            # or «consiglio dopo <ore>» (advice after <hours>) if the project allows it and the choice is reversible
# proposal only
relazione: consecutiva | divergente
bozza_spec: "<reduced task spec>"
# failed only
causa: "…"
ripresa: "…"
# process (always)
round: <N>                    # from the dispatch spec; if missing, 1 and say so in the body
sessione: "<id>"              # Orca worker: the Dispatch ID of the preamble; otherwise the session id if you know it, or omit
sottoagenti: <N>              # how many you launched, 0 if none
# only if you worked in a worktree (protocol §1.3)
branch: "<name>@<sha>"        # last commit: pushed for a done (delivered sha), local for gate or failed. The orchestrator integrates it
worktree: "<path>"
# checks (only if you did or received some)
controlli:
  - tipo: revisione-avversaria | rilettura | test
    modello: "<agent/model>"
    esito: ok | difetti | non-concluso
    difetti: [D1, D2]         # stable IDs in this task; elsewhere they are cited as #<task>/D<n>
# fixing task
difetti_chiusi: ["#3/D1"]
---
```
The required fields per type are flagged as a warning by the `report-fields` check (`regia check`, the `controlli:` line of `step finish`), only on new reports (date in the name from 2026-11-26): it does not reject the report and does not touch the precheck.
The body is free: details, numbers, links to files. The process fields serve the moviola, which computes `processo` from them (chronicler.md).

**`resta`** (what remains). Everything someone will still have to do for the result to be complete is an entry: a piece not done, a test not run, a decision to take, a file outside the Ownership to align, an action of the owner. It holds wherever you write it: in the summary, in the body, in a «Limiti» (Limits) section. A limit that only describes the scope of the result («holds for Orca workers») is not an entry. A limit that stops holding only if someone does something («not tested in a browser») is one.
- One entry per line, in double quotes, in the form `"V<n>: <text> → <destination>"`. In the report the destination is `#N`, if an **open** issue already covers it, or `?`. Other destinations in the report (`scartato:`, `fatto:`) make the line invalid: the orchestrator writes them (protocol §1.2 point 1). If you think an entry should be discarded, say so in the text.
- `V<n>` is stable within the task: a later round continues from the number the dispatch spec gives it, and an entry already listed in a previous round is not reused with another text. Elsewhere the entry is cited as `#<task>/V<n>`.
- A candidate rule for an `AGENTS.md` is an entry like the others, with the repo and the proposed line in the text: `"V3: regola candidata per AGENTS.md di <repo>: <riga> → ?"` (candidate rule for the AGENTS.md of <repo>: <line>; protocol §2 point 4).
- If nothing remains: `resta: nessuno`. A `done` without `resta` is not complete.
- The report is not modified after delivery: the orchestrator writes the reconciliation in `decisioni.md`.
- In the reconciliation (`#<task>/V<n> → <destino>`, protocol §1.2 point 1) three short forms are also valid: a parenthesis after `V<n>` (`#4/V1 (the test) → #2`); after a `;`, the entry of the same task without `#<task>/` (`#4/V1 → #2; V2 → #5`); for a report with `resta` lines out of form, or with a `resta` in prose, the orchestrator's list («Report without `resta`»), which covers them all when it reconciles at least as many `V<n>` as there are lines in the report, and with a single line for the prose.

Reports written before this rule applied (date in the file name before 2026-10-26) have no `resta` and are not corrected: the check ignores them. What came before is covered by the periodic reconnaissance (`references/reconnaissance.md`), which reads the reports too.

**`stop_reason`.** Why the work stopped, with a single value. If more than one applies, write the first of this list that applies:
- `runtime_error`: a tool or the environment broke, or the push failed;
- `blocked`: an input, an access or the result of another issue is missing, and it is neither a choice nor a piece of information that only the owner has;
- `budget_exhausted`: the budget, the iteration cap or the quota ran out;
- `falsified`: the evidence is valid and refutes the hypothesis, even when the falsification was set in advance; it is a `done` (protocol §2), except with `push: gate`, where the report is `gate` (§2 point 3 bis);
- `stop_rule`: a rule on the results, written beforehand (in the spec or pre-registered), says to stop this line of work for a reason other than the refutation of the hypothesis (power, precision, futility), even if the task's Acceptance is satisfied;
- `no_viable_branch`: none of the paths tried leads to the objective, and it is not a falsification;
- `decision_needed`: a choice or a piece of information that only the owner has is needed, foreseen by the spec or emerged during the work, including `push: gate` and the ✋ on a phase of the task;
- `objective_met`: the Acceptance is satisfied and none of the above applies;
- `other`: none of the above; the body says which.

Three cases on which the readers did not agree, one per sentence:
- A decision or an access that concerns what comes next, in a `done` with the Acceptance satisfied, does not change the value: it is `objective_met`, and the entry goes into `resta` (example: a `done` that leaves the owner a question about the next step).
- A pre-registered criterion not met at the last allowed iteration, with the next choice up to the owner, is `falsified`, not `stop_rule` nor `decision_needed` (example: at the third iteration).
- A budget threshold counts as `budget_exhausted` only if it is in the spec or in a policy: a threshold that the worker set for itself does not count.

On `gate` and `failed` the field is required. On `done` it is optional: if missing it means `objective_met`, and you write it when the reason is another one (for example `stop_rule` in an early stop). On `proposal` it is not used. Reports written before this rule applied (date in the file name before 2026-11-02) do not have it and are not corrected.

## References (report, `stato.md`, `decisioni.md`)

In these texts, which are also read from a clone on another machine, every path of a file or folder is a **reference**, except the cases listed below. Its form depends on where the file is, not on the machine that writes. It is always written with `/`.

| Where it is | How it is written | Example |
|---|---|---|
| in the dossier, even on a branch (the report carries `branch:`) | relative to the dossier's folder | `docs/design/contratto-3.md` |
| in the dossier, evidence of a task | `.regia/prove/` plus the task's real number (protocol §2 point 3 bis) | `.regia/prove/7/esito.txt` |
| in the experiments' data folder (`Experiment_Data`), experimental data of a paper | `{dati}/<EXP-ID>/…` | `{dati}/ALPHA-RERUN-20260927/results-pass1.json` |
| in another repo, reachable with a link | link to the repo: `blob/<sha>` for a file that backs a piece of evidence, `blob/main` for a living file, `tree/…` for a folder; lines with `#L23-L31` | `https://github.com/<owner>/<repo>/blob/<sha>/<path>` |
| in another repo, with no possible link (not versioned, not pushed) | the path inside that repo, and the repo's name | `.regia/briefings/` of `alpha` |

Never an absolute path (`C:\…`, `/c/…`, `/home/…`), never `..`. A bare root, with no segment after it (`/tmp/`, `C:\`, `\\server\`), named to talk about roots, is not a reference. A system folder with a single segment is one even when it is named to describe something: write it with the variable or with `<name>` (point «Machine locations»). `{dati}` is the only placeholder that is resolved, and it says where to look: it does not promise that the data is on this machine. For a file to open the bare name is not enough (`prove-d2.log`); the name stays for talking about a known file (`stato.md`).

- **Files and lines.** The path stands alone, the lines outside it: `".regia/report/x.md, righe 23-31 e 42-62"` (lines 23-31 and 42-62). A cited folder ends with `/`. In `prove` every entry is in double quotes, as in the template: `- {dati}/…` without quotes is not valid YAML.
- **Commands.** An entry of `prove` can be a command with its outcome. It records what was done; it is not relaunched literally. Inside a command a path is relative to the dossier, `{dati}/…` or a machine location (point below), and a folder does not need the final `/`; every other path becomes `<name>` (`<worktree>`, `<alpha>`). The outcome is said in words; if the whole output is needed, it goes in the body, in a block.
- **Machine locations.** What is outside dossier, repos and the experiments' data folder (home, agent configuration, `<runtime>`, cache, `%LOCALAPPDATA%`, `%TEMP%`, `/tmp`) does not travel to another machine: what must be kept is copied into the dossier. A sentence or a command that talks about that location names it with `~`, with the variable or with `<name>`, never in full (`diff -r skills/regia ~/.claude/skills/regia`).
- **Whole repos and worktrees.** The folder of a repo or of a worktree is called by its name (`<owner>/<repo>`, `alpha-7-sub-issue`), without a path.
- **Addresses.** `dossier:` and `worktree:` of the dispatch spec, and the `worktree:` key in the report's front matter, serve to launch a worker and for git on the machine that runs: they stay absolute.
- **Transcriptions.** A copied terminal or output, the value of a test, the text under discussion stay as they were in a fenced code block or in a `>` quotation. Inside the block or the quotation this rule does not apply. Backticks are not enough, and a table cell is not a block. A path the reader must open is not put there to avoid the rule.
- **Decision memo** (also when copied into a report): the owner reads it from the tracker, without a dossier in which to resolve. Every versioned file is a link to the repo, written in full: `blob/main/…`, even for the report itself, or `blob/<sha>` if the version matters. The rest has the form of the table, and what is in the experiments' data folder is `{dati}/…`. Never an absolute path of the machine, not even to say how to open a file locally: it does not open from a phone. The absolute path of a file that exists only on the machine is given by the chat, at the dailies ([dailies.md](dailies.md) §3).

**How to show them.** With `regia path <reference> [--project X]`, never by joining paths by hand: it gives the kind (`relative`, `data`, `absolute`, `outside`, `not_a_path`; in the prototype `relativo`, `dati`, `assoluto`, `fuori`, `non-percorso`), the path, whether a file or a folder exists (`is_folder` says which) and, if it does not resolve, the `reason`. Pass it only the path, relative to the dossier or `{dati}/…`. `absolute` and `outside` are forms to correct. A link, a command, `~/…`, `%VAR%` or `<name>` are not paths: they come out `not_a_path`, with the `reason` saying which form it is. `{dati}/…` comes out `data` and «non presente su questa macchina» (not present on this machine) until the root is configured: it means «not resolved», not «does not exist».

**What came before.** What was written before 2026-11-10 is not corrected by hand: a separate migration handles it, and the `absolute-path` check counts only what was written after. `stato.md` conforms at its first rewrite.

## Inherited decisions (`decisioni.md` of an adopted project)

An adopted project ([adoption.md](adoption.md) §5) has in `decisioni.md` the section «Ereditate» (inherited). The closing of the adoption session writes it; afterwards, the steps update it.

```markdown
## Ereditate
<!-- Adozione del AAAA-MM-GG, sessione #<S>. Righe senza data: compact-decisions non le sposta. Tetto: 8.000 caratteri. -->
- ADR-0004 · vigente · <subject, at most 12 words> · https://github.com/<owner>/<repo>/blob/<rev>/docs/adr/0004-<name>.md
- D-12 · proposta · <subject> · https://github.com/<owner>/<repo>/blob/<rev>/<path>#<anchor> · #<N>
- implicita · vigente · <the decision, at most 25 words> · confermata in #<S> · <reference to the entry of the product's register, if there is one>
- regola · <type of task> · <the rule in one line> · https://github.com/<owner>/<repo>/blob/<rev>/<path>#L<a>-L<b> · gate: sì | no
```

The comment says: adoption of <date>, session #<S>; lines without a date, which `compact-decisions` does not move; cap of 8,000 characters. «confermata in» is «confirmed in».

- **The reference is per entry.** The entry's id (ADR-0004, D-12), or file and anchor or lines; never the register alone. The link follows «References»: `blob/<rev>`, where `<rev>` is the sha of the reference branch fixed in the session (the adoption reads the right branch, not `main`). A product without a remote is cited with the path inside the repo and the repo's name.
- **The status** is one of three: `vigente` (in force), `superata` (superseded), `proposta` (proposed). The lines are those of the entries in force, of the proposed ones and of the confirmed implicit ones. A `proposta` that waits for the owner carries the #N of the issue that takes it to Proposal or Decision. A `superata` has no line (it stays in the reconstruction, `.regia/prove/<R>/`), unless the session wants it visible; then it writes `superata da <id>` (superseded by <id>). The status changes by rewriting the line, in the step that sees the change.
- **`implicita`** (implicit): a decision confirmed by the owner in the session, which is in no document. No quotes from the chats: the decision in words, and where the session confirmed it.
- **`regola`** (rule): a rule of the product that a worker does not load by itself, by type of task (adoption.md §5); `gate: sì` (yes) if it is stricter than one of the regia's, and then it is also in the Mandate's line «Gate obbligatori».
- **Where it goes.** At the top of the file, after the title, the comment and the line «Voci fino al …» (Entries up to …) with the «Riassunto», if they are there, and before the first dated entry. The lines do not start with a date, so they are not entries. The compaction, only with the prototype (SKILL §5), never moves them (`regia compact-decisions`), and it puts the section back before the entries if it ends up among them.
- **Cap: 8,000 characters** for the section, which stays in the file even after every compaction and must leave room for the dated entries within the 15,000 to which the compaction brings the whole file back. If the lines do not fit, first they are shortened: no subject, only the id, the status and the link. If they still do not fit, the reference per entry stays and the cap is not circumvented: the closing of the session stops, and the choice goes to the owner in a Decision. The possible ways are a higher cap, which leaves less room for the dated entries, or part of the lines in another file of the dossier. The lines are never grouped by register.
- The rest of `decisioni.md` does not change: the choices of the session and of the later work are dated entries. A new decision on the product, also recorded in the product's register, refers to its entry (protocol §1.2 point 3).

## Evidence manifest (`.regia/prove/<N>/MANIFEST.json`)

Evidence that does not go into git (a file over 50 MB, sensitive evidence: protocol §2 point 3 bis) has in its place a manifest entry, in the task's evidence folder. One file per task, committed like the other evidence. The report cites the manifest (`.regia/prove/7/MANIFEST.json`). `{archivio}/…` is not a form of «References»: it appears only in the manifest, which is not a report nor `stato.md` or `decisioni.md`, and there it names a location without resolving it.

```json
{
  "task": 7,
  "voci": [
    {
      "radice": "{archivio}",
      "percorso": "7/misure-grezze.parquet",
      "byte": 73400320,
      "sha256": "9f2c4e0b7a1d3f5e8c6b4a2d0e9f7c5b3a1d8e6f4c2b0a9e7d5c3b1a0f8e6d4c",
      "sede": "archivio",
      "nota": "raw measurements; the report cites misure.csv, in the same evidence folder"
    },
    {
      "radice": "{dati}",
      "percorso": "OPS-ESEMPIO-20261101/inventario.txt",
      "byte": 2048,
      "sha256": "3b8e1f0c9d7a5e2b4f6c8a0d1e3f5b7c9a2d4e6f8b0c1a3e5d7f9b2c4a6e8d0f",
      "sede": "delicata",
      "nota": "cluster inventory; content not read"
    }
  ]
}
```

- `radice` (root): where the file is. `{archivio}` for a file over 50 MB; for sensitive evidence the root where it is, in the form of «References» (today `{dati}`).
- `percorso` (path): relative to the root, with `/`.
- `byte`: the exact size. `sha256`: the file's hash, 64 lowercase hexadecimal digits.
- `sede` (location): `archivio` (the file is in `{archivio}`) or `delicata` (sensitive: it stays where it is, outside git).
- `nota` (note): optional. What it is, without saying its content.
- Never credentials or their paths: a file that is a credential has no entry.

`{archivio}` is chosen by `regia init`, which does not do it yet: until it exists, an evidence file over 50 MB leads to a `gate` report. The resolver does not know it.

## Decision memo (comment on the issue in Decision)

```markdown
**Decisione richiesta: <question in one line>**
- **Contesto:** <what the task wanted and what came out of it, in two sentences of plain words>
- **Fatto:** <3 lines>
- **Prove:** <full link to the repo, or `{dati}/…`>
- *(if needed)* **Criterio:** <what the choice between the options rests on, in one line>
- **Opzioni:** A) … · B) … · C) …
- **Consiglio:** B, because …
- **Se non rispondi:** resto fermo   <!-- (I stay stopped) or: «procedo con B dopo <ore>» (I proceed with B after <hours>; only reversible, if the project allows it) -->
- *(if needed)* pagina locale: `.regia/briefings/<file>.html` of `<project>`
```

Memo fields: «Decisione richiesta:» (Decision requested:), «Contesto» (Context), «Fatto» (Done), «Prove» (Evidence), «Criterio» (Criterion), «Opzioni» (Options), «Consiglio» (Advice), «Se non rispondi» (If you do not answer), «pagina locale» (local page). The answer is a comment with "Decisione: …" (Decision: …). The regia's chat does it with "per #N scelgo …" / "for #N I choose …", signing the comment with `--on-behalf-of-owner` (SKILL §2).

**The memo reads on its own.** Whoever opens it from the tracker, from the brief or from the phone does not have the dossier, has not read the report and does not remember the spec. It is the rule «every spec is self-contained» (SKILL §3) applied to the memo, for every project, for the questions of a Proposal (in the body or in the comment that carries them) and for the memo copied into a report.
- **Context.** What the task wanted (the spec's Goal) and what came out of it (the report's `riassunto`). If there is no report: «not done yet». «Fatto» says what emerged that makes the choice necessary, and does not repeat the context.
- **Project.** At its first occurrence the project's name is followed by about five words on what it is («alpha, a video course of animated lessons»).
- **Acronyms and jargon.** An acronym (`C3`, `V5`, `D2`, `F11`) or a word that someone who does not know the regia or the project's field would not understand is spelled out at its first occurrence, with its meaning in words, or replaced with those words. For example `quota`, `spec`, `memo`, `IA` (AI) and `thread`, left unexplained in the memos that were tested. The letter of an option (A, B) stays as it is. A `#N` has its link the first time.
- **Files.** A file to open follows the point «Decision memo» of «References», above: it is not repeated here. A name cited only to talk about it (`AGENTS.md`) says which repo it belongs to. What cannot be resolved is declared («I cannot find where `C3` is defined»), not copied as it is.
- **Several questions.** A memo with several questions sits in a single comment. The questions have a single number, 1, 2, 3, and the answer uses it («1: A; 2: B»): an internal acronym of the work does not serve as a number. A question added later is a new comment that starts with «**Decisione richiesta: …**» (the matrix and the dailies look for the last comment with that opening, [dailies.md](dailies.md) §1.5) and repeats the Contesto line. Or the whole memo is rewritten, with all the questions still open.

Memos written before this rule are not corrected: the dailies translate them ([dailies.md](dailies.md) §3).

**Variant: deep-dive session** («approfondire … con te»: go deeper into … with you; [deep-dive.md](deep-dive.md) §4), when the gaps are too many for three questions:

```markdown
**Decisione richiesta: approfondire <task or project> con te**
- **Contesto:** <what the task wanted, in two sentences, as in the memo above>
- **Fatto:** <what I already examined in depth on my own, in 3 lines>
- **Lacune:** <gaps: the 3–5 things only you know, one line each>
- **Opzioni:** A) open the session: "regia: approfondisci #N" / "regia: deep-dive #N" in a chat (from the desk or from the project's folder) · B) answer the first three gaps here · C) go on with the defaults: <…>
- **Consiglio:** A, because …
- **Se non rispondi:** resto fermo
```

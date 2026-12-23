# AGENTS.md and CLAUDE.md of dossiers and products

What the regia writes in the instruction files that a session loads by itself when it starts from a repo, when it creates them and when it changes them. It applies to every kind of material: code, paper, slides, website, business plan.

## 1. What they are for

A session that starts from the folder of a repo, launched by the regia or from a clone without the skill, loads the instruction files of that repo by itself: Claude reads `CLAUDE.md`, Codex reads `AGENTS.md`. A session that starts from another folder does not see them.

The skill and the harness are two distinct things. The skill contains the regia's operating rules, the same for every project. The harness is the set of instruction files of a repo (`AGENTS.md`, `CLAUDE.md`, rules, references, the repo's skills): it belongs to the repo and evolves with its rules and its practices. This reference says only which lines the regia writes and maintains inside a harness, its fields (§3); the rest of the harness the regia does not rewrite and does not reorder.

The file carries two things the material does not show: the rules needed not to make mistakes, and where the plan and the state are. It is not the plan, it is not the state and it is not a guide to the repo.

That these files improve the work is a hypothesis, not a fact: cold clones and real cases put it to the test, and there is evidence against it. That is why the file stays short and every line must earn its place (§4).

## 2. The two files

- `AGENTS.md` is the real file: the regia's lines go there.
- The `CLAUDE.md` the regia creates has a single line, `@AGENTS.md`, and nothing else: a rule written only there would not reach Codex.
- In a repo that already has a `CLAUDE.md` of its own, the regia does not rewrite it. The minimum is that a Claude session reaches the regia's lines: the file contains an `@AGENTS.md` line. If it is missing, the task that has `CLAUDE.md` in its Ownership adds it, as the only change to that file; a worker that finds it missing without the file in its Ownership puts it in `resta` of the report.
- **The two files go together.** Whoever writes regia lines in an `AGENTS.md` of a repo that has no `CLAUDE.md` creates `CLAUDE.md` with the single line `@AGENTS.md`; if the repo has a `CLAUDE.md` without that line, they add it (point above). The only exception is the repo that does not admit the regia's lines (§6, «Repo with its own harness»).
- They sit in the root of the repo.
- **A file that already exists is never overwritten.** It changes for the events of §7, one line at a time, like any other file of the repo. The files that the owner's products already have, written by hand, are aligned with the rules of the brownfield case (§6).

## 3. The seven fields

The fields are the lines the regia writes and maintains. There are at most seven, each a section with one of these titles, and among themselves they come in this order; in the dossier only, after the fields, the sections of the rules of products without a file may come (§6). **An empty field is not written**: no title without lines, no «none».

The titles are structure of the regia, and the regia's structure is in English: they are these in every repo, whatever language it uses. The lines under the titles are in the language of the repo's documents.

| Field | Title | What it contains | Form of a line |
|---|---|---|---|
| 1 | `## What this is` | what this repo is and for whom | prose, at most two lines |
| 2 | `## Commands` | commands actually tested: build, checks, tests | `` `<command>` ``: what it does or tests (proven YYYY-MM-DD) |
| 3 | `## External constraints` | constraints that come from outside: venue, license, client | the constraint (source, date) |
| 4 | `## Decisions and invariants` | decisions and invariants the material does not show | the rule (#N, or the date of the `decisioni.md` entry that decides it) |
| 5 | `## Don'ts` | what is not to be touched, and what goes through a person | the prohibition (#N, the date of the `decisioni.md` entry, or the source with the date) |
| 6 | `## Where the truth lives` | where the plan, the state and the sources are | «Before X read Y.», or where a thing is |
| 7 | `## Definition of done` | the check that must pass for a piece of work to be finished | `` `<command>` `` passes, or the check that must succeed |

- The origin is mandatory in fields 3, 4 and 5: without it, the line cannot be verified (§4, question 3).
- A command of field 2 was actually run by whoever writes the line, in the repo, on the date written. A command nobody has run does not go in.
- In the file of a product into which lines of a playbook template were copied, the origin of the copy is a line `<!-- template: <playbook>@<sha> -->`, where `<sha>` is the commit of the regia repo (`{{REGIA_HOME}}`) from which `templates/<playbook>/AGENTS.md` was copied. It sits right before the regia's first field: in a file the regia creates it is the first line of the file.

**The rest of the harness.** The file can have other sections, and the repo other instruction files (rules, references, the repo's skills): they follow the repo's rules and practices. The regia does not restructure the harness: to make room for its fields it does not rewrite, reorder or move the repo's sections and files. The lines the regia writes on its own, at birth (§6) and for the events of §7, sit in the fields' sections. A task that has a harness file in its Ownership changes it the way it changes the repo's code, with the repo's rules and practices, even outside the fields (for example a line of the repo that the material has made false).

**Where the fields go.** In a file the regia creates there are only the fields (and, in the dossier, the sections of §6). In a file that already exists, the regia's fields stay together, in the order of the table: the first one that goes in goes at the end of the file, after the repo's content; every field that goes in later goes in its place among the regia's, after the preceding field that is there or, if there is none, before the next one.

**No duplicates.** A line that `AGENTS.md` already says, in a section of the repo, is not repeated in a field: it does not pass question 1 of the test (§4). A rule that sits only in a file Codex does not load (`CLAUDE.md`, rules, references) does not reach every session: it can go into a field, if it passes the other two questions.

## 4. The admission test

A line goes in only if it passes all three questions.

1. **It cannot be derived from the material.** It is not already written in the repo (README, configuration, code, text, the rest of `AGENTS.md`) in a place that the work makes Claude and Codex open anyway.
2. **Without it, an agent makes a concrete mistake.** You can say which mistake it prevents: a wrong command, a file touched that should not have been touched, a choice already discarded made again, a second plan opened. «Write clean code» or «be careful with the tests» do not pass it.
3. **It can be verified.** There is a command to run, a source with the date or a #N with the decision.

Whoever writes a line can answer the three questions. If they cannot answer one, the line does not go in.

## 5. What stays out

- Overviews of folders and files: they can be derived from the repo.
- The plan, the state, who does what: they are in the tracker and in `.regia/`. The file says only where (field 6).
- Summaries of the material written by a model. The structure arises by itself and a line goes in for an event (§7): no model summarises the material.
- The regia's rules: they are in the skill, and the file does not repeat them. The exception is the minimum for whoever works without the skill, in field 6 of the dossier (§6, «Dossier»): it passes the test because without it a session from a clone opens a second plan, and it is verified against the origin the line carries: the point of the regia protocol the rule comes from.
- Credentials, paths of credentials, absolute paths of the machine.
- In the playbook templates: owner, tracker, repo names and paths. The values are taken from the configuration when the file is born.
- In the file of a product, the dossier: at most a pointer, one line in field 6, and only if the product's repo is private.

**A short file.** The caps count the regia's lines, not the whole harness: the non-empty lines inside the sections of the seven fields and, in the dossier, inside the `## Rules for <product>` sections (§6), titles included. The other sections of the file do not count. If the repo already had a section with the same title as a field, that section is the field: the regia writes its lines in it and the cap counts it whole. The cap can then turn out exceeded by the repo's lines: that is a warning, not an error. The caps are hypotheses still to be calibrated: 40 lines in the dossier, 120 in the product. No check measures them: whoever creates or changes the file verifies them by hand (§9). Before exceeding them, remove the regia's lines that no longer pass the test.

## 6. When it is born

### Dossier
- Whoever creates the project writes it (new-project.md, step 3), with the values of the registry: the objective with its #N, the tracker with the project's label, `.regia/`, the products. If the file already exists, they do not overwrite it: they add field 6, if missing, as «Repo with its own harness» below says.
- Field 6 of the dossier also says what to do without the skill. One form, with the values taken from the configuration; the title is the one of §3, the lines are in the language of the dossier's documents (here in English):

  ```markdown
  ## Where the truth lives
  - The plan lives only in the tracker <tracker>, label `progetto:<id>`; the objective is #<N>. Do not open a second plan (to-do lists in a file): a new idea is an issue in Inbox.
  - Before working read `.regia/stato.md` (situation and next steps) and `.regia/decisioni.md` (decisions, with the reason).
  - The products are in separate repos: <product>, … Before changing one read its `AGENTS.md`.
  - Without the regia skill: the result of a piece of work goes in a report in `.regia/report/`, and the status of tasks is not changed (regia protocol, §2 points 4 and 6).
  ```

- `regia project new` writes the two files. Whoever writes or changes them by hand (a dossier that already exists) commits them and pushes them in the dossier before launching work that depends on them (new-project.md, step 3).

- When the products of the registry change (`regia project set --products`), the command itself realigns the products line in field 6; the changed file must be passed to `regia checkpoint --project <id> --file AGENTS.md` (or to `step finish --file`). It is an event of §7, not a rewrite of the file.
- A project without products has its work in the dossier: the same file grows with the same fields.

### Product
- It is born with the **first task that works on it**. The orchestrator that writes that spec puts `AGENTS.md` and `CLAUDE.md` in the task's Ownership (protocol §1.2 point 8). The worker writes them from the fields and, if it exists, from the playbook template (`{{REGIA_HOME}}/templates/<playbook>/AGENTS.md`), with the origin line (§3). If the template does not exist, the file is born from the fields alone.
- If the product already has a harness of its own, the same task does not restructure it: it adds, as «Repo with its own harness» below says.
- The lines that the dossier keeps for that product (below, «Rules of a product without a file») the worker copies into the new file. The orchestrator removes them from the dossier, in the step that reads the report, and only when the file is in the product: pushed, integrated if the task was isolated, approved if the push was a gate. Until then they stay where they are.
- The task creates the file only if its absence is not intended. If the dossier's section for that product says that the file does not go into the repo, with the #N that decides it, the file is not created and the rules stay in the dossier.
- On a shared or public repo, creating the file is a push like the others: it goes through the push gate (protocol §1.3). A push on a public repo stays in Decision, even if the repo is the owner's, unless the project's instructions written by the owner say otherwise (protocol §1.3: the mandate, or one of their Decisions reported in `decisioni.md`).
- **The playbook template** carries the rules common to a type of project. It is copied into the repo at birth, citing the origin. Whether the template is more recent than the copy is checked by hand today, because no check does it (§9), and the orchestrator decides whether to update.

### Repo with its own harness (brownfield)
A repo has a harness of its own if, when it enters the regia, it already has at least one instruction file for agents: `AGENTS.md`, `CLAUDE.md`, rules or references. It keeps it. The regia does not replace it and does not restructure it (§3, «The rest of the harness»):
- it does not overwrite the files and, to make room for its fields, it does not move, reorder or rewrite the repo's sections;
- at birth (the dossier when the project is born, the product at the first task) it adds only what the birth writes and what the harness does not already say (§3, «No duplicates»): in the dossier field 6; in the product the lines of the playbook template that pass the test, with the origin line (§3), so that the check on the more recent template (§9) applies to a partial copy too. The fields sit where §3, «Where the fields go», says; if `AGENTS.md` or the `@AGENTS.md` line in `CLAUDE.md` is missing, they are added as §2, «The two files go together», says;
- after the birth, the regia's lines go in one at a time, for the events of §7;
- if the repo does not admit the regia's lines (a repo of other people, or a rule of the repo that forbids it), the lines stay in the dossier's section for that product (below, «Rules of a product without a file»), which says so with the #N that decides it.

The code and its harness on one side, the dossier the regia creates on the other, advance separately: each with its own rules.

### Dossier and product coincide
It is the exception of new-project.md, step 2, with its conditions. There is only one file: the product's fields, and in field 6 the dossier's pointers too. It is the dossier's file: the orchestrator changes it in the step (§7), unless an active piece of work in the same checkout has it in its Ownership; then the change waits for the end of that work, or goes through that task.

### Rules of a product without a file
The product's file may not exist yet (the rules that emerged at the birth of the project, before the first task) or may not be able to exist (a repo of other people, where the push gate does not admit it). Then the rules sit in the dossier's `AGENTS.md`, in a `## Rules for <product>` section (with the product's name) after the seven fields, with lines in the form of the fields and the same admission test. They reach the worker with the spec: the orchestrator copies them into the Constraints, because a session that starts from the product does not load the dossier. They count in the dossier's cap.

## 7. When it changes

The file changes for an event, never for a periodic summary. There are four events:
1. a decision of the owner that changes a rule (protocol §1.2 point 3);
2. the same mistake seen the second time, with the two references (reports or comments) in the `decisioni.md` entry: it is the threshold of the owner's preferences, the second occurrence;
3. the material making a line false: a changed command, an expired constraint, a moved file. The line is corrected or removed;
4. a judgement of the orchestrator, with the reason in `decisioni.md`.

Every new line passes the test of §4 and carries the origin where §3 asks for it. The message of the commit that changes the file cites the event: the #N, or the report.

**Who writes.**
- The orchestrator, in the step. It changes the dossier's file itself and passes it to `step finish --file`. It changes a product's file with a task that has it in its Ownership (protocol §1.2 point 3).
- A worker that has the file in its Ownership, only for one of the events above: the spec that asks it to (event 1 or 4, decided by whoever wrote it) or the material making a line false (event 3). An answer of the owner counts as a spec that asks for it (event 1) (protocol §1.1, «A comment is not always an answer»: signed «— il titolare, via chat» or written by hand on GitHub, never a `chat` comment or a «Consultazione:» one) if it asks for the line, on the task or on an issue that the spec tells it to read; on another issue it does not count. The commit of the file cites that comment, with its link, as the origin of the line. If however the answer goes against the spec or against another written decision (a `decisioni.md` entry, an ADR, a line of `AGENTS.md` with its #N), the worker does not apply it on its own, even if the file is in its Ownership: it asks the owner for an explicit confirmation citing the conflict, and if it has nobody in front of it the report is `gate` with `stop_reason: decision_needed`, which cites the answer, the part of the spec or the decision in conflict, and the question (protocol §2 point 4). A mistake seen only once is not an event: it stays a candidate in `resta`.
- The chat that creates a project (new-project.md, step 3).
- A worker that sees a candidate rule and does not have the file in its Ownership does not touch it: it puts the rule in `resta` of the report (contracts.md, «Worker report»).

**Proposal or not.** The file follows the rules of the repo it sits in, like the code: the regia updates it when needed, without a gate of its own. It makes a Proposal only if the change is critical or delicate, as for the other project choices: for example if it removes a prohibition or an external constraint, or if it changes, without a new decision, a line that comes from a decision of the owner. The gates do not change: a push on a shared or public repo stays in Decision for this file too, unless the project's instructions written by the owner say otherwise (protocol §1.3).

## 8. Who reads it, and a spec that goes against a line

- Whoever changes a product starts from the product's folder: the session loads the file by itself. The report goes into the dossier of `dossier:` (protocol §1.3, «Where the worker starts from»).
- Whoever works on a product starting from another folder (a review, an analysis, a judge) does not load the file: the spec makes them read it (contracts.md, «Task spec»).
- The orchestrator reads the product's file, and the dossier's section for that product, before writing a spec on that product (protocol §1.2 point 8). It does not copy the file's lines into the spec; it copies into the Constraints only those of the dossier's section.
- **A spec can go against a line only by saying so**, in the Constraints, with the line and the #N that decides it. If it contradicts it without saying so, the worker does not choose between the two: report `gate` with `stop_reason: decision_needed`, which cites the line and the part of the spec (protocol §2 point 1).

## 9. Checks

The checks are warnings of `regia check` and of the brief's «Off the tracker» section (`outside_tracker`), and they correct nothing. Four exist (`harness-missing`, `harness-claude-md`, `harness-path`, `harness-stale`); the items of the list without a check, and the parts a check does not see, are verified by hand by whoever creates or changes the file, before the commit, and the outcome, with the sha of the checked file, goes in an entry of `prove` of the report (for the orchestrator, in the `decisioni.md` entry of the change). A product is checked only if it has a clone on disk: without one, `regia check` gives a warning («harness di <repo> non controllato», harness of <repo> not checked) and no item. `step finish` looks only at the dossier's files.
- `AGENTS.md` is missing in a dossier or in a product of the registry, unless the dossier's section for that product says, with the #N, that the file does not go in: `harness-missing`. The check does not know the exception: for a product excluded that way the item is a false positive;
- `AGENTS.md` has regia lines and `CLAUDE.md` is missing, or does not contain an `@AGENTS.md` line (§2): the only requirement on a `CLAUDE.md` the regia did not create. `harness-claude-md` looks only at the dossier and is stricter: it flags the file that is missing or that is not the single line `@AGENTS.md`, the file the regia creates (§2). In the products it stays by hand;
- a path cited in the regia's lines does not exist: `harness-path`, in the dossier and in the products. It looks at the whole file, not only the regia's lines, but only at relative paths cited between backticks, outside fenced blocks, that end with `/` or have a known extension; a file name without `/` exists if it sits in a subfolder. A path written another way stays by hand;
- the regia's lines exceed the cap (§5): by hand, no check does it;
- the playbook template is more recent than the copy, only in the files with the origin line (§3): by hand, no check does it;
- a decision that changes a rule of the product is more recent than the last commit on the file: `harness-stale`, only for the `AGENTS.md` of a product with a folder of its own; for the dossier's file it stays by hand. There is no marker: the check takes the dated entries of `decisioni.md` and of its archives that are more recent, by day, than the last commit that touched the file, that name the product (or cite `AGENTS.md`, if the project has only one product) and that contain a word of rule change. An uncommitted change does not count as a commit; a file never committed has no date, and the comparison is skipped.

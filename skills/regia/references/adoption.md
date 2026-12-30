# Adoption: a project born elsewhere

A project born outside the regia (a software, a paper, a thesis, a course) already has a context: written and implicit decisions, a plan, rules, open threads, branches, chats. A project born in the regia keeps it in four places: the Objective with the mandate, `decisioni.md` with the why, the plan in the tracker, and `AGENTS.md`. **Adopting means rebuilding those four places with references to the material, without copying it**, so that the project goes on like one born in the regia: no decision already taken is lost or contradicted, the open threads restart from where they were, the project's method stays in use. The caps of `decisioni.md` (30,000 characters) and of `stato.md` (60 lines), which hold here too, also require it.

When: the owner says "regia: adopt <project, folder or repo>" / «regia: adotta <progetto, cartella o repo>», or an approved Proposal of the desk says that the idea is a project that already exists. For a project that is born now, [new-project.md](new-project.md) applies; this file uses its steps 2 and 3 to register.

**Perimeter.** The regia directs **the owner's part**, even when other people work on the project. The team's tracker stays the source of the others' work: the regia reads it and refers to it, without copying it, and writes there only where the session (§3) says so, and always with a gate, because writing there goes outside (SKILL §3). Out of scope here: the whole project of several people, the entry from the app, the papers' workspace.

**The phases in short.** The numbers are the sections of this file.

| Phase | Who | Where it writes | Ends with |
|---|---|---|---|
| 0. Registration | orchestrator | registry, tracker, new dossier | registered project, the three tasks of the adoption |
| 1. Inventory | worker | `.regia/prove/<I>/` | the files by role, the branches, the sessions |
| 2. Reconstruction | worker | `.regia/prove/<R>/`; extracts in `<runtime>/materiale/` | references, candidates, conflicts, rules, agenda |
| 3. Adoption session | owner with the chat | Objective, `decisioni.md`, the dossier's `AGENTS.md`, tracker | topology, branches, mandate and Plan, «Ereditate» |
| 4–7. After the session | orchestrator and workers, at every step | like a project born in the regia | — |

This procedure is not final: the first pilot refines it and a second one measures it. A change to it is a change to the regia's contracts: it goes through Decision (SKILL §3, «Mandatory gates»).

## 0. Registration: who registers what, and when

The inventory and the reconstruction need a #N and an evidence folder before the session fixes the topology. This is why the project is registered **first**, with the separate dossier, which is the norm.

1. **Register** as in [new-project.md](new-project.md) steps 2 and 3, outside a step, because the project does not exist yet: `regia project new --id <id> … --repo proj-<id> --products <owner>/<repo>,…`. The repos the project already has are **products**, never the dossier. A clone that does not sit next to the dossier is registered afterwards, with `regia project set --locations`. A **product without a remote** does not go into `--products`, which wants `<owner>/<repo>`. Before registering it, ask the owner which remote repo to create, private, by the rule «nothing useful only locally»: the owner creates it, or you do after their answer. Until the remote exists, the inventory reads the product locally (§1, «Product without a remote»). Objective and definition of done are **provisional**: the orchestrator derives them from the product's README and documents, and writes in the Objective's body, in the owner's language, «Adoption in progress: provisional mandate, the adoption session #<S> fixes it». The dossier's `AGENTS.md` is born as always; the product's is not touched (agents-md.md §6, «Repo with its own harness»).
2. **Create the three tasks of the adoption in the first step** (protocol §1, from `regia step start --project <id>`), children of the Objective, with `regia task new --parent <Objective> --body-file <spec>`:
   - **I, inventory**: Approved and ready, with the complete spec written by the orchestrator (contracts.md, «Task spec»; size S). Target: the products; Change: §1; Ownership: `.regia/prove/<I>/`; Acceptance: `inventario.md` with all the items of «Output». A worker executes it, like every task: report and evidence.
   - **R, reconstruction**: Approved and draft (size M). The step that reads I's report completes the spec (§2).
   - **✋ S, adoption session**: Approved and draft, with one line of intent. The step that reads R's report takes it to **Decision**, with the memo of §3 and the label `sessione` (`gh issue edit <S> -R {{TRACKER_REPO}} --add-label sessione`, or `session` on a tracker set up in English; protocol §1.2 point 6). Before that, it does not appear among the items waiting for the owner.

   Edges: `regia task block R --by I`, `regia task block S --by R`.
3. **Provisional topology.** Until the session the dossier is separate, and nothing else is done. If the conditions of the exception of new-project.md step 2 can hold (a software with a single product, with no external synchronisations nor parts meant to become public), the session may choose the dossier that coincides with the product (§3). The move is a task: `.regia/` enters the product, `regia project set --repo`, and the provisional repo stays read-only with the evidence of I and R.
4. **Measured adoption.** If the adoption is also the measure of the procedure, with a list frozen by the owner before any reconstruction, R is also blocked by the issue of that gate. The coverage is counted on R's output **before** the session: this is why that output is an evidence file and not a comment.

## 1. Inventory by roles

**What.** Read-only and without models, the inventory lists what the project has and where. It classifies the files by the **role** they have, not by the name of the method. There are seven roles plus one:

| Role | Signals (name, folder, heading, front matter) |
|---|---|
| harness | `AGENTS.md`, `CLAUDE.md`, `.claude/`, `.agents/`, rules and skills for agents, instructions for Copilot or Cursor |
| decisions | `docs/adr/`, `adr/`, `decisions/`, decision registers; entries with an id and a status field («Status», «Stato») |
| plan | roadmaps, phased plans, milestones, to-do lists with checkboxes, `tasks.md` |
| spec | requirements, specifications, acceptance criteria, PRDs; `.specify/`, `openspec/`, `_bmad/` |
| open questions | lists of questions, sections «Open questions» or «Da chiarire» (to be clarified) |
| roles and routing | who decides what, who reviews, which skill or agent for which change: `CODEOWNERS`, `CONTRIBUTING`, review rules |
| prompts | `prompts/`, `*.prompt.md`, prompt templates |
| to classify | a document (text, markdown, notes) that no row recognises |

A file with several roles (a plan that also records decisions, a dated register that is also a convention) has them all, and is marked **mixed**: the session says which role holds for which part. Code and data are not classified file by file: the inventory counts them by folder. The README is a document like the others: its headings go through the table, and a section «Roadmap» or «Decisions» gives it that role.

**How to read «without models».** The lists come from the commands below, and the role comes from the signals of form in the table: path, name, headings, front matter and `git log`. No model reads the content to judge or summarise it. The worker that does the round by hand applies one row of the table and, for each file, **notes the row it used**. Where a judgment would be needed (an ambiguous signal, two rows that exclude each other), it does not decide: the file goes to «to classify», with the reason. The harness files are read in full, because points 8 and 9 below look for precise lines: the lines found are cited with the reference, without paraphrase. The notes serve the future inventory tool, which will cover only the roles that recur. The first round of every project is done by hand, with the commands below.

**Where to start from: branches and worktrees, never only `main`.** For each product:
1. The local state, as it is: no `fetch`, `pull`, `checkout`, `switch` or `stash`. The inventory notes the date of the last fetch (that of `.git/FETCH_HEAD`). With `git -C <clone> ls-remote origin`, which writes nothing, it notes the remote's branches that have no local ref or are at a different sha. If they are needed, the session brings them in: an update is its choice, followed by a round of I.
2. The default branch: `git -C <clone> symbolic-ref refs/remotes/origin/HEAD`.
3. `git -C <clone> worktree list --porcelain`, and for each worktree `git -C <worktree> status --porcelain`: the uncommitted changes are noted, with the worktree and the path. They serve §7, and the reconstruction reads them separately (§2).
4. `git -C <clone> branch -a`, and for each branch `git -C <clone> rev-list --left-right --count <default>...<branch>`: how many commits ahead and behind, with the date of the last commit.
5. The repo's open PRs and issues: `gh pr list -R <owner>/<repo> --state open`, `gh issue list -R <owner>/<repo> --state open`. For a team's tracker the links are noted, without copying the texts.
6. The Claude and Codex sessions of **all** the folders, the clone and each worktree, only with the prototype (SKILL §5; without it, the inventory says that the sessions were not listed), from `<prototype>`: `python -m tools.conversazioni elenca --cartella <folder> --json`. Into the evidence go, per folder, the number of sessions, the first and the last date; titles and ids stay in the material (§2).
7. The files by role, read **at the `rev` of each branch that counts**: the default one and each branch ahead of it (`git -C <clone> ls-tree -r --name-only <rev>`, `git -C <clone> show <rev>:<path>` for headings and front matter). A file that differs between branches (`git diff --quiet <rev1> <rev2> -- <path>` returns 1) is listed with both `rev`s; an identical one, with the default branch's `rev`.
8. The product's **rules on personal data** (diaries, assessments, data of people who are not the owner), with the reference to the line that dictates them: §8 needs them before any extraction.
9. The **candidates for conventions** (§6): the files the project updates as it goes, such as registers, next steps and milestone status. There are two signals: a file changed in several commits always together with other files (`git -C <clone> log --format=%h --name-only -- <path>`), or a file made of dated entries or checkboxes.

**Product without a remote.** Points 1 and 5 are not done, and «no remote» is written. The default branch of point 2 is that of `git -C <clone> symbolic-ref --short HEAD` in the main clone, marked «to confirm in the session». The references use the form without a link of contracts.md, «References»: the path inside the repo and the repo's name, with the `rev` next to it.

**Output.** The file `.regia/prove/<I>/inventario.md` (inventory), with the `rev` of each branch of each product (the cursor of §7 starts from there). For each file there are roles, branch and `rev`, the row used and the date of the last commit; then come branches, worktrees with uncommitted changes, PRs and issues, sessions per folder, rules on personal data, candidates for conventions and «to classify». It is committed with I's report. References as in contracts.md, «References»: the product's files with the `blob/<rev>` link, never an absolute path.

## 2. Reconstruction

The orchestrator gives it to a worker, task R, with a self-contained spec (contracts.md, «Task spec»). The spec has:
- **Target:** I's inventory and the products;
- **Constraints:** the filter of §8, if the inventory found rules on personal data;
- **Ownership:** `.regia/prove/<R>/`.

The worker reads the versioned files at the inventory's `rev`s, not from the checkout. The uncommitted changes the inventory lists it reads separately, from their worktree and without touching them. It cites them with the worktree's name and the path, with the mark `locale` (local). A `locale` entry never becomes `vigente` (in force) by itself: it is a question for the session. The worker creates no issues and does not write in the product. The output is `.regia/prove/<R>/ricostruzione.md` (reconstruction), in seven parts.

1. **References per entry, with the status.** Each written decision goes in with the reference to the **single entry**: the id (ADR-0004, D-12) or file and anchor. With it go its status (`vigente`, in force; `superata`, superseded; `proposta`, proposed), what supersedes it, and its subject in at most 12 words, which is a label and not a summary. The status is the one the document declares; if it declares none, the worker deduces it and writes it with `(dedotto)` (deduced), which becomes a question for the session. The format is that of the lines of contracts.md, «Inherited decisions».
2. **Conflicts between documents**, like the reconnaissance agent's M9 check ([reconnaissance.md](reconnaissance.md), «Phases», point 4). For each decision in force that prescribes something another document governs (a value, a rule, a format), the worker opens the governing document at the same `rev` and compares the two. Two documents that contradict each other are a **conflict**: the two references and what each one says. An invented example: an ADR chooses SQLite, the README still says «install PostgreSQL». The worker does not choose: the conflict goes to the session.
3. **Implicit candidates from the chats**, that is, the decisions that are only in a conversation and in no document at the `rev`. They are extracted, only with the prototype (SKILL §5; without it, the reconstruction says that the chats were not read, so the implicit decisions were not looked for), from `<prototype>`, with `python -m tools.conversazioni estrai <key> --uscita <runtime>/materiale/adozione-<id>/conversazioni/<file>.md`, on the sessions of §1, with the reconnaissance agent's method ([reconnaissance.md](reconnaissance.md): material outside git, short quotes, an entry only with evidence that can be quoted). Each candidate has the decision in one line, the quote (at most 25 words), the session's date and folder. They are sorted by **impact**: first the rules and the gates, then the decisions that bind several phases or several products, then the working conventions, then the preferences; at equal impact, the most recent and the most repeated. The extracts stay in the material, never in git, in the tracker or in an external review. The chats outside the machine go in only if the owner exports them.
4. **Phases checked against the real state.** For each phase of the plan files, the status the file declares next to the evidence: merged or open branches, tests that pass, past dates, PRs. The outcome is `coerente` (consistent), `divergente` (divergent) or `non verificabile` (not verifiable), with the reason: `divergente` when the evidence should be in the repo and is not there (a folder the phase says it produces, a test that fails), `non verificabile` when it could be elsewhere (a meeting, a validation by voice). If there is more than one plan file, with different numberings, the reconstruction compares them and does not choose.
5. **The project's rules as Constraints, by type of task** (code, documents, data, release, …), each with the reference to the line that dictates it. **A project rule stricter than one of the regia's holds as a gate of the project**: for example a review before every merge, or the ban on pushing automatically. The reconstruction marks it `gate: sì` (gate: yes), and the session writes it in the Mandate's line «Gate obbligatori» (§3). The worker and the orchestrator do not write it for themselves (protocol §1.3, «Push and gates»).
6. **Conventions and open threads.** For each product: the files the project updates as it goes (§6), with the evidence from the commits; the open threads, that is PRs, branches ahead, open questions and next steps, each with the reference and a proposed action (task, Proposal, Inbox, discard).
7. **Agenda of the session**: the nine points of §3, in their order, each with the questions and a proposed answer. In it are the `(dedotto)` entries, the conflicts, the first **40** candidates by impact, the plan files and the branches. If there are more than 40 candidates, the extra ones go into `resta` of the report: the orchestrator makes of them an issue in the project's Inbox, «implicit decisions to review», with the list and without the sensitive quotes (§8). With 40 candidates or fewer, the issue is not created.

R's worker commits and pushes the evidence like every worker in the dossier's repo (protocol §2 point 3 bis), so the memo can cite it with `blob/<sha>`. Then it writes the report (protocol §2 point 4), which the step processes and commits as always. The report is a `done` with `resta`, and in `prove` it carries for each product the triple product, branch and sha that it read. The step that reads it does not close the adoption yet: it takes S to Decision with the memo (§3).

## 3. Adoption session

**The memo.** The orchestrator that reads R's report takes S to Decision with the label `sessione` or `session` (§0 point 2) and writes there the memo of the session variant (contracts.md, «Decision memo»). The memo has the link to the agenda (`blob/<sha>` of the evidence), the main gaps and the three paths:
- A) "regia: deep-dive #S" / «regia: approfondisci #S» in a chat;
- B) answer the first three here;
- C) go on with the defaults.

C applies the agenda's proposed answers, point by point (§2, part 7), with these prudent corrections:
- separate dossier, with no changes to the registry;
- all the `gate: sì` rules as mandatory gates;
- the conflicts stay open: each becomes a Proposal, which is a gate as a node (protocol §1.2 point 7). Every task of the Plan that depends on that choice is blocked by it (`regia task block <task> --by <Proposal>`): both those that touch the two documents and those that apply one or the other;
- the `divergente` phases become Proposals, one per entry;
- only the written decisions; the implicit candidates all go into the «to review» issue, if there are any.

With C the session closes as with A, and the choices left open are the Proposals born from the corrections. If a point of the agenda has no proposed answer, C does not hold for that point: a question stays on S, and S is not closed. If the owner does not answer, the adoption stays stopped.

**The session** follows [deep-dive.md](deep-dive.md) §4, with the owner present, one question at a time and a proposed answer for each. It fixes, in this order:
1. **Topology:** separate dossier, which is the norm, or coinciding with the product, which is the exception of [new-project.md](new-project.md) step 2, with its conditions. It also fixes which repos are products and which are **read-only sources**: repos the project reads and does not modify, or whose state belongs to another project of the regia, to which one refers.
2. **Branches, for each product:** the **reference branch**, from which the regia reads the state and to which the references point, and the **integration branch**, on which the orchestrator integrates the workers' branches (the field `integrazione:` of the dispatch spec; protocol §1.3, «Integration»). The session compares the chosen triple product, branch and sha with those R read. If the branch was not among those read, or has advanced since the reading (because of an update decided in the session or of a new commit), it stops here. It resumes after a round of I and of R on that sha. It also fixes push and merge: if the product's rules ask for a review before the merge, or forbid the automatic push, the spec of the product's tasks says `push: gate` and the integration goes through a PR whose merge is a ✋.
3. **Rules and gates:** the `gate: sì` rules of §2 enter the Mandate's line «Gate obbligatori»; the others stay Constraints by type of task (§5).
4. **Confirmation of the implicit candidates,** one entry per line: confirmed, rejected or to review. At most 40 in the session; the rest is in the Inbox issue «implicit decisions to review».
5. **Conflicts:** for each, which document prevails. The document that loses is aligned with a task that has it in its Ownership, by the product's rules.
6. **The plan that already exists** (§4): which plan file acts as the spec, if there is more than one (the others stay references), and which task will carry each open phase. In the session the task is a letter of the Objective's Plan, and becomes a #N when the next step creates the tasks. It also fixes the phases whose exit is a validation by the owner, and who writes the #N next to each phase in the file (§4).
7. **The project's conventions** (§6), for each product: which files are updated as the work goes and who updates them.
8. **Open threads:** which become tasks and which are discarded, with the why.
9. **Mandate and Plan** (contracts.md, «Mandate»): final objective and definition of done; the perimeter, that is the owner's part and what the regia reads from the team's tracker; the mandatory gates; the budget; the anticipated questions.

**The product's harness stays intact** (agents-md.md §6): the session does not restructure it, and the regia's lines enter it one at a time, for the events of agents-md.md §7.

**Closing.** First the Decision is written, then it is applied (protocol §1.2 point 3, «Steering»). The Decision is the comment «Decisione: …» signed with `--on-behalf-of-owner` on S, with one line for each point of the agenda. Then it is applied under lock, as in deep-dive.md §4:
- the Objective's body, with the Mandate and the Plan, rewritten;
- in `decisioni.md` the section «Ereditate» (§5) and a dated entry for each choice of the session;
- `regia project set` for products, locations and, if the topology changes, `--repo`;
- the dossier's `AGENTS.md`, if needed (§6);
- the Inbox issue «implicit decisions to review»;
- `.regia/lavoro-fuori.json`, from which every step starts to see the work done by hand (§7);
- commit and push of the dossier, with that file: `regia checkpoint --project <id> --file .regia/lavoro-fuori.json`.

S is closed with the Decision. The tasks of the Plan are created by the next step, as for every approved Plan (protocol §1.2 point 4, «From the approved Plan»).

## 4. The plan that already exists

- **The spec stays in the file, the progress moves to the tracker.** The plan file stays a document of the product: it says what each phase contains and which evidence closes it. The order, the status and the tasks live in the tracker, each with the reference to its phase. It is not a second plan (SKILL §3, «State and plan»): after the adoption the regia no longer takes the order from the file. If file and tracker diverge, **the tracker is authoritative**, and the divergence is flagged by the check between file and tracker of the mechanism of §7.
- **The status of a phase in the file follows the project's convention.** If in the product it is updated by whoever closes the work, the regia's task that closes that phase updates it, in the same commit and with the #N, and the file is in its Ownership.
- **Exception: the phase whose exit is a validation by the owner.** Only the task that carries its exit ✋ marks it done, after the Decision and with the file in its Ownership. Never a worker before the Decision, not even with the Acceptance satisfied.
- **Several plan files:** one acts as the spec, fixed in the session; the others stay references, and a task does not update their status unless the convention asks for it.
- **The #N next to each phase.** After the session, the step that creates the tasks of the Plan also creates a task with the spec file in its Ownership. That task writes next to each phase the #N of the task that carries it, in the form the file already uses for references, with the product's push and merge rules (§3 point 2). A phase already done before the adoption has no task, and none is created: next to it goes the #S of the session that checked its status. That way the file tells whoever works by hand where the progress is.

## 5. Inherited decisions

- **Written:** they hold as a reference per entry. In `decisioni.md`, section «Ereditate» (contracts.md, «Inherited decisions»): one line for each `vigente` entry and one for each `proposta` entry. A proposed one is a decision still open: if it waits for a choice of the owner, it is also an issue in Proposal or Decision, and the line carries its #N. The `superata` ones stay in the reconstruction, without a line.
- **Implicit:** one line for each candidate confirmed in the session. If the product has a decision register and the convention asks for it (§6), the confirmed decision also goes into the register, with a task that has it in its Ownership, and the line refers to the register's entry.
- **Rules of the product:** one `regola` (rule) line per type of task, for the rules a worker does not load by itself. They are those written outside the product's harness, or needed by whoever works on the product starting from another folder (protocol §1.3, «Where the worker starts from»). The harness's rules are not copied: whoever starts from the product loads them (agents-md.md §8).
- **New decisions on the product, after the adoption:** they are in the product's register, if the convention asks for it, and in `decisioni.md` as a dated entry with the reference to that entry (protocol §1.2 point 3).
- **The status of a line changes** (one in force superseded by a new decision, a proposed one accepted) in the step that sees the change. The step rewrites the line; it does not add another one.

## 6. The project's conventions, case by case

The project's choices are respected even when the regia launches the work. The files the project expects to be updated as it goes (a decision register, a list of next steps, the status of the milestones) are also updated by the regia's work that touches them, with the #N, as a session launched by hand would do. `.regia/decisioni.md` refers to them, because whoever works by hand from the product does not read the dossier.

It is a **principle to apply with judgment, not a mechanical rule.** The session lists the conventions per product (§3 point 7). The orchestrator, when it writes the spec of a task that touches those files, puts them in the Ownership and says in the Change what to update (protocol §1.2 point 8). A case the convention does not cover (a task that changes nothing of what the file records, a file the project has stopped updating) is not forced: the orchestrator says so in the spec, or asks with a Proposal if the choice belongs to the owner.

**With the coinciding topology** the single `AGENTS.md` says in field 6 not to open a second plan (agents-md.md §6). A list of next steps that the product updates by convention is not a second plan of the regia, but it looks like one. Field 6 says so in one line, with the origin (#S): «<file> is a document of the product, updated by convention; order and status of the tasks are in the tracker». It is an event of agents-md.md §7 and passes the admission test (§4 of that file).

## 7. Work done outside

The work done by hand continues, and the regia reconciles it by reading the new commits of the products. **A commit made by hand never closes a task**, because a task closed that way would have neither Acceptance nor report. It produces an observation, a Proposal («superseded?») or a check.

**The project's file.** `.regia/lavoro-fuori.json`, versioned in the dossier, says which branches of each product are followed and up to which commit each was seen: the cursor. A dossier that has it is an adopted project. The session writes it at its closing (§3), in two moves:
1. The branches: each product's reference and integration branch (§3 point 2), from the `rev` of the inventory's last round, so that the first step sees what was done since. The name is the local one (`main`), which also has the unpushed commits, or else `origin/main`. For each branch, only with the prototype (SKILL §5), from `<prototype>`: `python tools/lavoro_fuori.py avvia --cartella <dossier> --prodotto <owner>/<repo> --ramo <branch> --da <rev> [--sede radice/<path>]` (the last option if the clone is not next to the dossier).
2. By hand, in the same file: `registri`, the files the project updates as it goes (§3 point 7), and `piano`, the plan file that acts as the spec (§3 point 6), if there is one.

```json
{"versione": 1, "prodotti": [{
  "repo": "example/greenhouse",
  "rami": {"main": {"visto": "<full sha of the last commit seen>"} },
  "registri": ["docs/decisions.md"],
  "piano": {"file": "docs/plan.md", "ramo": "main", "fase": "^- \\[[ x]\\] (Phase \\d+)",
            "fatta": "^- \\[x\\]", "task": "tasks#(\\d+)", "validazione": ["Phase 3"]} }]}
```

`fase`, `fatta` and `task` are regular expressions: the line that opens a phase, with its name in parentheses; the mark of a phase done; the task cited, with its number in parentheses. The last two are looked for on the phase's line, or up to the next phase with `"ambito": "blocco"`. `validazione` lists the phases whose exit is a validation by the owner. A phase without a #N is not compared: once the task of §4 has written the numbers, check that `task` recognises them.

**Whose a commit is.** It is the regia's if its message ends with the line `Regia-Task: <N>` (protocol §2 point 3 bis), if its full sha is in the `branch:` of the reports of one task only, or if it touches only `.regia/` in a product that is also the dossier. Every other one is by hand, merges included. If one of them is the regia's (a PR merged from its page, a forgotten line), the observation says so.

**At every step** (protocol §1.1 point 4). Save the output of `regia task list --project <id> --include-closed --json` in a file, `<states>`. Then, only with the prototype (SKILL §5), from `<prototype>`:

```
python tools/lavoro_fuori.py osserva --cartella <dossier> --stati <states> --json > <seen>
python tools/lavoro_fuori.py avanza --cartella <dossier> --da <seen>
```

`<states>` and `<seen>` are in `<runtime>`, never in git: they hold the machine's paths and the commits' titles. With rules on personal data (§8), `osserva --senza-testi` leaves out the titles and the registers' lines: read those in the product. If `osserva` returns 3, it looked only in part (no network, a register not found): what it shows holds, the brief says what is missing, and a register is read before `avanza`, which would skip it. If it returns 2, the command or a file is wrong and nothing was looked at.

Between the two commands treat **every** entry:

| What it shows | What the step does |
|---|---|
| Commits by hand | An observation for each piece of work: a dated line in `decisioni.md` with product, shas, what changed and the #N it concerns. If the work seems to do what an open task asks, also a check, that is, a task that runs that Acceptance on the new state; if there is something to choose, a Proposal «superseded?» that blocks that task (protocol §1.2 point 7) |
| Lines added to a register | A decision becomes a dated entry in `decisioni.md` (§5, «New decisions»), a next step an idea in Inbox. Against a decision in force or the Mandate: a Proposal |
| Uncommitted files | No worker gets them (protocol §1.3, «Files with changes made by hand»), and you do not commit, move or restore them |
| A branch nobody follows | An observation; if the work continues there, a Proposal to follow it |
| A remote ahead, different or gone | The brief says so: its commits are not seen until the clone is updated (protocol §1.3, «Integration», point 5) |
| A phase done in the file, open in the tracker | The tracker is authoritative (§4) and the task stays open: a Proposal or a check, as for the commits. If only the owner's validation is missing, a comment on the task that carries the exit ✋ |
| A phase done in the tracker, open in the file | A task with the file in its Ownership aligns it; if the phase waits for the owner's validation, only the task of its exit ✋ (§4) |

`avanza` comes last: it moves the cursors, and `.regia/lavoro-fuori.json` goes among the files of `step finish --file`. After it, what was new on the branches it moved does not come back. Uncommitted files, remotes and phases come back as long as they last: do not write again what has a line or an open issue.

A commit by hand does not wake the controller: the first step that starts for another reason sees it.

**Without the prototype** do the same by hand, the file too. For each followed branch note the full sha of its tip, `<tip>`, then `git -C <clone> log -p <cursor>..<tip>`, where `<cursor>` is its `visto`: the diffs show the registers' lines. In each worktree of `git -C <clone> worktree list`, `git -C <worktree> status --porcelain`. The other branches and the remote as in §1, «Where to start from», points 1 and 4; then the plan file against the tracker. When every entry is treated, `visto` takes `<tip>`.

## 8. Personal data

If a product has rules on personal data (data of people who are not the owner: pupils, patients, colleagues), every phase that reads material applies them:
- **The filter is verified before the extraction.** R's spec says which folders, sessions or files stay out and by which criterion. The worker tests it before extracting, for example with the count of the excluded sessions against the inventory's list, and writes the outcome in the evidence, with the numbers only. If the filter cannot be verified, R's report is `gate`.
- **The quotes with those data** do not enter the tracker, the dossier, the «to review» issue or an external review: in their place go the date, an opaque reference to the session (its number in the inventory's list) and «quote omitted: personal data». The same filter holds for the names of folders and files, for the titles of the sessions and for the candidate's text: a name that contains those data does not go in. The reviewer of a measure receives the reconstruction already filtered.
- The extracts stay in the material, outside git (reconnaissance.md, «What you do and what you don't»), even without personal data.

## 9. Gates of the adoption

- **The text of this procedure and of the contracts it touches** (contracts.md, protocol.md, SKILL.md): every change goes through Decision (SKILL §3).
- **The adoption session** of each project (✋ S, §3): no mandate, no «Ereditate» and no task of the Plan before its Decision.
- **Push and merge where the project asks for them:** on shared or public repos by the push rule (protocol §1.3, «Push and gates»; `<prototype>/policies/gates.yaml` prevails where it is), and on the products with a stricter rule, from the Mandate's line «Gate obbligatori» (§3 point 3).
- **For a measured adoption,** also the list frozen by the owner (§0 point 4), before the reconstruction.

## What the adoption does not do

- It does not copy ADRs, plans, specs or the team's issues into the dossier: only references.
- It does not restructure the product's harness.
- It does not open a second plan: the plan lives in the tracker.
- It does not read the state from `main` alone, when the real work is on another branch or in a worktree.
- It does not close tasks from the commits, and does not write on the team's tracker without a gate.

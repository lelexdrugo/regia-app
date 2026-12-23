---
name: regia
description: >-
  Protocol of the "regia", a personal system that semi-automates projects (papers, theses, lectures, talks,
  associations) with tasks on GitHub and Claude/Codex agents. Use it when the user says "regia", asks "what's
  waiting for me?" / "cosa aspetta me?", a brief, "where is <project> at?" / "a che punto è <progetto>", wants to
  add an idea or a task, start a "new project" / "nuovo progetto", approve or discard a task ("approve #N" /
  "approva #N"), answer a decision ("for #N I choose" / "per #N scelgo"), move a project forward ("advance",
  "take a step", "run the next one" / "avanza", "fai un passo", "esegui il prossimo"), work on a task "#N"
  ("work on #N" / "lavora su #N"), go deeper into an idea, a task or a project ("deep-dive" / "approfondisci"),
  do the "dailies" / "giornalieri" or a "checkpoint". Use it also when the regia's controller started the session
  with a step prompt.
---

# Regia: operating protocol

The regia is a personal stack: the **plan** of each project lives in the tracker (GitHub), the **state** in `.regia/` in the project's folder, and **any chat** (manual or automatic) can act as orchestrator or worker by following this protocol.

- System repo: `{{REGIA_HOME}}`, overridable with the variable `REGIA_HOME`. The design is in `{{REGIA_HOME}}/ARCHITECTURE.md`; read it only for design questions.
- Tracker commands (always use them, never GitHub's ids by hand): the `regia` binary, `regia <command>`. Add `--json` to the command, after the subcommand (`regia task list --project X --json`), when you need to process the output: `regia --json <command>` is refused.
- Claude's and Codex's remaining budget: `regia budget`. Call it sparingly: the endpoint limits the rate.
- Tracker: repo `{{TRACKER_REPO}}` and its GitHub Project (field **Status** = the regia's status).

## 1. Get your bearings before acting

Work out which role you are playing:

| Signal | Role | What to read |
|---|---|---|
| A question or a quick command (brief, idea, approve, status) | **Assistant** | Table §2 |
| "advance / take a step on <project>" / «avanza / fai un passo su <progetto>», or the controller's step prompt | **Orchestrator** (one step) | [references/protocol.md](references/protocol.md) §1 |
| "work on #N" / «lavora su #N», or a worker prompt | **Worker** (one unit of work) | [references/protocol.md](references/protocol.md) §2 |
| "new project: …" / «nuovo progetto: …» | **Project start** | [references/new-project.md](references/new-project.md) |
| "deep-dive #N / X" / «approfondisci #N / X», or the memo of a deep-dive session | **Deep-dive session** (interactive) | [references/deep-dive.md](references/deep-dive.md) |

The projects, with folder and playbook, are read with `regia projects`. If it is not clear which project to work on, ask with **one** question.

The chat can start from any folder: the skill finds the projects in the registry. General chats start from the **desk** (the project `{{DESK_PROJECT}}`, whose folder `regia projects` gives). The folder does not say what you work on: always declare it, using the commands with `--project` and the task's number. A chat that works inside a project without opening a step declares it with `regia declare --project X [--task N]`, at the start and at every change of project; triaging ideas does not count ([references/protocol.md](references/protocol.md) §2.1).

## 2. Chat commands

| The user says | Do |
|---|---|
| "what's waiting for me?", "brief" / «cosa aspetta me?», «brief» | `regia brief`. For each waiting item report the memo in 2–3 lines and the link, in the brief's order: «Waiting for you» (`waiting_on_owner`; «Aspetta te» in the text form, which the prototype prints in Italian) and «Ready» (`ready`; «Pronti») are already sorted by longest chain and by how much they unblock, with `· sblocca 7 (9 con Inbox e Proposte) · catena 4` next to the item, which you report (`sblocca`, `unblocks`, counts only the approved tasks downstream; the total in brackets, `unblocks_total`, appears only when it differs). A warning `dipendenze in ciclo` or `dipendenze lette solo in parte` must be reported to the owner. If there is the group **«Needs a session with you»** (`session`; «Serve una sessione con te»: the Decisions and Proposals with the label `sessione`, whose memo proposes «regia: approfondisci #N»), report it after «Waiting for you», apart from the short questions: they are items that do not close with a one-line answer, and for each say which session it needs. If there is the section **«Dossiers to fix»** (`dossier`; «Dossier da sistemare»), report it after the waiting items, one line per project and one for each worker branch not pushed: it says which dossier has no remote, no upstream, unpushed commits or a missing folder, and which worker branch is not pushed. They are warnings, not decisions: for the commits left on the dossier `regia checkpoint --project X` is enough (it retries the push); a worker branch is not pushed by `checkpoint`: the worker pushes it or the orchestrator integrates it, and if the line says `expected` («atteso») it waits for the gate; for «no remote» and «no upstream» ask the owner which repo, with the rule «nothing useful only locally», and do not solve it yourself. If there is the section **«Off the tracker»** (`outside_tracker`; «Fuori dal tracker»), report it after «Dossiers to fix»: one line per item, at most ten per project and then `… e altre N`. They are commitments that seem to be off the tracker (a ✋ or a «da fare» in `stato.md` without an open #N, a checkbox of `open-questions.md` without #N, a comment after the close, a «Decisione:» signed `chat`, Inbox or Approved tasks standing still, a new absolute path in `stato.md`, in the reports or in `decisioni.md`: check `absolute-path`; `decisioni.md` over the cap: check `decisions-over-cap`; an Orca Dispatch `in_progress` for over 7 days without «regia #N» in its title, which the step does not close by itself: check `dispatch-out-of-scope`; a required field missing in a report from 2026-11-26 on, warning only: check `report-fields`; a file under `.regia/prove/` that looks like a credential, warning only: check `credential-in-evidence`; an `AGENTS.md` missing in the dossier or in a product of the registry, warning only: check `harness-missing`; the dossier's `CLAUDE.md` missing or not the single line `@AGENTS.md`, warning only: check `harness-claude-md`; a path that does not exist, quoted between backticks in the `AGENTS.md` of the dossier or of a product, warning only: check `harness-path`; an entry of `decisioni.md` that changes a rule of a product, newer than the last commit of its `AGENTS.md`, warning only: check `harness-stale`). They are warnings with known false positives, not decisions: do not fix the files yourself. For each true item propose to the owner the #N to create or the comment to add; for a `decision-without-flag` repeat the comment with `--on-behalf-of-owner` only if the owner confirms that the decision is theirs |
| "regia: dailies", "dailies", "dailies X" (also several ids) / «regia: giornalieri», «giornalieri», «giornalieri X» | Daily review with the owner present: follow [references/dailies.md](references/dailies.md). The story since last time, the queue of `waiting_on_owner` in the brief's order, one question at a time applied with `--on-behalf-of-owner`; no lock, steps or workers. "dailies X" does the same on the named projects only, with the `--since` of each derived from the files that cover it |
| "where is X at?" / «a che punto è X?» | Read the project's `.regia/stato.md` and `regia task list --project X`; answer in one screen |
| "regia: consultation on X" / "consultation on #N" / «regia: consultazione su X» / «consultazione su #N» (or a doubt the owner wants to discuss without changing the plan) | **Read-only** session: `regia declare --project X` (local only), then read what you need and answer. No `task status`, `task maturity`, `step start`, nor rewrites of spec, `stato.md` or `decisioni.md`. For the project's history, from `REGIA_HOME`: `python -m tools.moviola esporta --progetto X [--dal AAAA-MM-GG]` writes it on stdout, which you read, without touching the dossier (if you want it in a file, `--uscita` under `runtime/` of `REGIA_HOME`, ignored by git and outside the dossier, so it is not a write: never in `%TEMP%`, never committed); a project with no milestone exits with 1 and «errore: nessuna milestone»: go on without it. At the end a summary of 3–5 lines and **one** choice of the owner, the only write allowed: **(a) no action**; **(b) note**, `regia comment N --body "Consultazione: …"` without the flag (signed `chat`, not an event), on the **open issue that will apply** what came out (if the discussion started from a closed one or from one that does not apply it, it is another: find it with `regia task list`, and never a closed one); **(c) correction Proposal**, `regia task new … --status inbox` (the orchestrator formulates it), if no open issue will use it or if the discussion proposes a change. A note «Consultazione:» never carries a decision. If the owner answers explicitly a gate or a Proposal, the consultation is over: it is a decision, the row "for #N I choose" with the flag |
| "from now on X must …", "change the mandate / course / spec of X", "approve and rewrite the spec" / «da ora X deve …», «cambia il mandato / la rotta / la spec di X», «approva e riscrivi la spec» (steering) | **Never on the fly**: this chat rewrites neither mandate nor spec. If the owner says it explicitly: `regia comment N --on-behalf-of-owner --body "Decisione: <the change>"` on the **Objective** (mandate) or on the task concerned (course), before any other write. Mandate and spec are rewritten by the orchestrator's step (protocol §1.2 point 3) or by a deep-dive session under lock, not by this chat. The precheck wakes the project also for a comment of the owner on an Objective or a task outside Decision and Proposal (`commenti_recenti` in `{{REGIA_HOME}}/tools/precheck.py`), usually within one round. If the project is stopped for the budget or the controller is off, «regia: avanza X» / "regia: advance X" is needed anyway. If the owner only hinted ("maybe we should …" / «forse conviene …»), it is not an order: Proposal, with recommendation and default |
| "the plan of X", "show me the plan under #N" / «il piano di X», «mostrami il piano sotto #N» | `regia plan --project X` or `regia plan --root N` (tree of the open ones, read only); with `--mermaid` comes the markdown to paste in a **dated comment** on the root, never in the issue's body. Past 25 nodes it truncates and says so in the note: for a large project use `--root` |
| "new idea (for X): …", "regia: idea for …" / «nuova idea (per X): …», «regia: idea per …» (dictated or written) | `regia task new --project X --title … --body "<raw text>" --status inbox`. **Do not formulate it** now: the orchestrator will. If the idea has no project yet, it goes in the desk (`--project {{DESK_PROJECT}}`); if it is in doubt between existing projects, ask |
| "new idea for X, let's talk about it" (or "let's discuss it", "to discuss") / «nuova idea per X, parliamone» (o «ne parliamo», «discutiamone», «da discutere») | The owner wants to discuss it now. **First** the issue, as in the row above: `regia task new --project X --title … --body "<raw text>" --status inbox`, and quote the link that `task new` prints. **Then** the deep-dive session on that issue: [references/deep-dive.md](references/deep-dive.md) §4, one question at a time, and close as §4 (lock, rewritten spec, `decisioni.md`, status and maturity, push). If the chat is interrupted, the idea is already in Inbox with the raw text and the orchestrator formulates it. Without "let's talk about it" the row above applies, the one-shot delegation: no question, and the chat never asks "shall we leave it or talk about it?" |
| "approve #N" / "discard #N" / «approva #N» / «scarta #N» | `regia task status N approved` / `discarded` |
| "for #N I choose …" / «per #N scelgo …» / answer to a gate | `regia comment N --on-behalf-of-owner --body "Decisione: …"` then `regia task status N approved`. The flag signs «— il titolare, via chat»: for the controller it is an answer of the owner. **Without the flag** the comment is signed `chat` and does not wake the controller |
| "advance X", "take a step" / «avanza X», «fai un passo» | Orchestrator role: protocol §1 |
| "work on #N" / «lavora su #N» | Worker role: protocol §2 |
| "deep-dive #N" (or a project) / «approfondisci #N» (o un progetto) | Interactive session, only with the owner present: [references/deep-dive.md](references/deep-dive.md) §4, one question at a time. It closes under lock: rewritten spec, choices in `decisioni.md`, status and maturity, push of the dossier |
| "update the moviola (of X)", "take stock of X" / «aggiorna la moviola (di X)», «fai il punto su X» | Chronicler role in this chat: follow [references/chronicler.md](references/chronicler.md) with `regia moviola due --project X --manual`. No need to wait for the controller's evening operation. To read again the history already recorded, from `REGIA_HOME`: `python -m tools.moviola esporta --progetto X [--dal AAAA-MM-GG]` (stdout; with no milestone it exits with 1 and «errore: nessuna milestone»: go on) |
| "regia: reconnaissance of X (from … to …)", "what got lost on X?" / «regia: ricognizione di X (dal … al …)», «che cosa si è perso su X?» | Reconnaissance role in this chat: from `REGIA_HOME`, `python -m tools.ricognizione materiale --progetto X --da … --a …` (without `--uscita` the raw material goes in `<runtime>/materiale/<X>-<da>-<a>/`, outside git), then follow [references/reconnaissance.md](references/reconnaissance.md). Publish the comments and the aggregate only if the owner confirms |
| "regia: look for ideas for X" / «regia: cerca idee per X» | Idea scout role in this chat, on request: follow [references/idea-search.md](references/idea-search.md). From `REGIA_HOME`: `python -m tools.cerca_idee materiale --progetto X --uscita runtime/cerca-idee-X-<AAAA-MM-GG>`, then `duplicati` on the candidates. At most **3** ideas, always in **Inbox** (`regia task new … --status inbox`), never Proposal nor Approved, even with `tetti_proposte=off`. It neither formulates nor deepens the ideas: the orchestrator does. Report in `.regia/report/` with the discarded candidates and the reason |
| "regia: look for ideas every …", "regia: look for ideas on X, Y", "regia: look for ideas, N ideas" / «regia: cerca idee ogni …», «regia: cerca idee su X, Y», «regia: cerca idee, N idee» (the levers of the scheduled action) | Change the entry `cerca-idee` of `{{REGIA_HOME}}/config/controller.json`, which the controller reads again at every round, without restart: `giorni` and `ora` (the frequency), `progetti` (list of ids), `idee` (integer from 1 to 5, the cap per session; the «3» of the row above is the one on request). `attiva` turns it on or off: do it only if the owner says so explicitly. Then tell the owner in one line what changed and what holds now; the file must be committed and pushed in the regia repo. An invalid value discards the entry and the controller writes it in `controller-stato.json`: read the entry again after changing it |
| "checkpoint" / «checkpoint» | Rewrite `.regia/stato.md` and add to `decisioni.md` what came out in this chat (limits in §3), then `regia checkpoint --project X [--file <path>]…`: commit and push of the dossier, without lock. Report the outcome to the user; if it is not `pushed` or `nothing`, say so and do not solve it yourself. List also the chat's commitments with their #N (§3) |
| "regia: ignore the proposal caps", "count only the budget" (also "until …") / «regia: ignora i tetti delle proposte», «conta solo il budget» (anche «fino a …») | `regia policy set proposal_caps=off backfill=off [--until 3d|YYYY-MM-DD] --note "<why>"`: **local** override of the budget policy. The precheck reads it again at every round, without restarting the controller. The thresholds can be changed too (`automatic_max_pct=…`) |
| "regia: restore the caps", "default policy" / «regia: rimetti i tetti», «politica di default» | `regia policy reset` |
| "regia: what is the budget policy?" / «regia: com'è la politica di budget?» | `regia policy show` (values in use, source, override and expiry), and `regia budget` for the remaining usage |
| "regia: wip of X to N", "regia: priority of X to N" / «regia: wip di X a N», «regia: priorità di X a N» | `regia project set --project X --wip N` / `regia project set --project X --priority N`. Explicit commands only: no "speed up X" («accelera X»). It holds for the project, it is not timed; if the value changes the command comments the Objective with the before and after. Report the line «leve cambiate» to the user |

A long, interactive chat is perfectly fine. But what matters must end up in the state and in the dossier's remote (`checkpoint`), because the automatic sessions do not see this conversation.

- The chat's attachments that matter (images, files) are copied into the project's repo: the chat does not stay. Exceptions, as for evidence: no file over 50 MB (of 10⁶ bytes) goes into git; secrets and security material (keys, certificates, configuration backups) and extracts of conversations stay where they are, outside git. Never credentials nor their paths. For both the protocol applies, §2 point 3 bis («Large evidence», «Sensitive evidence»).
- Spillovers onto work outside the regia (an unmanaged paper, someone else's repo) go to Inbox in the desk (`--project {{DESK_PROJECT}}`).

## 3. Rules that always hold

**State and plan**
- **What waits for the owner is in the tracker** (Proposal, Decision), with a recommendation and a default. The final message of every turn lists it in full; the intermediate messages are progress only. Before asking the owner again for an action, check its real state (PR merged, answer already given).
- **Register of the chat's actions.** Every commitment not carried out in the turn (a promise, an accepted offer, a request of the owner) becomes an issue at once, in Inbox if it is raw, or a comment on the issue that contains it. The final message and `checkpoint` list the chat's commitments with their #N.
- The plan is **only** in the tracker: an issue for every task that outlives the session, needs a decision or must be found again. Do not duplicate it in files. A «da provare» checkbox of `open-questions.md` has a #N: without, it is only a question.
- Statuses are changed only with `regia task status`: Done and Discarded close the issue, the others reopen it.
- Statuses: Inbox → Proposal → Approved → In progress → Decision → Done/Discarded. **Proposal** and **Decision** wait for the user.

**Memory in layers**
- `stato.md` ≤ 60 lines, **rewritten** at every step. It holds only pointers: every ✋ and every «da fare» quotes an open #N. The items without #N (those of `open-questions.md` too) are flagged by `regia check`, by the `controlli:` line (`checks`) of `step finish` and by the brief's «Off the tracker» section.
- `decisioni.md`: one line and the why for each decision, with no length limit per entry; **cap of 30,000 characters**. The step that passes it, after appending its entries and before `step finish`, runs `regia compact-decisions --project <id>` (`--dry-run` to see first): it moves the oldest entries, unchanged, into `.regia/decisioni-AAAA-MM.md` until the file is back to 15,000 characters or less, including the lines `#N/V<n> →` and `#N/resta → nessuno` of `resta`, which in the archive the check `remaining-unreconciled` reads. Then it writes at the top a «Riassunto» of at most 10 lines with the decisions still in force among those moved, each with the reference `decisioni-AAAA-MM.md:<riga>` (the command prints the lines). The archive enters by itself the dossier's commit of `step finish` and `checkpoint`: `--file` is not needed. No model rewrites the entries.
- `journal/` and the transcripts are never loaded: they are searched (also with `orca search "<phrase>"`).
- The paths in `stato.md` and `decisioni.md` follow «References» in contracts.md. To know where a reference is: `regia path <reference> [--project X]`, never joining paths by hand.

**One step at a time per project**
- Every orchestrator step starts with `regia step start --project <id>` (it takes the project's lock) and ends with `regia step finish --project <id> --holder <id>`, after `stato.md` and `decisioni.md` (it writes the events cursor and releases the lock). It holds in a manual chat too.
- If `step start` exits with **3**, another orchestrator is active on that project: stop and say so, do not replan. (Exception: the step that reports a stall does not take the lock; see the protocol §1.1.)
- The step's comments go with `regia comment`: the ids are recorded by themselves and do not wake the controller again.
- Every comment of the commands signs itself: `orchestratore` in the step opened by the same session, `--role worker` for the workers, `chat` otherwise; only `--on-behalf-of-owner` stays an event for the controller.
- **A step is a wave.** In the same step all the independent runnable tasks are launched in parallel, up to the project's `wip`. Each worker can split its own task among subagents (protocol §1.3 and §2).

**Formulating: deeper, not wider**
- When an idea becomes a project, a Proposal or an M or L task, go deeper into it before breaking it down ([references/deep-dive.md](references/deep-dive.md)): what a top professional would do, from which raw material they would start, with which methods and tools, what beyond you and the owner proves it is right.
- The orchestrator is not a dispatcher: formulating well is its main job.

**Mandate and main line**
- Inside the approved mandate you can create, split and run sub-tasks without asking.
- Follow the shortest path to the definition of "done".
- Tangents, new branches and costs over budget become tasks in **Proposal**, not work.

**Mandatory gates.** They always go through **Decision**:
- everything that is irreversible or goes outside: sending, publishing, deploys and releases, pushes to shared repos (that the owner does not own, or public ones, unless the project says otherwise: `{{REGIA_HOME}}/policies/gates.yaml`), messages to people;
- changes to the regia's contracts.

Never public links (no Orca artifacts): briefings are local HTML.

**Invariants taken from Orca's orchestration**
- **Silence is not failure.** Do not relaunch a worker only because it is silent; check its state and wait. It always holds under the block threshold (`blocco_minuti`, 180) and, past it, for the worker that is silent without an open call and without waiting for a person. A **blocked** worker (an open call or a wait for a person for over `blocco_minuti`) is no longer just silent: the rule «Worker bloccato» (blocked worker, protocol §1.3) takes it over, stops it, verifies it and relaunches once.
- **One valid attempt per task.** A task In progress has one executor. The second starts only after the first is stopped and the check of its stop succeeded (protocol §1.3, «Worker bloccato», points 1 and 2); never before, and never if the check fails. With several Dispatches in progress on the same task none is stopped: Decision.
- **Orchestrate if Orca is there, otherwise subagents.** If `orca status` answers and `orca orchestration run-create` succeeds (every step creates its Run), workers start with `worker-start`; otherwise use the Agent tool or a `claude -p` session via `regia launch … --surface cli`. The channel is checked once per step (protocol §1.3).
- Every launched worker has a **next owner**: whoever reads its report. With Orca, at the end of the task the worker stays open and visible if `{{REGIA_HOME}}/policies/fine-worker.yaml` says `lascia-aperto` (the default: `worker-start --keep-open`), and the owner closes it; with `chiudi` it closes by itself; a session's subagents stay ephemeral.
- Every spec is **self-contained**: whoever runs it has not seen this chat.

**Long texts always in a file.** Comments, issue bodies, reports and scripts are written with the file-writing tool (Write; in Codex, apply_patch) and passed by path (`--body-file`, or a `.py` that is run). Never a heredoc or a `python -c` with long text, apostrophes, backticks or Windows paths: in Bash on Windows they break (`unexpected EOF`, `unicodeescape`, halved backslashes).

**Web.** If a page does not download (403, blocked domain), use Orca's browser: `orca tab create --url …`, `orca snapshot --json`, then `orca tab close`.

## 4. References

- [references/protocol.md](references/protocol.md): the orchestrator's step (observe → replan → dispatch → record), the worker, how to launch workers and with which model.
- [references/contracts.md](references/contracts.md): templates of task spec, report, memo, mandate.
- [references/new-project.md](references/new-project.md): creating a project from scratch.
- [references/agents-md.md](references/agents-md.md): what to write in AGENTS.md and CLAUDE.md of dossiers and products, when they are born and when they change.
- [references/deep-dive.md](references/deep-dive.md): from idea to work, deeper and not wider; the interactive session.
- [references/reconnaissance.md](references/reconnaissance.md): the reconnaissance agent, the lost commitments of a period (raw material, two stages, classes, key, output).
- `{{REGIA_HOME}}/policies/`: models and effort per kind of work, gates.

## 5. Two languages, and the prototype

**What you write for people is in their language.** This skill is in English. Issues, comments, memos, briefs, the dailies and every text meant for a person are written in the language the user chose; the commands, statuses and keys may stay in English or have an equivalent. The chat phrases of §2 have an Italian and an English form, and both work.

**What stays in Italian, and until when.** The controller in production, its precheck and the checks are the Python prototype in `{{REGIA_HOME}}/tools/`, and they look for some words letter by letter. These stay in Italian in every language, as this skill quotes them, until the Python prototype is archived:
- the openings of comments: «Decisione:», «Decisione richiesta:», «Consultazione:», «Worker bloccato:», «Fermo per limite o fatturazione:», «Parcheggiato:»; the author marker `<!-- regia:autore ruolo=… -->`, the signature «— il titolare, via chat» and the role values (`orchestratore`, `titolare`, `worker`, `chat`, `cronista`);
- the keys and values of a report's front matter (`tipo`, `resta`, `riassunto`, `round`, `sessione`, `sottoagenti`, `branch`, `worktree`, `controlli`, `difetti_chiusi`, `causa`, `ripresa`…), of a task spec (`round:`, `avvio:`, `isolamento:`, `push:`, `integrazione:`, `dossier:`) and of the other templates of contracts.md, and the lines `#N/V<n> → <destino>` and `#N/resta → nessuno`;
- the names of the dossier's files and folders (`.regia/`, `stato.md`, `decisioni.md`, `decisioni-AAAA-MM.md`, `report/`, `prove/`, `journal/`, `moviola/`, `giornalieri/`, `open-questions.md`) and the markers inside them (✋, «da fare»);
- the tracker's labels (`progetto:<id>`, `sessione`, `parcheggiato`, `tipo:obiettivo`, `maturità:abbozzo`, `maturità:pronto`) and the sentences the prototype prints as text (`dossier: pushato <sha>`, «errore: nessuna milestone»…).

The `regia` binary translates commands, options and JSON keys; text and data pass as the prototype writes them.

**Scripts without a native command.** `python -m tools.ricognizione`, `python -m tools.cerca_idee`, `python -m tools.matrice`, `python tools/costo.py` and the moviola's `esporta`, `sync` and `build` (`python -m tools.moviola …`) have no `regia` command. They exist only where the Python prototype is, in `{{REGIA_HOME}}`, and they are run from there, with their Italian subcommands and options. Every other command of this skill is `regia <command>`, which needs the variable `REGIA_HOME`: it is how the binary finds the prototype, and its native `policy`, `workers` and `moviola` read the prototype's policies and files through it.

# The command contract

The English names of the CLI: commands, arguments, JSON keys, values, exit codes and variables. The agents
read them, so they are the contract of the product (ADR 0017 §4 of the dossier, ADR 0001 §11). The facade
table in `crates/regia-facade/table/` states them, one file per group of commands, and the fixtures in
`fixtures/` prove them against the Python prototype. This page explains the table and gives, for every name
whose English is not obvious, the alternative left out and why.

**Ratified on 14/11.** The owner ratified the map of the names at the gate of the names (#223, ✋C) on 14/11, as
proposed and with the three answers D3 A, D7 A and D2 B; #625 wrote the names that changed. The names came from the
conformance study of the dossier (`docs/app/architettura/conformita.md` §8), and those it marked ⚠ are listed again
below with the choice made: the mark is gone, since they are decided. What changed at the ratification: `launch`
accepts `--json` and ignores it (D3 A); the brief's `to_resume` says `host_command`, `host_session`, `surface` and
`service`, where it said `orca_command`, `orca_session`, `adapter` and `agent`, and the receipt of `launch` says
`host_session` (D2 B, D12, D13); the wake-up's attempt keeps its time in `t` (D8). The names of
[`moviola consolidate`](#moviola-consolidate) the owner decided on #491 (Decision A, 16/12). The names written after
14/11 were ratified with the dossier's map of names on 23 December 2026. A name this page still calls
**provisional** is not in that map, and stays a proposal until the next gate of the names.

## Who fills which section

| Section | Commands | Slice |
|---|---|---|
| [Conventions](#conventions), [Exit codes](#exit-codes), [Variables](#variables) | all | #442 (F7), with what #440 (F5) set |
| [Tracker commands](#tracker-commands) | `brief`, `projects`, `project *`, `task *`, `plan`, `comment`, `setup`, `init` | #441 (F6) |
| [State, dossier and budget](#state-dossier-and-budget) | `lock *`, `lease *`, `step *`, `checkpoint`, `declare`, `check`, `budget`, `compact-decisions`, `lighten`, `dailies start` | #442 (F7) |
| [Names with no Python equivalent](#names-with-no-python-equivalent) | `controller run`, `moviola export`, `agents show`, `launch` | #442 (F7), with the names of #460 (F19) |
| [`product propose` and `product create`](#product-propose-and-product-create) | `product propose`, `product create` | #697, names provisional |
| [`moviola consolidate`](#moviola-consolidate) | `moviola consolidate` | #491, names decided (Decision A, 16/12) |
| [`moviola due`, `collect`, `record`, `commit`](#moviola-due-moviola-collect-moviola-record-and-moviola-commit) | `moviola due`, `moviola collect`, `moviola record *`, `moviola commit` | names ratified on 23/12 |

Of the two commands of the facade's engine (#440), `lock renew` is in its group here and `task maturity` in
#441's.

## Conventions

- **Keys** are snake_case. The keys the prototype already has in English stay (`ok`, `task`, `branch`, `sha`,
  `url`, `ttl_s`, `t`, `v`, `ts`).
- **`--json`** is global and goes first in the prototype's argv, wherever the user wrote it (#440). A command
  with no JSON output prints text, which passes as it is: the agents read `--json` and the exit code. It is
  written after the command: before it, as in `regia --json brief`, the binary's parser refuses it with 2.
- **Where a command runs.** The binary answers natively every command of the facade table except
  `compact-decisions`, `lighten`, `task archive-children` and `budget --account`, which only the prototype answers.
  On a machine with the prototype a command of the table goes where its routing group sends it
  (`crates/regia-facade/table/groups.toml`); on a machine without it a native command runs in the binary, and any
  other fails with a sentence that says so. `REGIA_ENGINE` forces one side ([Variables](#variables)). The commands
  with no line in the table (`agents show`, `launch`, `policy`, `workers`, `controller run`, `moviola`,
  `product`, `self-update`) run only in the binary.
- **Data are never translated.** Project ids, report names, the providers `claude` and `codex`, the windows `5h` and
  `7d`, and every sentence of the prototype (`reason`, `why`, `text`, `note`) pass as they are, in the prototype's
  language. The table translates by shape, not by name (`conformita.md` §8.4). Natively, the `reason` of `lock`,
  `lease`, `step` and `checkpoint` is the binary's own sentence, in English (see each section), but for what it
  quotes: git's last line, in git's language, and an error of the app's anchor, in the user's.
- **Text without `--json`.** Natively, the text holds the contract's keys and ids and the catalog's words, not the
  prototype's sentences, except where they are data: the text and the reason of a finding (`check`, `step finish`) and
  the diagram of `plan --mermaid`. `lock`, `lease acquire`, `lease heartbeat`, `lease release`, `step` and
  `checkpoint` print their JSON as `key: value` lines, one leaf a line, in the keys' alphabetical order: a nested key
  after its parents and a dot (`current.holder: a`), null or an empty object as `-`, a list as JSON (`dossier.files:
  [".regia/stato.md"]`). `step finish` prints its checks between the other keys and `dossier.*`: a summary line, then
  the first three findings, a line each, and how many more there are; one line when there are none or the checks could
  not run. `projects`, `task list`, `task show` and `lease list` print a line per item, as their sections say. A line
  of the catalog, such as `(nothing)` for an empty list, is in the user's language (`REGIA_LANG`, then the system's
  locale).
- **The activity log.** A native command that touches a project or a task appends a line to the prototype's log of
  what sessions work on, which the moviola reads to split a session into stretches: `lock acquire`, `renew`,
  `release`; `lease acquire`, `heartbeat`, `release`; `step start`, `renew`, `finish`; `comment`; `declare`; `project
  new`; `task new`, `status`, `maturity`, `block`, `unblock`, `parent`, `move`. The reads, `lock status`, `lease
  list`, `checkpoint`, `project set`, `project mirror` and `product` write none. The line is written once the arguments pass the
  checks of the prototype's parser and, for a tracker command, once `tracker.json` is read, before the command runs: a
  refusal or a failure after that still leaves it (but `declare` checks the project's id before it writes). It goes to
  `dichiarazioni/<session>.<pid>.jsonl` in the state folder, one file per session and process, only appended to until
  the controller's maintenance merges the quiet ones into a file a month (`compattate-YYYY-MM.jsonl`), as a JSON
  object in the prototype's words: `v` (1), `ts` (to the second), `sessione` and `agente` (the first id set among
  `CLAUDE_CODE_SESSION_ID`, `ORCA_AGENT_SESSION_ID` and `CODEX_THREAD_ID`, and its key, `claude`, `orca` or `codex`),
  each id set under its key, `progetto` and `task` when the command names them, `comando` (the prototype's command:
  `lease prendi`, `commento`), and `ruolo`: `orchestratore` for `step`, else `--role` of `declare` or `REGIA_RUOLO`,
  when set. Never a body, a title or a spec. Without a session id, or when the line cannot be written, nothing is
  recorded and the command does not change; with `REGIA_DEBUG` set, a line on stderr says so. Only
  [`declare`](#declare) fails then.
- **An unknown key or value fails closed.** A key or an enum value the table does not list is an error,
  exit 1, never a key passed through in Italian.
- **Values of options** pass as they are unless the table names an enum for them. A value never starts with a
  dash. An option with many values (`--reports-processed a b`) takes every value that follows it, as the
  prototype's `nargs="*"` does.

## Exit codes

| Exit | Meaning |
|---|---|
| 0 | done; also `lock status` on a held lock, `check` with findings, `budget` with an unknown value, `step finish` whose checks or dossier failed (the outcome says so), `checkpoint` whose push failed |
| 1 | error: a wrong argument to a command of the facade table, through the facade and natively (but natively `init`: 2), a step that cannot close (`step finish` on your lock with no step open), a `checkpoint` that could not even try (a project with no folder), a `declare` with no session id, a key or value the table does not know, `workers` when the agents' app does not answer, `controller run` on arguments that do not hold |
| 2 | a wrong argument to a command the binary's own parser reads (`brief`, `budget`, `agents show`, `launch`, `policy`, `workers`, `self-update`, `moviola`, `product`), and to `init` natively, as the prototype's parser exits; an override `policy set` does not write, and an unknown project for `policy proposals`; `path` outside a dossier without `--project`; `compact-decisions` with no dossier; `lighten` on a folder that is not the root of a git worktree |
| 3 | **refused** (`regia`): a lock or a lease that is someone else's, a lock busy for more than 3 s, `step start` on a lock held by another orchestrator, `controller run` while another controller is active, `dailies start` while the previous chat has no closing file, `init derive` on a different file at the destination, `init apply` on a copy of the skill it did not write |
| 4 | `init derive` and `init apply`: the tracker is not ready, or an item blocks every write |
| 5 | `init apply`: a write failed |

**3 has two meanings, and the table does not normalize it.** In `regia` it means *refused*: the operation was
not done, and it is not an error. The orchestrator's prompt relies on it (`step start` exits 3 when another
orchestrator is active), and so does the precheck. The prototype's precheck (`tools/precheck.py`), which stays
in Python past v0.1, uses 3 for *nothing to do*. The facade passes every exit code of the prototype as it is,
3 included (#440); a native command keeps the same codes. A caller reads 3 by the program that gave it.

## Variables

| Variable | Meaning | Status |
|---|---|---|
| `REGIA_ENGINE` | `python` runs the command on the prototype, `rust` in the binary; another value is an error | #440, new value `rust` |
| `REGIA_NOW` | the instant the product's clock reads, ISO 8601 with its offset; set by the harness to the fixtures' instant, `2026-01-10T09:00:00Z` | new: the harness sets it on every run of a recorded case (not on the live comparison, which keeps the real clock), and the native `lock`, `lease`, `step`, `checkpoint` (the date of its commit too), `policy`, `brief`, `dailies start`, `controller run` and `moviola` read it |
| `REGIA_TODAY` | the day the brief counts due dates from | existing |
| `REGIA_LANG` | the language of the catalog's lines (`labels.ftl` and the others): a value that starts with `it` is Italian, any other value English; empty or unset, the system's locale decides, and English if it has none | new: ADR 0017 §6 (the product's own variable, named after it) |
| `REGIA_HOME`, `REGIA_RUNTIME`, `REGIA_PYTHON`, `REGIA_CLAUDE_CREDENTIALS`, `REGIA_CODEX_AUTH`, `REGIA_RUOLO`, `REGIA_DEBUG` | the prototype's, unchanged | prototype |
| `MOVIOLA_ATTIVITA`, `MOVIOLA_PROGETTI` | the raw activity store's folder and the projects' registry of [`moviola consolidate`](#moviola-consolidate) | prototype, kept by #491 (Decision A) |
| `MOVIOLA_TASKS`, `MOVIOLA_ORE_STALLO`, `MOVIOLA_TETTO_ROUND` | the issues' file, the hours of a stall and the cap of rounds of [`moviola due` and `collect`](#moviola-due-moviola-collect-moviola-record-and-moviola-commit) | prototype, kept by #492 as a proposal |

The prefix follows the product's name (ADR 0017 §6); the prototype's own variables keep `REGIA_`.

## Tracker commands

The commands that read and write the tracker through `gh`, and the two that prepare it, `setup` and `init`.
By routing group: the reads `projects`, `task show`, `task list` and `plan` pass at #500 (F55); the writes
`task new`, `task status`, `task maturity`, `task block`, `task unblock`, `task parent`, `task move`,
`comment` and `project mirror` at #501 (F56); `brief`, `setup`, `project new`, `project set` and `init` are in
the group `state`, at #502 (F57). `projects` sits in F55 and in F57 in the plan; the table puts it in the
reads (#440/V9).

- **Statuses** are canonical ids, as values and as arguments: `inbox`, `proposal`, `approved`, `in_progress`,
  `decision`, `done`, `discarded`, and `unset` as the key that counts the tasks with none. The labels of the
  owner's Project stay in its catalogs. **Maturity**: `draft`, `ready`. `task list --status` takes `unset` too, as the
  prototype's filter does: a task with no status passes no filter, so `unset` adds none, and `--status unset` lists
  nothing. Natively any other value is refused with 1: `` `<value>` is not a status``.
- **The tracker's configuration.** Natively, `tracker.json` is read by the prototype's rule (`config_tracker`): the
  state folder's when it is there, else `config/tracker.json` of the dossier. The state folder's is checked as the
  prototype checks it: a JSON object with `owner`, `repo`, `project_number`, `project_id`, `project_url`,
  `status_field_id` and `status_options`, which has an option for every status. One that does not hold is an error,
  exit 1, `invalid local tracker config <file>: <what is wrong>` (`missing the keys …`, `not a JSON object`,
  `status_options is not an object`, `status_options without …`); `invalid tracker config <file>: …` when it is not
  JSON or a value has the wrong type; `cannot read <file>: …` when it does not read. The dossier's is never read in
  its place. With neither file: `no tracker config: looked in <files>`, 1. When `init derive` or `init apply` has
  anchored the app (T08), the file read must name the anchor's repo and Project and bind the statuses as it does;
  otherwise the error, 1, names both and what to do.
- **A value that starts with a dash** is written `--name=value` (`--body=- a list item`), the one form in
  which the prototype's parser takes it (#440/V10). Without `=` such a value is refused.
- **Text output.** `setup`, `task status`, `task maturity`, `task block` and `task parent` print a line the
  skill does not read: it reads the exit code (checked by #440 against `skills/regia/`). The other commands
  print text without `--json` too: through the facade the prototype's, as it is; natively as
  [Conventions](#conventions) says.

### The issue, as every command gives it

`task list`, `task show`, `brief` and the nodes of `plan` share the keys of the issue (`conformita.md` §3.1):
`number`, `title`, `state` and `state_reason` (GitHub's), `status`, `project` (`progetto`, from the label),
`project_field` (`campo_progetto`, the value of the Project's field «Progetto», #338), `maturity`, `objective`
(`obiettivo`, a boolean: whether it is an Objective), `labels`, `parent`, `sub_issues` (`sub`, pairs `[number,
GitHub state]`), `blocked_by` (`bloccato_da`, pairs), `blocked_by_total`, `url`, `updated_at`, `created_at`,
`closed_at`. `task list` and `brief` add the graph's measures: `unblocks` (`sblocca`, approved tasks
downstream), `unblocks_total` (`sblocca_totale`, every task with a status downstream), `chain` (`catena`, the
longest chain downstream, itself included), `cycle` (`ciclo`). `brief` adds the due date, `due` (`entro`), with
`due_soon` (`entro_vicino`) or `overdue` (`entro_scaduto`). `task show` adds `body` and, with `--comments`,
`comments`.

### `brief`

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `brief` | `brief` | `--project` | 0; 1 an error of the tracker or of its configuration; 2 a wrong argument |

**Output**, every key of `brief.toml`: `waiting_on_owner` (`aspetta_me`), `ready` (`pronti`), `in_progress`
(`in_corso`), `by_project` (`per_progetto`, keyed by project id and then by status: both are data), and only when
they are not empty `session` (`sessione`, the items labelled `sessione`), `graph` (`grafo`: `cycles`, `truncated`,
`children_waiting` (`figli_che_aspettano`, pairs `[child, parent]`)), `due_ignored` (`entro_ignorati`: `number`,
`value`), `controller`, `codex_token` (`token_codex`), `dossier`, `outside_tracker` (`fuori_dal_tracker`),
`standup`.

- **`controller`**: `last_round` (`ultimo_giro`), `stale` (`vecchio`), `budget` (`rounds`, `since`, `reason`,
  `alarm`), `to_open` (`da_aprire`: `name`, `day`, `outcome`, `folder`, `prompt`, `reason`, `attempts`),
  `held_by_previous` (`precedente_aperta`, always there, empty or not: `name`, `day`, `open_since` (`aperta_dal`)),
  `to_resume` (`da_riprendere`:
  `project`, `session`, `resumes`, `how`, `host_command` (`comando_orca`), `reason`, `folder`, `origin`, `surface`
  (`adapter`), `service` (`agente`), `host_session` (`sessione_orca`), `transcript`).
- **`codex_token`** (`token_codex`): the warning that Codex's token expires, a sentence in the prototype's language
  (data).
- **`dossier`**: `project`, `folder`, `problem`, `branch`, `ahead`, and only where they apply `detail`; `repo`,
  `task`, `never_pushed` (`mai_pushato`), `expected` (`atteso`) on a worker's branch; `repo` and `location_declared`
  (`sede`, only when true: the registry declares where the clone is) on a product without a clone. **Problems**:
  `folder_missing`, `not_a_repo`, `no_remote`, `no_upstream`, `detached_head`, `git_failed`, `not_pushed`,
  `branch_not_pushed`, `product_without_clone`.
- **`outside_tracker`**: keyed by project, `total`, `items`, `more`; an item as a finding of [`check`](#check), its
  `check` a check id.
- **`standup`**: `date`, `outcome` (`esito`: `done`, `checks_failed`, `summary_failed`, `script_failed`,
  `collection_failed`, `skipped_for_budget`), `folder`, `audio` (null unless the standup is done).

The names of these four keys, those of `standup` and those of the seven checks below are ratified, with the
dossier's map of names on 23/12.

**The native brief** (#450) reads the controller's files, the dossiers' git, the checks of [`check`](#check) and the
last standup itself, and adds `not_ported`: what it does not produce. That would be `outside_tracker:<id>` for a
check of the prototype it did not run, by the ids of the table's `check_id`; it runs all nineteen since #894, so
`not_ported` holds only `codex_token`, when the probes have no consent, as its token is read only with it (ADR 0001
§6), and is empty otherwise. It runs `dispatch-out-of-scope` as [`check`](#check) does, and the checks of the
harness files on the products of each project's registry. Its text prints every key in the catalog's words, in the
prototype's order; the checks' notes go to stderr, with `--json` too, and so does the warning of
`dispatch-out-of-scope` when Orca does not answer, which the prototype's brief does not print.

### `projects`

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `projects` | `progetti` | | 0; 1 |

**Output**: a list, one entry per Objective: `id`, `objective` (`obiettivo`, the number of the Objective
issue), `title` (`titolo`), `status`, and the keys of the registry that `project new` writes, `folder`
(`cartella`), `playbook`, `priority` (`priorita`), `wip`, `auto_defaults` (`default_automatici`), `repo`,
`products` (`prodotti`, a list). `priority` and `wip` are the registry's strings. **The entry is open**
(ADR 0001 §11): any other key of the block `<!-- regia:progetto -->`, written by hand, passes as data, with its
name as it is; two keys that land on one name are an error. `locations` (`sedi`) is the registry's line as it is
written, `none` included; [`project set`](#project) gives the same key as a map. **Text**, natively: a line per
entry, the id, `#` and the Objective's number, the title, the status in brackets, then `folder=` (`?` with none),
`repo=` (`-` with none) and `products=` with how many.

### `project`

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `project new` | `progetto new` | `--id`, `--title` (`--titolo`), `--folder` (`--cartella`), `--playbook`, `--objective` (`--obiettivo`) or `--objective-file`, `--definition-of-done` (`--fatto`) or `--definition-of-done-file`, `--mandate` (`--mandato`), `--priority`, `--wip`, `--auto-defaults` (`--default-automatici`, `no` or hours), `--color` (`--colore`), `--repo`, `--products` | 0; 1 |
| `project set` | `progetto set` | `--project`, `--repo`, `--products`, `--locations` (`--sedi`), `--wip`, `--priority`, `--dry-run` | 0; 1 |
| `project mirror` | `progetto riempi` | `--dry-run`, `--pause` (`--pausa`, seconds between two writes) | 0; 1 when an item could not be written, in JSON too |

`--products` takes repos separated by commas, or `none`, which the table translates to the prototype's
`nessuno`: any other value passes as it is. `--locations` says where the products' clones are on this machine:
`<owner>/<name>=<alias>/<path>` separated by commas, the path relative to the root the alias names, or `none`,
which the table translates to the prototype's `nessuna`. The aliases (`radice`, `progetti`) are data of the
registry, and pass as they are; an unknown alias, an absolute path or one that leaves the root is refused before
any call. A relative `--folder` of `project new` is the caller's: the facade makes it absolute, because the registry
keeps the folder as it is written and the other commands start the prototype in the dossier's root (#908); the native
`project new` records it absolute by the same rule (#878).

**The two texts of `project new` from a file** (#697, names provisional): `--objective-file <file>` and
`--definition-of-done-file <file>` take the place of the option on the line. The binary reads the file, a relative one
from the caller's folder, before it chooses the engine, and passes its text as if it were on the line, so the option
works on both engines and the prototype never sees it. The file is UTF-8; `\r\n` becomes `\n`, and the blanks at its end
go. A file that does not read or has no text, and a text given twice (on the line and by a file, or by two files), are
errors, 1, before any call. In the table such an option has `text_of`, the option whose value the text is.

**`project new`**: `project` (`progetto`), `objective`, `scaffold` (the files written in `.regia/`), and with
`--repo` `repo`, `git` (`init` or `existing`: whether the folder was a repo already), `first_push`
(`primo_push`, a sentence). **`project set`**: `project`, `objective`, `repo`, `products`, `wip` and `priority`
(integers, or null), `written` (`scritto`), `comment` (`commento`, the id of the comment that records the
levers, or null), `locations` (`sedi`, always there: a map from each repo, in lower case, to its location, empty
when there is none; in `projects` the same key is the block's text, as written), and with `--products`
`agents_md`: the products' line of the dossier's `AGENTS.md`, realigned with the registry, as `file` (null when
the project's folder is missing), `outcome` (`esito`: `realigned`, `unchanged`, `dry_run` or `not_written`),
`action` (`azione`: `replaced`, `added`, `removed`, or null) and `reason` (`motivo`, the prototype's sentence when
it is not written, which is a warning on stderr too). **`project mirror`**: `dry_run`, `items` (how many issues the Project has), `options_added`
(`opzioni_aggiunte`), `already_right` (`gia_giusti`), `to_write` (`da_scrivere`, triples `[number, field,
label]`), `written` (`scritti`), `unlabeled` (`senza_etichetta`), `unknown_label` (`etichetta_ignota`, pairs
`[number, label]`), `failed` (`falliti`, pairs `[number, reason]`).

**The field `Progetto`** (ADR 0021 of the dossier, #454): the label `progetto:<id>` is the source, and the
Project's single-select field is its mirror, for the views that group and slice by fields. Its ids are in
`tracker.json`, `progetto_field_id` and `progetto_options`; when the tracker has others, they are written back
into the file the configuration was read from, which keeps its keys in their order. `task new` and `task move`
give the issue its value after their own work. `project new` adds the new project's option first, creating the
field with it when the Project has none, then gives its Objective the value; when the tracker answers the new
option with new ids for the others, a warning says so and the fill runs again. A failure of the field is a
warning on stderr, with the same exit code and the same work done. `project mirror` brings every issue of the
Project to its label, closed ones included: it adds the options the registry lacks, leaves alone the issues
already right, waits `--pause` between two writes (0.4 seconds by default; a number of seconds, 0 or more), and
waits out the tracker's limits, up to four attempts. A dry run writes nothing, not an option and not
`tracker.json`. It records no line in the sessions' log.

### `task`

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `task new` | `task new` | `--project`, `--title`, `--body` (`--corpo`), `--body-file`, `--parent` (`--padre`), `--blocked-by` (`--bloccato-da`, numbers separated by commas), `--maturity` (default `draft`), `--status` (default `inbox`) | 0; 1 |
| `task status <n> <status>` | `task stato` | `--comment` (`--commento`), `--on-behalf-of-owner` (`--per-conto-del-titolare`), `--role` (`worker`, `chat`) | 0; 1 |
| `task maturity <n> <maturity>` | `task maturita` | | 0; 1 |
| `task block <n>` | `task blocca` | `--by` (`--da`, the blockers) | 0; 1 |
| `task unblock <n>` | `task sblocca` | `--by`, `--reason` (`--motivo`), `--on-behalf-of-owner`, `--role` | 0; 1 |
| `task parent <n> <parent>` | `task padre` | | 0; 1 |
| `task move <n>` | `task sposta` | `--project`, `--parent` (default: the project's Objective) | 0; 1 |
| `task show <n>` | `task show` | `--short` (`--breve`), `--comments` (`--commenti`), `--since` (`--dal`, an instant; alone it implies `--comments`) | 0; 1 |
| `task list` | `task list` | `--project`, `--status` (a list: `approved,in_progress`), `--ready` (`--pronti`), `--waiting-on-owner` (`--aspetta-me`), `--objectives` (`--obiettivi`), `--include-closed` (`--anche-chiusi`), `--order graph` (`--ordine grafo`) | 0; 1 |
| `task archive-children` | `task archivia-figli` | `--parent` (`--padre`), `--dry-run` (`--prova`), `--moves-file` (`--elenco`, required without `--dry-run`), `--limit` (`--limite`), `--pause` (`--pausa`, seconds between two writes) | 0; 1 |

`done` and `discarded` close the issue, any other status reopens it, and after a close the status is written
twice, three seconds apart, because the Project's workflows can rewrite it (`conformita.md` T10, T11).

`task new`, `task parent` and `task move` count the parent's sub-issues before any write, and refuse a parent
at GitHub's cap of 100 (#505), closed sub-issues included. From 90 to 99 sub-issues, counted before the write, they
warn on stderr and go on, as the prototype has since #624; `--json` and stdout do not change. A parent the task has
already is not counted, and gets no warning. The warning and the refusal name `task archive-children --parent <n>`
only on a machine where it runs, a dossier with the prototype's entry point and an interpreter for it, whatever
`REGIA_ENGINE` says; elsewhere they say that the closed sub-issues count too, and to choose another parent (#920).
The warning's words are the catalog's; the refusal's are not, as before. The app's idea refuses a full Objective
with the same words, and has no warning. `task parent` does nothing when the task is a child of that parent already
(#512/V1); otherwise it sends `replaceParent`, as the prototype has since #624: a task with another parent,
open or closed, changes parent, and a task with none gets one. `task move` replaces the parent too. With the field `Progetto` configured,
`task new` writes its value after the status, and `task move` after the parent (see `project`).

**`task new`**: `task`, `parent`, `url`; a relative `--body-file` is the caller's, since the facade starts the
prototype in the caller's folder for it (#908). **`task unblock`**: `number` (`numero`), `unblocked` (`sbloccati`),
`not_blocking` (`non_bloccanti`, the numbers that did not block it: a warning, not an error), `comment` (the
id of the signed comment with the reason, or null). **`task move`**: `task`, `from` (`da`), `to` (`a`),
`parent`. **`task list`**: a list of issues without `body`. **`task show`**: the issue with `body`, and
`comments`, oldest first: `id`, `created_at` (`creato`), `role` (`firma`), `url`, `body`, `shortened`
(`accorciato`: a worker's body is its first line). `role` is the role the comment's signature carries, and
`titolare` for a comment with none: data, as the markers already published are (`conformita.md` M2, §8.4).
With `--since`, `task show` adds `body_edited_at` (the instant of the body's last edit, or null) and
`body_edited_after_since` (whether that edit is after the instant given).

**Text of the reads**, natively. `task list`: a line per issue, `#<number> [<status>] <title>` (`-` for no status),
then in parentheses its maturity, `blocked_by` and its open blockers, `parent #<n>`; with `--ready` or `--order
graph`, `· unblocks <n> · chain <n>` (with `(unblocks_total <n>)` when it differs), `· cycle`, or nothing for a task
that unblocks nothing; `(nothing)` for no issue; the graph's warnings on stderr. `task show`: the same line, then
`project: <id>  ·  state: open` or `closed`, and the URL; `sub_issues:` and `blocked_by:` with each one's state; the
body, unless `--short`; `! body edited after <since>: <instant>` when it was; with comments, `comments: <n>`
(`comments since <since>: <n>`), then each one as `[<created_at> · <role>] <url>` and its body, with `  (…)` after a
shortened one.

**`task archive-children`** moves the closed sub-issues of `--parent` under closed archive issues, children of the
same parent with the label `archivio` and no project label, because GitHub counts the closed sub-issues in its cap
of 100. With `--dry-run` it writes nothing; without it, it saves the plan and each move in `--moves-file`, one JSON
line each, before the first write. The facade starts it in the caller's folder, so a relative moves file is the
caller's. **Output**: `parent` (`padre`), `children` (`figli`, how many sub-issues), `closed_to_move`
(`chiuse_da_spostare`), `existing_containers` (`contenitori_esistenti`), `new_containers` (`contenitori_nuovi`),
`dry_run` (`prova`), `moves` (`spostamenti`: `child`, `old_parent`, `new_parent`, a number or `nuovo-<i>` for the
i-th archive issue to create, data), and after a run that wrote `created_containers` (`contenitori_creati`) and
`moves_file` (`elenco`).

### `plan`

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `plan` | `piano` | `--project` or `--root` (`--radice`), one of the two; `--mermaid`; `--max-nodes` (`--max-nodi`, default 25) | 0; 1 |

**Output**: `command` (`comando`), `date` (`data`), `root` (`radice`), `project`, `nodes` (`nodi`: `number`,
`title`, `status`, `project`, `parent`, `unblocks`, `chain`, `cycle`, `external` (`esterno`, one step outside
the perimeter)), `edges` (`archi`, pairs `[blocker, blocked]`), `nested` (`annidati`, edges between a parent and
its child, in the note), `main_line` (`linea`), `inbox_hidden` (`inbox_fuori`), `truncated` (`tagliati`),
`edges_lost` (`archi_persi`), `mermaid` (the diagram, or null). `command` is the command line that drew the plan,
and `mermaid` quotes it: through the facade the prototype's, in its words; natively the binary's, `regia plan --root N`
or `--project X`, then `--mermaid`, then `--max-nodes N` when it is not 25.

### `comment`

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `comment <n>` | `commento` | `--body`, `--body-file`, `--on-behalf-of-owner`, `--role` | 0; 1 |

**Output**: `number`, `id` (the comment's id, the `databaseId` the step records; null when the URL `gh`
printed does not end with it), `url`. The comment is signed: a blank line, a visible line, and the marker
`<!-- regia:autore ruolo=<role> sessione=<id> -->` as its last line, in the prototype's words (`conformita.md`
M1). The role is `titolare` with `--on-behalf-of-owner`, then `orchestratore` when this session holds the open
step of the issue's project, then `--role`, then `chat` (M3). A relative `--body-file` is the caller's: the facade
starts the prototype in the caller's folder for it, which changes neither the signature nor the project (#908).

Natively, before any call to `gh`, an error exits 1 with a sentence in English: `argument number: invalid int value:
'<n>'`, before the tracker's configuration is read; after it, `no body: pass --body or --body-file`, `<file>: <the
system's message>` for a `--body-file` that does not read (the system's part is in the system's language), `<file>:
not UTF-8 (…)`. The text and the warning come from the catalog: `comment added to #<n>`; on stderr, with exit 0,
`warning: the id of comment <id> was not recorded in the step (<why>)` when the issue's labels could not be read, or
the state could not be read or written.

### `setup` and `init`

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `setup` | `setup` | | 0; 1 |
| `init` | `init` | none | 0; 1 the plan could not be computed; 2 natively, any argument |
| `init plan` | `init piano` | `--owner` (GitHub's owner of the tracker, default the user of `gh`), `--repo`, `--project-title` (`--progetto-titolo`); natively `--desk-project` | 0; 1 the plan could not be computed; 2 natively, a wrong argument |
| `init derive` | `init ricava` | the same, `--destination` (`--destinazione`), `--overwrite` (`--sovrascrivi`); natively `--desk-project` | 0; 1; 2 natively, a wrong argument; 3 a different file at the destination; 4 the tracker is not ready |
| `init apply` | `init applica` | the same, `--dry-run` (`--a-secco`); natively `--desk-project`, `--overwrite-skills` | 0; 1; 2 natively, a wrong argument; 3, also a copy of the skill the installation did not write; 4, also a skill that cannot be rendered; 5 a write failed, a copy of the skill's too |

`init` alone is `init plan` and takes no option. `--desk-project` and `--overwrite-skills` are the native engine's
only (#885): the prototype installs no skill, and the facade refuses them on its way. The prototype's `init` exits with 2 on a wrong argument
(argparse of `inizializza`); through the facade a wrong argument is refused before, with 1. A relative
`--destination` is the caller's: the facade starts the prototype in the caller's folder for it (#908).

**`setup`** creates the five base labels, or updates them in place, in the prototype's order and colors. Each
has a canonical id, in English: `type:objective`, `maturity:draft`, `maturity:ready`, `parked`, `session`
(`[[base_labels]]` of `formats/tracker_v1.toml`). The name and the description are those of the user's
language (`labels.ftl`; `REGIA_LANG`, then the system's locale): in Italian the prototype's, byte for byte
(`tipo:obiettivo`, `maturità:abbozzo`, `maturità:pronto`, `parcheggiato`, `sessione`); in English the name is
the id. A label is recognized by its id or by its Italian name, by every reader of the tracker, `init plan` and
`init apply` included. The other writes that name a base label (`project new`, `task new`, `task maturity`, the
app's idea) give it the name the tracker has: they read the repo's labels once, right before the write, and write
the id when the tracker has the id and not the Italian name, else the Italian name, as they do when the read
fails. `task maturity` takes the other maturity off by the name the issue can carry; when the tracker has both, by
the one the issue carries. The step's prompt names the parked label the tracker has. `init apply` creates a
missing label in the language of the base labels the tracker has already, and in the user's language when it has
none, as `setup` does; in Italian it writes the prototype's labels byte for byte. The English names were ratified
on 23 December 2026, with the names map.

**`init plan`**: `owner`, `repo`, `project_title`, `ready` (`pronto`: every item of the environment and of the
tracker is present), `items` (`voci`), `gh_calls` (`chiamate_gh`, the calls made, as command lines). **An
item**: `item` (`voce`), `scope` (`ambito`: `environment`, `tracker`, `local`, `manual`), `outcome` (`esito`:
`present`, `missing`, `different`, `error`), `action` (`azione`: `none`, `create`, `update`, `manual`,
`install`), `detail` (`dettaglio`, prose). **`init derive`** adds `outcome` (`written`, `would_write`, `same`,
`different`, `not_ready`), `exit_code` (`esito_codice`) and `destination`. **`init apply`**: `owner`, `repo`,
`project_title`, `dry_run` (`a_secco`), `writes` (`scritture`: `item`, `command`), `skills` (native only: `item`,
`outcome`: `written`, `would_write`, `same`, `different`; `copies`: `destination`, `write`, `remove`, the files
written or removed, or that a dry run or `--overwrite-skills` would write or remove), `config` (`configurazione`:
`destination`, `outcome`, also `after_the_writes`), `ready`, `items`, `gh_calls`, `exit_code` (`esito`, an
integer), and `error` after a failed write.

**`init apply`** creates what the plan finds missing, in the prototype's order: the repo, the labels, the Project,
the options of `Status`, the field `Progetto` (only when the repo has `progetto:*` labels already); then it
derives as `init derive` does. It exits with 4 and writes nothing while an item blocks every write (`gh` without
the scope `project`, a public repo, an item to do by hand); a second run on a tracker it completed writes nothing.
It stops at the first write that fails, exits with 5 and prints the plan computed again, so the next run
completes the rest. `--dry-run` lists the writes, with placeholders for the ids they would create, and makes
none. Like `init derive`, it anchors the app to the tracker only without `--destination`, and never in a dry run
(T08).

**The agents' skill** (#885). The binary carries its skill (`skills/` of this repo) and fills its four placeholders:
`{{REGIA_HOME}}` from `REGIA_HOME`, `{{HOME}}` the home, `{{TRACKER_REPO}}` the tracker the command names,
`{{DESK_PROJECT}}` from `--desk-project`; a value not given comes from the record of an installed copy. The rules are
the prototype's installer's (`tools/install_skills.py`): an unknown placeholder, one with no value, or double braces
left are an error, except `{{REGIA_HOME}}` alone with no value, which becomes `none` (the skill installs on a
machine with no prototype; before a part of a path it is still an error); a part of a path after `{{REGIA_HOME}}` or
`{{HOME}}` takes the machine's separators; only `.md`
files are filled. `init plan` compares the copies in `~/.claude/skills` and `~/.agents/skills` with that render, as
the prototype compares with its own (a copy of the raw source is different); a missing copy needs no render. Each
copy is `missing`, the same, of another version, with other values, changed since it was installed, or not installed
by the product. `init apply` installs the skill when it writes this machine's configuration, as for the anchor: not
with `--destination`. It renders it before the first write, and a skill it cannot render stops every write, with 4.
After the tracker's writes, if none failed, it checks both copies before writing either: the files it wrote, or
would write, are its own, as the record says (`.installed.json`, the last file written in each copy); a copy with a
file changed or never written by it stays, with the whole skill, exit 3, unless `--overwrite-skills`, which makes
each copy the render and removes the rest. A copy of another version or other values is replaced without asking. A
second run writes nothing, and `--dry-run` lists the files. The prototype's installer puts its Italian skill back
over the product's, record included; the product then keeps it without the option.

### `product propose` and `product create`

The repo of a project's code (#697): the owner is asked for it in a Decision, and it is created, private, only once they
have answered. Native only, as `policy`; the names are **provisional**. The word is not `project` because a `project` of
the binary's own parser would hide `project new` and `project set`, which go through the table.

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `product propose` | none | `--project` (required), `--name` (the project's id without it) | 0, also when the project's proposal is open already; 1 nothing proposed, or the issue is there and something after it failed; 2 a wrong argument |
| `product create` | none | `--decision` (the issue's number, required), `--name` | 0, also when it was done already; 1 no clear answer, or a repo or a registry that does not allow it, with nothing written; or the repo is there and the registry could not be written; 2 a wrong argument |

**`product propose`** opens an issue under the project's Objective, ready, with a whole spec and the command to run once
the owner has answered; then it writes the memo, and last the status `decision`. It creates no repo. The memo has one
question and three options: A creates `<owner>/<name>`, B asks for another name, to be written in the answer, C is no
repo for now; the recommendation is A. It refuses a name that a repo has already, one of another owner, and one too long
for the title of the option A to show whole. A project has one open proposal at a time, known by a hidden line in its
body (`<!-- regia:prodotto progetto=<id> repo=<owner>/<name> -->`, in the memo too): with one there, the command gives its number and
opens no other, and writes what an interrupted run left out.

**`product create`** reads the issue's last memo, which must be one `product propose` wrote, and the owner's last comment
after it: one signed for the owner (`comment --on-behalf-of-owner`, the app), or one with no signature, written on the
site. A comment signed by a chat, a worker or an orchestrator is not theirs, and one that opens with «Consultazione:»
decides nothing. In doubt it is a no: a comment with a part of a signature that does not read stops the command, and so
does a last comment that is not an answer, whatever came before it. An answer starts with the option's letter, alone or
before a mark (`A`, `A)`, `B: …`), after `Decisione:` or `Decision:` if it is there; quotes and blocks of code do not
count. The issue and its memo must still name one project and one repo, and the issue must be of that project: a
proposal moved or edited is answered no more.

- `A` alone, or with the option's own text, creates the name proposed.
- `B`, or `A` with other words, needs `--name`, and the name must be in the answer, whole and letter for letter; the
  text of the option A counts for the name it proposes, the text of B for none.
- `C`, a Decision discarded, with no status, or closed before the repo was created, and any other answer: 1, and
  nothing is written.

Then it creates the repo, always private and of the owner of `tracker.json`, adds it to the products of the registry
after those that are there, and realigns the products' line of the dossier's `AGENTS.md` as `project set --products`
does. All it can refuse for is read before the first write. Run again after a failure, it registers the repo that is
there without creating one, only if GitHub gives it under that same name, and private; run again once done, it says so,
also when the Decision is closed by then, and realigns `AGENTS.md` if it was not.

**Output** with `--json`. `product propose`: `project`, `decision` (the issue's number), `repo`, `opened` (this run opened
the issue), `completed` (this run finished one left half done), `url`. `product create`: `project`, `decision`,
`objective`, `repo`, `created` (this run created it), `registered` (this run added it to the products), `products` (all of
them), `agents_md` as in [`project`](#project), or null when the file could not be written, which is a warning. Neither
records a line in the sessions' log.

### The ratified names of the tracker commands

The names of `conformita.md` §8.1–§8.3 marked ⚠ for these commands, and the five names of `brief` where §8.3
and ADR 0001 §11 differ. The proposal is what the table holds, and the owner ratified it on 14/11 (#223).

| Prototype | Proposed | Left out | Why |
|---|---|---|---|
| `aspetta_me` | `waiting_on_owner` | `awaiting_owner` (§8.3) | the name of ADR 0001 §11, already in the native brief, the app and their tests; the two say the same |
| `per_progetto` | `by_project` | `per_project` (§8.3) | ADR 0001 §11 and the native brief; `by` reads as a grouping, `per` as a rate |
| `sessione` (brief) | `session` | `needs_session` (§8.3) | ADR 0001 §11 and the native brief. `needs_session` is clearer, and `session` is a session id in `declare`: the strongest case for a change at the gate |
| `obiettivo` (issue) | `objective` | `is_objective` (§8.3) | ADR 0001 §11 and the native brief; in `projects` the same word is the number of the Objective, which the shape keeps apart |
| `ultimo_giro` | `last_round` | `last_cycle` (the table before), `last_tick` | a round of the controller, as `controller run --rounds`; `cycles` already means the graph's cycles in the same brief |
| `giri` (controller budget) | `rounds` | `cycles` (the table before) | the same word as `last_round` and `--rounds` |
| `da_aprire`, `da_riprendere` | `to_open`, `to_resume` | `pending_launches`, `stopped_sessions` | what the controller would open and resume, in its own words |
| `task maturita` | `task maturity` | `task readiness` (§8.1) | `maturity` is the name the issue, the labels' prefix and the values `draft`, `ready` already share |
| `abbozzo` | `draft` | `stub` | the spec is a draft to complete, not a placeholder |
| `--obiettivo` | `--objective` | `--goal` | the English of `tipo:obiettivo`, as the key |
| `--fatto` | `--definition-of-done` | `--done` | the full name of the section it fills; `--done` reads as a flag |
| `--mandato` | `--mandate` | `--scope` | the mandate is a term of the regia; `scope` would mix it with `init`'s `scope` |
| `--default-automatici`, `default_automatici` | `--auto-defaults`, `auto_defaults` | `--auto-choices` | the defaults taken alone after a time |
| `--prodotti`, `nessuno` | `--products`, `none` | `--product-repos` | the repos of the products; `none` translates, so a repo called `none` is never written by mistake |
| `progetto riempi` | `project mirror` | `project fill`, `project sync`, `project backfill` | the field is the mirror of the label (the prototype's `rispecchia_progetto`); `fill` says nothing of what, `sync` reads two-way, `backfill` is the budget policy's `riempimento` |
| `--pausa` | `--pause` | `--delay` | seconds between two writes |
| `gia_giusti`, `senza_etichetta`, `etichetta_ignota` | `already_right`, `unlabeled`, `unknown_label` | `ok`, `no_label`, `foreign_label` | `ok` is a key of other outcomes; `unknown` because the label names no project of the registry |
| `--da` (`task block`, `task unblock`) | `--by` | `--blockers` | `task block 12 --by 3` reads as a sentence |
| `non_bloccanti` | `not_blocking` | `skipped` | the numbers that did not block the task |
| `--per-conto-del-titolare` | `--on-behalf-of-owner` | `--on-behalf-of-user` (§8.2) | "owner" is the owner of the regia everywhere in the product (`waiting_on_owner`); GitHub's owner appears only in `init --owner`, where it is the account of the tracker |
| `--aspetta-me` | `--waiting-on-owner` | `--awaiting-me` (§8.2) | the same words as the brief's `waiting_on_owner`; the agents that read it are not "me" |
| `--dal` (`task show`) | `--since` | `--from` | a lower bound with no end; `moviola export --from` opens a range with `--to` |
| `firma` | `role` | `signature`, `signed_by` | the role the signature carries, the same word `--role` writes |
| `accorciato` | `shortened` | `truncated` | `truncated` is a list of the graph and of the plan |
| `linea` | `main_line` | `critical_path` | the longest drawn path, not the critical path of a schedule |
| `inbox_fuori` | `inbox_hidden` | `inbox_without_edges` | the Inbox tasks left out of the drawing; the note says why |
| `annidati` | `nested` | `hidden_edges` | edges between a parent and a child it contains |
| `comando` (`plan`) | `command`, value as it is | translating the command line | the value is a line of the prototype's CLI, quoted in `mermaid` too: translating it needs a parser of the CLI in the facade; the native plan writes the English one |
| `voce` (`init`) | `item`, values as they are | an enum of the items | the items carry prefixes and names of labels and skills (`etichetta:maturità:pronto`, `skill:regia`): data the table cannot translate. The native `init` (#456, #458) gives the prototype's values, from `formats/init_v1.toml` of `regia-core`: `gh`, `repo`, `project`, `status`, `progetto`, `etichetta:` and the prototype's name of the base label whatever language the tracker's labels are in (`etichetta:parcheggiato`), `skill:` and the skill's folder (`skill` when the home folder is not known), `manuale:` and the step by hand (`manuale:viste-del-project`) |
| `ambito`, `esito`, `azione` (`init`) | `scope`, `outcome`, `action` | `area`, `status`, `step` | `status` is the tracker's; `outcome` as the dossier's |
| `esito` (`init apply`), `esito_codice` | `exit_code` | `outcome`, `outcome_code` | in `apply` the key holds the exit code, an integer: the value stays as the prototype gives it (ADR 0001 §11), and the name says what it is |
| `da-scrivere`, `dopo-le-scritture` | `would_write`, `after_the_writes` | `to_write`, `pending` | a dry run's outcome, and a configuration that comes after the tracker's writes |
| `--a-secco` | `--dry-run` | `--simulate` | the name `project set` already has |
| `init ricava` | `init derive` | `init read`, `init config` | it derives the configuration from the tracker that exists |

### Limits of the tracker section

- **Free values in Italian.** Tracker labels (`maturità:pronto`, `progetto:<id>`), the prototype's sentences
  (`detail`, `first_push`, `reason`), `plan.command` and `mermaid`, `init`'s item names and gh calls, and the
  roles of signatures pass as they are: data, not contract (`conformita.md` §8.4).
- **`project new --repo`** creates a private repo and pushes the scaffold when the folder was not a repo
  (`first_push`): a case of it runs only on a folder that is a repo already, so nothing reaches a remote.

## State, dossier and budget

The commands of `regia.db` (locks, leases, cursors), of the dossier's repo and of the budget. All are in
the routing group `state`, which passes at #502 (F57), except `declare`, a write (#501, F56).

### `lock`: the project lock

One orchestrator at a time on a project.

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `lock acquire <project>` | `lock prendi` | `--holder`, `--ttl` (seconds) | 0; 1 a wrong argument; 3 busy |
| `lock renew <project>` | `lock rinnova` | `--holder`, `--ttl` | 0; 1 a wrong argument; 3 someone else's or absent |
| `lock release <project>` | `lock rilascia` | `--holder` | 0 (also when absent: `free`); 1 a wrong argument; 3 someone else's |
| `lock status <project>` | `lock stato` | | 0 whatever the lock; 1 a wrong argument |

**Outcome** (`acquire`, `renew`, `release`; `step renew` too): `ok`, `status`, `reason` (`motivo`), `current`
(`attuale`, the lock as it is, on a refusal), `project`, `holder` (`proprietario`), `taken_at` (`preso`), `ttl_s`,
`expires_at` (`scade`), `replaced` (`al_posto_di`, the expired holder taken over), `stolen_at` (`rubato_il`),
`renewed_at` (`rinnovato`), `expired` (`scaduto`), `expires_in_s` (`scade_tra_s`). Natively, the `reason` of a refusal
is `lock of <holder>, valid until <instant>` (busy), `lock of <holder>, not yours` (foreign), `no lock` (absent), or
`lock contended, try again`; a row that is not a lock is refused as `foreign` with neither `reason` nor `current`.

**Status** (`lock status`): `project`, `busy` (`occupato`, a lock that has not expired), `status`, and the view
of the lock when there is one, with the keys of the outcome.

**States** (`status`, one enum for locks and leases): `taken` (`preso`), `renewed` (`rinnovato`), `stolen`
(`rubato`), `busy` (`occupato`), `released` (`rilasciato`), `foreign` (`altrui`), `absent` (`assente`), `free`
(`libero`), `expired` (`scaduto`), `unreadable` (`illeggibile`), `heartbeat` (`battito`).

### `lease`: the lease of a task In progress

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `lease acquire <task>` | `lease prendi` | `--project`, `--holder`, `--ttl` | 0; 1 a wrong argument, a ttl that does not read; 3 busy |
| `lease heartbeat <task>` | `lease battito` | `--holder`, `--ttl` (default: the ttl it was taken with) | 0; 1 a wrong argument; 3 someone else's or absent |
| `lease release <task>` | `lease rilascia` | `--holder` | 0; 1 a wrong argument; 3 someone else's |
| `lease list` | `lease list` | `--expired` (`--scadute`) | 0; 1 a wrong argument |

**Outcome**: the lock's keys, plus `task` and `heartbeat_at` (`battito`); natively the lock's reasons, with `lease`
for `lock`. **List**: the views, each with `expired` and `expires_in_s`; a row that is not a JSON object lists with
`unreadable: true`. Its text, natively: `#<task> project=<id> holder=<holder>`, then `expires_in_s=<n>` or `expired`;
`#<task> unreadable expired` for a row that does not read; `(nothing)` for none.

### `step`: an orchestrator's step

The prototype's `passo`. A step opens with the project's lock and closes by writing the `events` cursor,
which tells the precheck what is new.

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `step start` | `passo inizio` | `--project`, `--holder` (default: the session id; at `start` only, a generated one), `--ttl` (default 1800) | 0; **3 when another orchestrator holds the lock** |
| `step renew` | `passo rinnova` | `--project`, `--holder`, `--ttl` | 0; 1 a wrong argument; 3 |
| `step finish` | `passo fine` | `--project`, `--holder`, `--file` (repeatable), `--folder` (`--cartella`), `--no-push`, `--reports-processed` (`--report-elaborati`, zero or more names) | 0, also when the checks or the dossier failed; 3 someone else's lock; 1 no step open |

**`step start`**: `ok`, `project`, `status`, `holder`, `holder_generated` (`proprietario_generato`), `t` (when
the step began to observe), `resumed` (`ripreso`, the open step of the same holder goes on), `expires_at`,
`expires_in_s`, `cursor` (`cursore`, the `events` cursor). A refusal has `ok`, `status`, `reason`, `current`. Natively
its reason is the lock's, or, for a lock that expired between its taking and the step's opening, `lock of <holder>,
not yours: it expired before the step's cursor was written` (`foreign`) or `no lock: it expired before the step's
cursor was written` (`absent`), with no `current`.

**`step finish`**: `ok`, `project`, `holder`, `cursor`, `lock` (the state of the release), `checks`
(`controlli`), `dossier` (the [dossier outcome](#checkpoint)). A refusal has `ok`, `status`, `reason`,
`current`. `--no-push` leaves out the checks and the dossier. A relative `--folder` is the caller's, as for
`checkpoint` (#908). Natively, with your lock and no step open it is an error, exit 1, before the cursor and the
release: ``no step of <holder> is open for '<project>' (the lock is yours, but not taken with `step start`): cursor
not written, lock not released``.

**The `events` cursor**: `v`, `t`, `own` (`propri`: what the step wrote or processed itself), with `comments`
(`commenti`, the ids of the comments it wrote) and **`reports`** (`report`, new with #406: the reports passed
to `--reports-processed` that exist, with their dates; the names are data). A name that does not exist is a
warning on stderr and is not stored; the exit code does not change.

**Checks of the step**: `total` (`totale`), `per_check`, `findings`, `warnings`, as [`check`](#check), or
`unavailable` (`non_disponibile`) with the reason.

### `checkpoint`

Commits and pushes the named files of the dossier, with no lock: `.regia/stato.md`, `.regia/decisioni.md`,
`.regia/journal`, and each `--file`. Never a force push, never another branch.

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `checkpoint` | `checkpoint` | `--project`, `--file` (repeatable), `--folder` | 0; 1 only when it could not even try |

**Outcome**: `ok`, `project`, `dossier` with `outcome` (`esito`), `folder` (`cartella`), `branch`, `sha`, `files`
(`file`), `reason` (`motivo`), `ahead` (`avanti`). **Outcomes**: `pushed` (`pushato`), `local_commit`
(`commit_locale`, the push did not go), `nothing` (`niente`), `no_remote` (`nessun_remoto`), `unavailable`
(`non_disponibile`). A relative `--folder` is the caller's: the facade starts the prototype in the caller's folder for
it, and `folder` holds it as it was written. Each `--file` stays relative to the dossier's folder (#908). Natively,
`reason` is the binary's sentence, the same in `step finish`'s `dossier`, such as `no remote configured`, `the branch
<branch> has no upstream`, `push: <git's last line>`, `fetch failed: …`, `fast-forward failed: …`, `retried: <n>
commits already made` (`1 commit` for one), `git: <git's last line>`, `the project's folder was not read: <why>`. More
than one are joined by `; `.

### `declare`

The prototype's `dichiara`: which project, and task, this session works on. Local only.

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `declare` | `dichiara` | `--project`, `--task`, `--role` | 0; 1 with no session id |

**Output**: `ok`, `session` (`sessione`), `project`, `task`, `ts`. The role passes as it is: the activity log
stores it, and the moviola reads the log in the prototype's words (`conformita.md` §8.4). The line is the activity
log's ([Conventions](#conventions)), with `comando` `dichiara`. Natively, `declaration not recorded: <why>` exits 1
when there is no line: `no session id in the environment (CLAUDE_CODE_SESSION_ID, ORCA_AGENT_SESSION_ID,
CODEX_THREAD_ID)`, `invalid project id "<id>": lowercase letters, digits and hyphens`, or a log that cannot be
written. A `--task` that `int()` does not read: `argument --task: invalid int value: '<task>'`, 1. The text is the
catalog's: `declared: <project>`, ` #<task>` with a task, then ` (session <id>)`.

### `check`

The prototype's `controlla`: the commitments left outside the tracker, read only.

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `check` | `controlla` | `--project`, `--against-disk` (`--contro-il-disco`) | 0, findings included; 1 an unknown project |

**Output**: `findings` (`voci`), `per_check` (`per_controllo`, the count of each check, keyed by check id),
`warnings` (`avvisi`). **A finding**: `check` (`controllo`), `project`, `where` (`dove`), `text` (`testo`),
`why` (`perche`), `url`. **Check ids**: `state-without-issue`, `state-lines-removed`,
`open-questions-without-issue`, `remaining-unreconciled`, `comment-after-close`, `decision-without-flag`,
`inbox-stale`, `approved-never-started`, `in-progress-stalled`, `project-field`, `absolute-path`, `report-fields`,
`credential-in-evidence`, `harness-missing`, `harness-claude-md`, `harness-path`, `harness-stale`,
`decisions-over-cap`, `dispatch-out-of-scope`, in this order, the order of the findings. The native `check`, `step
finish` and brief run all of them (#894).

**The six of #894**, only warnings, with the prototype's sentences:
- `report-fields` (`report-campi`): a field the worker's report must have is missing or has a value not allowed, in
  the reports whose name is dated from 2026-11-26, its front matter read as the prototype reads it.
- `credential-in-evidence` (`credenziale-in-prove`): a file under `.regia/prove/` new or changed since the last push
  (local git only, within 30 s a call) that looks like a credential, by its name or by a scheme in its first MB. The
  finding gives the path and the kind of scheme, never the value. A folder that is no repo, or a git that does not
  list the files, skips the check with the prototype's warning.
- `harness-missing` (`harness-mancante`): `AGENTS.md` is missing in the dossier or in a product's clone.
- `harness-claude-md`: the dossier's `CLAUDE.md` is missing or is not the line `@AGENTS.md` alone.
- `harness-path` (`harness-percorso`): a relative path cited between backticks in an `AGENTS.md` does not exist; a
  bare file name exists too in a folder under it, `.git`, `node_modules` and `__pycache__` aside.
- `harness-stale` (`harness-stantio`): an entry of the decisions that changes a rule of a product is later, by its
  day, than the last commit of the product's `AGENTS.md` (local git, the day in Rome).

A product's clone is where the dossiers' warnings look for it: the dossier's sibling folder with the repo's name, or
the site the registry's `sedi` gives; the checks ask only that the folder be there. A clone that is not there, or a
site that does not say, is the warning `<project>: harness di <repo> non controllato (<why>)`, not a finding, as the
prototype's. `step finish` given a folder has no registry, so it checks the dossier's harness files and no product's.

**Native (#448).** The binary answers `check` itself where the routing says so, with the same keys; the findings'
`text` and `why` and the `warnings` are the prototype's sentences, as through the facade. Two checks came later, and
their ids were ratified on 23 December 2026: `absolute-path` (`percorso-assoluto`: an absolute path of the machine in
`stato.md`, a report or the decisions) and `decisions-over-cap` (`decisioni-oltre-tetto`: `decisioni.md` past its
cap). The thresholds are the prototype's `policies/controlli.yaml` while a dossier is there,
else the `[checks]` section of the user's `thresholds.toml` over the product's defaults (ADR 0003, #902; the file is
described under `policy`); a file that does not read gives the defaults and says why on stderr. The section's keys,
each a whole number of at least 1: `inbox_days`, `approved_days`, `in_progress_stalled_days`,
`comment_window_days`, `brief_max_findings`, `decisions_cap_chars`. A user's file that does not read, its `[budget]`
section included, gives all the defaults, and the reason is `thresholds.toml does not read (…): the defaults apply`.
`step finish` runs the same checks, the state file of HEAD against the disk, and its `checks` are no longer
`unavailable` for want of a port.

**`dispatch-out-of-scope`** (`dispatch-fuori-perimetro`, native): a Dispatch of Orca still `in_progress` for more
than 7 days, not as many, whose task's title has no `regia #N`, so no step looks at it. Its findings go to the
project `regia` alone, last, the oldest first: `where` is `orca`, `text` the title (`(senza titolo)` when it is
empty), `why` the prototype's sentence with the age in whole days. `check` reads Orca once, and only when that project
is checked: `worker-list` to the end, `task-list` for the runs of the Dispatches in progress, `worker-show --full` for
the candidates only, within 25 s in all, read only. When Orca does not answer, or the time runs out, the check is
skipped with the prototype's warning, `dispatch-fuori-perimetro: Orca non letta (…), controllo saltato`, never an
error. The brief runs it too; `step finish` does not, as it must not depend on Orca. The threshold, the project and
the sentences are data of `formats/checks_v1.toml`.

### `path`

The prototype's `percorso` (#530 of the dossier): where a reference of the dossier is, for an agent that must not
join paths by hand. Read only. Its names were ratified on 23 December 2026.

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `path <reference>` | `percorso` | `--project` (the dossier of its registry; without it the working folder, if it has `.regia/`) | 0; 2 with no `--project` outside a dossier; 1 an unknown project |

**Output**: `reference` (`riferimento`), `kind` (`tipo`), `path` (`percorso`, on this machine, or null), `exists`
(`esiste`), `is_folder` (`cartella`: whether what exists is a folder; not `folder`, which names a project's folder
elsewhere), `reason` (`motivo`, the prototype's sentence, or the name of the form of a reference that is no path).
**Kinds** (`reference_kind`): `relative` (`relativo`), `data` (`dati`), `absolute` (`assoluto`), `outside`
(`fuori`), `not_a_path` (`non-percorso`, as #593 names it).

### `budget`

What is left of Claude's and Codex's windows, read only.

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `budget` | `budget` | `--cache`, `--min-interval` (`--min-intervallo`, seconds, default 300), `--account` | 0, also with an unknown value or the probes off; 1 an error, and `--account` with no prototype; 2 a wrong argument |

**Output**: `generated` (`generato`), `provider` (keyed by provider), `cache` (with `--cache`). **A provider**:
`provider`, `status`, `plan` (`piano`), `windows` (`finestre`, keyed by window), `reason`, `token`, and from the
cache `age_s` (`eta_s`), `from_cache` (`da_cache`), `update_failed` (`aggiornamento_fallito`). **A window**:
`status`, `used_pct`, `remaining_pct`, `reset`, `reset_in_s` (`reset_tra_s`), `open` (`aperta`), `reason`.
**Codex's token**: `status`, `expires_at`, `expires_in_s`, `reason`, `http_status` (`codice_http`). **The
cache**: `from_cache`, `min_interval_s`, `attempt_age_s` (`eta_tentativo_s`), `note` (`nota`). **Claude's accounts**
(#908, provisional names): `accounts` (`account`), one per account read, with `organization`, `plan`, `origin`
(`origine`, data), `status` (`ok`, `unknown`, `not_in_use`: `non_in_uso`), `extra_usage_local` (`uso_extra_locale`),
`extra_usage` (`uso_extra`), `windows` and `reason`; `worst` and `worst_7d` (`peggiore`, `peggiore_7d`: the account
each window comes from, with `organization`, `plan`, `origin`); and `note` (`nota`), on the accounts left out of the
worst. **States**: `ok`,
`unknown` (`sconosciuto`); of the token `valid`, `expiring` (`in_scadenza`), `expired`, `unknown`, `refused`
(`rifiutato`).

**`--account`** prints only the account of this session, with no network and no token: `plan` (`piano`) and
`organization` (`organizzazione`, shortened), each null when it cannot be read, and then `reason` (`motivo`). The
binary's own `budget` parses its arguments first and passes it to the prototype (#908); it is not ported, so without
the prototype, or with `REGIA_ENGINE=rust`, the binary says that it is not ported and gives no reading.

**Native, and only with consent (#463).** The binary answers `budget` itself where the routing says so
(`REGIA_ENGINE=rust`, or no prototype), with the same keys. The probes run only if the user said yes at setup:
`probes = "granted"` in `agents.toml`. Without an answer, or with `probes = "refused"`, every provider has the
**new state `probe_off`**, with a `reason`, no `windows` and no `plan`; nothing is read, the cache neither, so
`--cache` adds no `cache` key. Exit 0, as for `unknown`. `probe_off` and the `probes` key were proposals for #223,
ratified on 14/11 with the rest. Since #898 the native reading has Claude's accounts as the prototype's (#804): the
default folder in the home, `CLAUDE_CONFIG_DIR` when set, and the launch surface's profiles with credentials, one
organization once, each window the worst account's, with `accounts`, `worst`, `worst_7d` and `note`; with
`REGIA_CLAUDE_CREDENTIALS` (the tests) the other folders come only from `REGIA_CLAUDE_CARTELLE`. The cache keeps them
whoever wrote it, and the text prints a line per account and the worst's, from a live reading or with `--cache`.
Where the native output differs from the prototype's: the `reason` and `note` sentences are in English; Codex's
credentials follow `CODEX_HOME` when `REGIA_CODEX_AUTH` is not set; on macOS Claude reads `unknown` without
reading its credentials; and with `CLAUDE_CONFIG_DIR` the main account is another one, as follows.

**Claude's main account (#927).** It is the one that must read: without credentials, or with its token expired and no
other folder of the same organization to read it, Claude is `unknown`; the token wake-up compares that token's expiry;
and the cache tolerates that account's failure alone. For the binary it is the one the sessions it starts sign in with:
the folder of `CLAUDE_CONFIG_DIR` when that names another folder than the home's `.claude`, which is then an account like
the profiles (skipped with no credentials, `not_in_use` with an expired token, `unknown` when it is in use and does not
read). For the prototype it is always the home's. The order of `accounts` and the values of `origin` are the same on both
sides, but for the organization of the variable's folder when another folder has it too: the binary sends the variable's
token first and gives that account the variable's `origin`, also when another folder's token reads it. With the variable
in the old reading or in the new one, the cache serves the old one only if it had read the accounts in use now.
Without the variable, or when it names the home's folder itself, the two read the same.

### `policy`

The budget policy: the thresholds of the automatic work, the caps of Proposals and this machine's local override.
Native only: the prototype has it in a script of its own, which the facade does not start, so the table has no line
for it.

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `policy show` | `politica_budget.py politica` | | 0; 1 an error; 2 a wrong argument |
| `policy set <key=value>…` | `politica_budget.py imposta` | `--until`, `--note` | 0; 1 an error; 2 an override it does not write, or a wrong argument |
| `policy reset` | `politica_budget.py azzera` | | 0, also with no override; 1 an error; 2 a wrong argument |
| `policy proposals` | `politica_budget.py proposte` | `--project` (required) | 0, also when the history of the last 7 days does not read (a warning on stderr); 1 another error of the tracker, or of its configuration; 2 an unknown project, or a wrong argument |

The policy comes from the dossier's policy file while there is a dossier (`REGIA_HOME`), else from the user's file
over the product's defaults, and the local override from the state folder, where the prototype's precheck reads it
too. The clock is `REGIA_NOW`'s. `--json` is for `show` and `proposals`; `set` and `reset` print the policy in use as
text.

**The user's file** (ADR 0003, #902) is `thresholds.toml` in the configuration folder, beside `agents.toml`, which
`REGIA_CONFIG_DIR` moves. The user writes it by hand; no command writes it. Its `[budget]` section takes
`automatic_max_pct` and `backfill_max_pct` (above 0, at most 100, a whole number or a decimal), `open_per_project`
and `new_per_week` (whole numbers, at least 1) and `drain` (`true` or `false`); its `[checks]` section is the checks'
(see `check`). A key it leaves out keeps the default. The layers, from the bottom: the defaults; the dossier's file
while the prototype is here, which replaces them whole, or else the user's file, key by key; the override, until it
expires. While the prototype is here the user's file is not applied. The file is refused whole, and the defaults
apply in full, when it is not UTF-8 or not TOML, has an unknown section or key, a value of the wrong type or
out of range, a backfill above the automatic threshold (its values over the defaults: `automatic_max_pct = 40`
alone is refused, the default backfill being 50), or when the system does not let it be read; then `reason` says why,
naming no folder. No command stops for it, and an absent file changes no output.

**`policy show`**: `automatic_max_pct` (the automatic work starts below this share of Claude's 5-hour window),
`backfill_max_pct` (the same for the steps started only by new ideas in Inbox), `open_per_project` and
`new_per_week` (the caps of Proposals), the switches `proposal_caps`, `backfill` and `drain`, `source` (`file`,
`default`, `file+local`, `default+local`; `file` is the dossier's file, or the user's when it sets a value of the
budget), `reason` (why the policy file could not be used, or null), and with an override `local`: `status`
(`active`, `expired`, `unreadable`, `ignored`), `until`, `values`, `note`, `set_at`. With the user's file there, and
only then, two more keys: `user`, with `status` (`active`; `unreadable`; `ignored`, the prototype being here) and,
when active, the budget's `values` it sets; and, unless the prototype is here, `origins`, the layer each value of the
policy comes from (`default`, `user`, `local`). The text adds a line with the user's file and the values it sets, or
the line that says it is not applied; a file that does not read keeps the warning, with its path.

**`policy set`** takes `key=value` pairs with the keys of the JSON (`automatic_max_pct=80`, `backfill=off`) and
writes the override whole, over the values in use. `--until` takes `12h`, `3d`, a date `YYYY-MM-DD` (to the end of
that day, local time) or an ISO 8601 instant; without it the override keeps the expiry of the values in use. Values
that do not fit, alone or with the file, write nothing: one line on stderr, exit 2. **`policy reset`** removes the
override and says whether there was one. **`policy proposals`**, read only, for the orchestrator: `project`, `open`
(how many Proposals of the project are open), `open_cap`, `open_numbers`, `new_7_days`, `new_7_days_cap`,
`new_numbers`, `caps`, `room_left` (whether a new Proposal fits), `policy`.

### `compact-decisions`

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `compact-decisions` | `compatta-decisioni` | `--project` (`--progetto`), `--folder` (`--cartella`), `--dry-run` (`--prova`), `--list` (`--elenco`), `--date` (`--data`, YYYY-MM-DD) | 0; 1 the file does not get down to the cap; 2 no dossier |

When the dossier's `decisioni.md` is over 30,000 characters it moves the oldest entries, whole, to the archive of
the month of `--date` (default today, UTC), `.regia/decisioni-YYYY-MM.md`, until the file is at 15,000 or less, and
updates the line at its head that points to the archives. `--list` prints every entry moved, with its line in the
archive. It prints text only, which passes as it is: the prototype gives it no JSON. With neither `--project` nor
`--folder`, the dossier is the folder it is started in, and a relative `--folder`, which wins over `--project`, is
read from it: the facade always starts it in the caller's (#908).

### `lighten`

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `lighten <worktree>` | `alleggerisci` | `--external-target` (`--target-esterno`, repeatable), `--dry-run` (`--prova`) | 0; 1 a deletion failed; 2 not the root of a git worktree |

Deletes the regenerable builds of a worktree that was integrated and is kept: the folders with a valid
`CACHEDIR.TAG`, and each `--external-target` that has one; never a folder with tracked files, `.git` or a link.
The facade starts it in the caller's folder, so a relative worktree or target is the caller's. **Output**:
`worktree`, `dry_run` (`prova`), `folders` (`cartelle`), `total_bytes` (`totale_bytes`), `total_gb`
(`totale_gb`), `errors` (`errori`, the prototype's lines). **A folder**: `path` (`percorso`), `name` (`rel`: its
path relative to the worktree, or the external target's whole path), `external` (`esterno`), `outcome` (`esito`:
`to_delete` in a dry run, `deleted`, `kept`, `failed`; `da-cancellare`, `cancellata`, `lasciata`, `errore`),
`reason` (`motivo`), `bytes`, `gb`.

### `dailies start`

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `dailies start` | `giornalieri avvia` | `--force` (`--forza`) | 0 launched; 3 the previous chat has no closing file and `--force` is missing; 1 Orca is not there, the launch fell after its effect, or the scheduled operations have no chat entry `giornalieri` (nothing is written) |

Opens now the chat of the dailies in Orca, with the prompt, folder, model and adapter of the controller's
`giornalieri` operation. A write, in the routing group `writes`. **Output** with `--json`, one object: `ok`,
`outcome` (`esito`: `launched`, `held_by_previous`, `unavailable`, `launch_failed`; `lanciata`,
`precedente-aperta`, `non-disponibile`, `errore-lancio`), and by outcome `surface` (`adapter`), `session`
(`sessione`), `day` (`giorno`); `launched_at` (`lanciata_t`, when the previous chat was launched), `closing_file`
(`chiusura`, the file it does not have yet); `reason` (`motivo`). `launched`, `launch_failed`, `launched_at` and
`closing_file` are provisional. The binary implements it natively, with the function the app's button calls: the
same rule of one chat waiting, the same cursor `avvia-giornalieri`, the same exit codes, and the chat only in the
agents' app, never in a session with nobody in front of it. Where the group `writes` routes to the prototype, the
prototype answers.

### `workers`

The workers of the agents' app (Orca) on the tasks given, read only: when each dispatch in progress last wrote,
whether it waits for a person, whether it is blocked, and whether its session stopped it. Native only, as `policy`.

| Command | Prototype | Arguments | Exit |
|---|---|---|---|
| `workers --task <n>…` | `worker_orca.py` | `--task` (one or more numbers, required), `--dispatch` | 0, also for a task with no worker; 1 the agents' app does not answer; 2 a wrong argument |

**Output** with `--json`: `silence_minutes` and `block_minutes` (the two thresholds), and `tasks`, one per number
asked: `task`, `worker` (`read`, `none`, `unreadable`), `in_progress` (how many dispatches), and from the dispatch that
wrote last `minutes`, `waiting`, `silent`, `blocked` (`open-call`, `waiting-for-person`, or null) and `cause`
(`session-limit`, `billing`, or null); then `dispatches`, one per dispatch: `n`, `readable`, `minutes`, `waiting`,
`activity`, `silent`, `blocked`, `cause`. `--dispatch` adds to each `dispatch_id` and `run_id`, the ids that the app's
`worker-stop --dispatch` and `worker-show` ask for; without it the output holds no id of the app.

## Names with no Python equivalent

Commands the product adds, which `conformita.md` §8.1 does not name. They have no line in the facade table:
the table is for what the prototype answers.

### `controller run`

The controller as a command of the binary (F27, #469), in place of `python tools/controller.py`.

| Name | Prototype | Meaning |
|---|---|---|
| `controller run` | `controller.py` | runs the rounds, every `--interval` seconds |
| `--once` | `--una-volta` | one round, then exits |
| `--shadow` | none | the round decides and writes its trace beside the Python controller, and launches nothing: the shadow run of #436 as a mode of the product |
| `--rounds <n>` | `--giri` | exits after n rounds; 0 for ever |
| `--interval <s>` | `--intervallo` | seconds between two rounds, default 900 |
| `--launcher <auto\|cli\|orca\|fake>` | `--lancio` (`finto`) | how a step starts |
| `--project <id>` | `--progetto` | only this project, repeatable |
| `--model`, `--effort` | `--modello`, `--effort` | the model of a step, default the `replanning` role of the agents' settings |
| `--max-steps <n>` | `--max-passi` | steps launched per round |
| `--step-limit-s <s>` | `--tetto-passo-s` | past this a step no longer counts as alive |
| `--precheck-timeout <s>` | `--precheck-timeout` | |
| `--no-resume` | `--no-ripresa` | does not look at the sessions stopped by the usage limit |
| `--no-wake` | `--no-sveglia` | |
| `--opt-in <file>` | `--optin` | the sessions and folders allowed to resume |
| `--config <file>` | `--config` | the scheduled operations |
| `--only-project-of-resumed` | `--solo-progetto-su-da-riprendere` | |

Exit: 0; 1 an error; 3 another controller is active (a refusal, as in `regia`).

### `moviola export`

The history of a project as deterministic Markdown, read only: the prototype's `python -m tools.moviola esporta`.
The command and `--from`, `--to`, `--direction` and `--output` are ratified names; `--project`, `--registry` and
`--folder` are the names the map gives these options elsewhere (`moviola consolidate`, the registry's folder), and the
keys of the summary are provisional. Like `moviola consolidate`, it is a subcommand of the binary with no line in the
facade table. `moviola serve`, the viewer on localhost, is not ported: the app and its IPC commands
replace it (ADR 0001 §9).

`moviola export --project <id> [--registry <file>] [--folder <dir>] [--from <date>] [--to <date>] [--direction <id>] [--output <file>]`

| Name | Prototype | Meaning |
|---|---|---|
| `moviola export` | `esporta` | the command |
| `--project <id>` | `--progetto` | the project, the document's title |
| `--registry <file>` | `--registro` | the projects' JSON in place of the tracker's registry, as for `moviola consolidate` |
| `--folder <dir>` | `--cartella` | the project's folder, in place of the registry |
| `--from <date>` | `--dal` | only the milestones from this date (`YYYY-MM-DD`) or ISO 8601 instant |
| `--to <date>` | `--al` | only the milestones up to this date, the whole day included, or instant |
| `--direction <id>` | `--direzione` | only the milestones of this direction, the main one (`principale`) included |
| `--output <file>` | `--uscita` | the file to write the document in, its folders made; stdout by default |

The document goes to stdout as it is, with `\n` line ends on every system, and two exports of the same store are
the same bytes: no clock, no model, no random value. Its words are the catalog's, in the language the binary speaks:
in Italian they are the prototype's, byte for byte; in English the same lines in English. Labels `M01`, `M02`… number
the whole story whatever the filters. References are relative to the dossier and resolved on this machine: what is
not here is said so, and a reference that is not a path says which form it is (a link, a command, a location on a
machine, a placeholder). With `--output` the document goes to the file and stdout has its summary in JSON, with keys
that are provisional names:

| Key | Prototype | Meaning |
|---|---|---|
| `output` | `uscita` | the file, as given |
| `sha256` | `sha256` | the SHA-256 of the document's bytes, in hex |
| `milestones` | `milestone` | the milestones in it, the lines that start `#### ` |
| `bytes` | `byte` | its size in UTF-8 |

Exit: 0 done; 1 an error, the catalog's sentence on stderr (no milestone and no direction in the store, an unknown
direction, a date that does not read, a folder that is not there, an unknown project, a registry that does not
read); 2 a wrong argument, the parser's. The cases, and what differs from the prototype, are in
`fixtures/moviola-export/CASES.md`.

### `moviola consolidate`

**Decided**, not proposed: the owner chose these names on #491 (Decision A, 16/12 of the dossier). The prototype's
`python -m tools.moviola consolida`: it writes a project's aggregates by task, `.regia/moviola/aggregati.jsonl` of its
dossier, from the raw activity store and the reports, then applies the store's retention. Like `moviola export`, it
is a subcommand of the binary with no line in the facade table, which starts only the prototype's `tools/regia.py`.

`moviola consolidate --project <id> [--registry <file>]`

| Name | Prototype | Meaning |
|---|---|---|
| `moviola consolidate` | `consolida` | the command |
| `--project <id>` | `--progetto` | the project, by its id in the registry |
| `--registry <file>` | `--registro` | the projects' JSON, a list of entries with the prototype's keys `id` and `cartella`, in place of the tracker's registry; without it `MOVIOLA_PROGETTI`, then the tracker |

The JSON is printed always, with no `--json`:

| Key | Prototype | Meaning |
|---|---|---|
| `project` | `progetto` | the project |
| `aggregates` | `aggregati` | the rows of the aggregates' file, one per task, those kept from earlier runs included |
| `recomputed` | `ricalcolati` | the tasks whose row was computed again from the raw store |
| `deferred_in_progress` | `rinviati_in_corso` | the tasks left for a later run: a dispatch of theirs is still in progress |
| `report_only` | `solo_report` | the tasks whose row comes from their reports alone |
| `without_process_fields` | `senza_campi_di_processo` | the tasks with reports but no process fields in them, and no row |
| `file` | `file` | the aggregates' file |
| `pruning` | `potatura` | the store's retention: `removed` (`eliminati`), the records it deleted; `kept_unconsolidated` (`trattenuti_non_consolidati`), the expired ones it kept because no run consolidated them |

Exit: 0 done, also with no raw store, when the rows come from the reports alone and no store is made; 1 an error,
the catalog's sentence on stderr (an unknown project, a registry that does not read, a store folder inside the
temporary folder, which Storage Sense empties); 2 a wrong argument, the parser's. The files keep the prototype's
names (`attivita/AAAA-MM.jsonl`, `consolidati.json`, `aggregati.jsonl`) and so do the variables
(`MOVIOLA_ATTIVITA`, `MOVIOLA_PROGETTI`): Decision A keeps them. The cases, and what differs from the prototype, are
in `fixtures/moviola-consolidate/CASES.md`.

### `moviola due`, `moviola collect`, `moviola record` and `moviola commit`

**Ratified** on 23 December 2026, with the map of names. The prototype's `python -m tools.moviola due`, `raccogli` and `registra milestone|direzione|annulla`,
and the chronicler's commit of the moviola alone, which the prototype's chronicler makes by hand (phase 7 of
`skills/regia/references/cronista.md`). Subcommands of the binary with no line in the facade table, as
[`moviola consolidate`](#moviola-consolidate). Each prints its JSON always, with no `--json`.

| Name | Prototype | Meaning |
|---|---|---|
| `moviola due --project <id> [--registry <file>] [--manual] [--tracker <file>]` | `due --progetto … [--manuale]` | whether a snapshot is due, and why |
| `moviola collect --project <id> [--registry <file>] [--since <id or date>] [--tracker <file>]` | `raccogli --progetto … [--dal …]` | the facts since the last milestone, as pointers |
| `moviola record milestone --project <id> [--registry <file>] --file <file or -> [--ts <instant>]` | `registra milestone` | records a milestone and its notes, checked against the schema `/v0` |
| `moviola record direction --project <id> [--registry <file>] --file <file or ->` | `registra direzione` | records a direction, or changes its status and reason |
| `moviola record undo --project <id> [--registry <file>] <id>` | `registra annulla` | removes a milestone and the files it made |
| `moviola commit --project <id> [--registry <file>] [--message <text>]` | none: `git add`, `commit` and `push` by hand | commits and pushes the moviola's folder alone |
| `--tracker <file>` | `--tracker` | the issues' JSON in place of the tracker's, in the keys of `task list`; without it `MOVIOLA_TASKS`, then the tracker |
| `REGIA_NOW` | `--adesso` | the instant `due` and `collect` ask at, and a milestone's when `--ts` gives none: the product's clock, not an argument |

The answers, in the product's keys (the prototype's in brackets):

- `due`: `due` (`dovuto`), `reason` (`motivo`, the sentence in the catalog's language), `kind` (`tipo`):
  `manual`, `exception`, `end_of_phase`, `periodic` (`manuale`, `eccezione`, `fine-fase`, `periodico`), or `null`.
- `collect`: `schema` (the value stays `moviola.fatti/v0`), `project`, `since` (`dal`) with `from` (`da`:
  `last_milestone`, `milestone`, `date`, `start`), `value` (`valore`) and `ts`; `until` (`fino_a`), `last_milestone`
  (`ultima_milestone`); `issues` (`issue`) with `closed` and `changed` (`chiuse`, `cambiate`), each issue `number`,
  `url`, `status`, `updated`, `objective`, `parent` (`numero`, `url`, `stato`, `aggiornata`, `obiettivo`, `padre`);
  `reports` (`report`), each `path`, `task`, `kind`, `date`, `check_outcomes` (`percorso`, `task`, `tipo`, `data`,
  `controlli_esito`); `commits` (`commit`) with `list` (`elenco`) of `hash` and `ts`, and `truncated` (`troncati`);
  `decisions` (`decisioni`), each `file`, `line`, `date` (`riga`, `data`); `aggregates` (`aggregati`), the rows as
  written.
- `record milestone`: `id`, `ts`, `file`, `snapshot`, `process` (`processo`, in the format's keys),
  `opened_direction` (`direzione_aperta`).
- `record direction`: `id`, `outcome` (`esito`: `created`, `updated`; `creata`, `aggiornata`), `file`.
- `record undo`: `undone` (`annullata`), `removed` (`rimossi`), `directions_removed` (`direzioni_tolte`).
- `commit`: `checkpoint`'s: `ok`, `project`, `dossier` with the keys and outcomes of [`checkpoint`](#checkpoint).

The records `record` reads keep the prototype's keys: they are the moviola's format, which the files store as they
are. The variables stay the prototype's: `MOVIOLA_TASKS` (the issues' file), `MOVIOLA_ORE_STALLO` (the hours of a
stall, 24) and `MOVIOLA_TETTO_ROUND` (the cap of rounds, 3), with `MOVIOLA_PROGETTI` for the registry.

`moviola commit` takes `.regia/moviola/` alone, with `checkpoint`'s fetch, fast-forward, commit and push, and never
the named files of `checkpoint` (`stato.md`, `decisioni.md`, `journal/`), which a step of the orchestrator may be
writing at that moment: the reason the prototype's chronicler never runs `checkpoint`. A writer's lock and its
temporary files stay out. The message names the project and the last milestone unless `--message` gives one.

Exit: 0 done, `moviola commit` also when its outcome is not a commit, as `checkpoint`; 1 an error, the catalog's
sentence on stderr (an unknown project, a record that does not read, a refused record with its problems one a line,
a milestone not found, an undo refused); 2 a wrong argument, the parser's. The writers hold the moviola's write lock,
`.regia/moviola/.write.lock`, from their read to their write; a second one waits up to 30 seconds, then fails. The
cases, and what differs from the prototype, are in `fixtures/moviola-write/CASES.md`.

### `self-update`

Replaces this command line with the one of the newest release, once its signature verifies. The prototype has no
updater.

| Name | Prototype | Meaning |
|---|---|---|
| `self-update` | none | the command |
| `--check` | none | only says whether a newer version is there: nothing is downloaded |
| `--json` | none | the answer as JSON |

It reads the latest public release with no token and no `gh`, and checks the signature with the key the binary was
built with. A copy of the command line that came with the app is the app's to update: there the command stops with an
error. **Output** with `--json`, provisional names: `current` (this version), `available` (the newer version, or
null), `installed` (whether it replaced the command line).

Exit: 0, also when nothing is newer; 1 an error (no release for this system, a signature that does not verify, a
copy that came with the app, the network); 2 a wrong argument.

### `agents show` and `launch`

The names #460 (F19) chose to write its code, in its report: `.regia/report/2026-11-10-460-servizi-agenti.md`
of the dossier, section «Nomi nuovi». Provisional then, ratified on 14/11 (#223) with D3 A and D2 B. The table has
no line for them: `crates/regia-facade/table/agents.toml`, if it comes, is #460's.

- `agents show [--role <role>] [--writer <service>] [--json]`: who serves a role. `--writer` names the service that
  wrote the work under review (`claude`, `codex`), the principal without it. **Roles**: `default` (work of no other
  kind), `replanning`, `scouting_and_reading`, `synthesis_and_maps`, `writing`, `code`, `experiments_and_probes`,
  `chronicler`, `reconnaissance`, `idea_search`, `adversarial_review`, `second_implementation`. **Output**: `role`,
  `service`, `tier` (`light`, `standard`, `deep`), `model`, `effort`, `surface`, `deadline_minutes`, `clean_context`,
  `diversity` (`not_required`, `met`, `degraded`), `fallback` (`service`, `tier`, `model`, `effort`, `clean_context`),
  `note` (the product's note on the role, in English, or null). **Without `--role`**: `roles`, one such object
  per role in the order above, and `rules`, what holds for every role, in English; in text a line per role and per
  rule. `default`, `idea_search`, `note`, `roles`, `rules` and `--role` left out are **provisional** names: with them
  `agents show` gives everything the prototype's `policies/models.yaml` gives (its `default` entry, `cerca_idee`, the
  notes and the two rules).
- `launch --project <id> --folder <dir> --prompt-file <file> | --prompt <text> [--surface <surface>] [--service <service>] [--model <model>] [--effort <effort>] [--json]`:
  starts a session and returns once it is open, with one of the two prompts, never both. `--surface` is `cli`,
  `orca`, `auto` or `dry`, the settings' surface without it, else `cli`; `--service`, `--model` and `--effort` default
  to the principal and the service's own defaults. **Receipt**: `surface` (`cli`, `dry`; the prototype's `adapter`), `service`,
  `model`, `effort`, `session`, `transcript`, `transcript_exists`, `pid`, `log`, `started`, `prompt_file`,
  `resume`, `warnings`, and `request` on a dry run. A surface with an id of its own for the session adds
  `host_session` (D2 B: a neutral key, the surface's id stays only in `--surface` and `agents.toml`), `workspace`,
  `visible` and `marker`. The receipt is always JSON: `--json` is accepted and ignored (D3 A).

Exit: 0; 1 an error (settings that do not read, a launch that failed); 2 a wrong argument. The same for both.

## The ratified names

The names of `conformita.md` §8 marked ⚠ for the commands of the other sections. The proposal is what the table
holds, and the owner ratified it on 14/11 (#223).

| Prototype | Proposed | Left out | Why |
|---|---|---|---|
| `passo` | `step` | `turn`, `pass` | one replanning of the orchestrator; `turn` is a chat's turn, `pass` reads as a verb |
| `passo fine` | `step finish` | `step end`, `step close` | `finish` says it completes the step: cursor, release, dossier |
| `controlla` | `check` | `audit` | short, and `per_check`, `check` say what each finding came from; `audit` suggests a review by someone |
| `lease battito` | `lease heartbeat` | `lease beat`, `lease ping` | the usual name for a signal that keeps a lease alive |
| `--proprietario` | `--holder` | `--owner` | `owner` collides with the GitHub owner of the tracker and with the owner of the regia |
| `--cartella`, `cartella` | `--folder`, `folder` | `--dossier-dir`, `--path` | the project's folder, as the registry names it; `--path` says nothing of what it is, and `--dossier-dir` repeats the `dossier` of the outcome |
| `--ruolo` (`declare`), its values | `--role`, values as they are | translating the values through an enum (`orchestratore` → `orchestrator`, `titolare` → `owner`) | the activity log stores the role and the moviola reads the stored words: a translated value would change data written since #146 |
| `esito` | `outcome` | `result` | what happened to the dossier; `result` reads as the return of any call |
| `dossier` | `dossier` | `repo`, `project_repo` | the regia's word for a project's repo of state and decisions; `repo` would mix it with the repos of the products |
| `motivo` | `reason` | `cause`, `message` | always a sentence that says why |
| `rubato` | `stolen` | `taken_over` | a lock taken from an expired holder; `stolen` is what the prototype says |
| `altrui` | `foreign` | `not_yours`, `other` | someone else's: one word, as the other states |
| `al_posto_di` | `replaced` | `instead_of`, `previous_holder` | the expired holder replaced; a past participle like `stolen_at` |
| `propri` | `own` | `mine`, `self` | what the step wrote or processed itself |
| `--report-elaborati` | `--reports-processed` | `--processed`, `--reports-done` | the reports the step read and closed, by name |
| `report` (cursor) | `reports` | `processed` | a map of report names to dates |
| `occupato` (`lock status`) | `busy` | `held` | the same word as the refusal `busy`; `held` would be one more name for one state |
| `perche` | `why` | `reason` | `reason` is the cause of a refusal; `why` is the explanation of a finding |
| `resta-non-riconciliato` | `remaining-unreconciled` | `resta-unreconciled` | `resta` is a field of the report; the id says what it checks |
| `decisione-senza-flag` | `decision-without-flag` | `decision-unflagged` | parallel to the other ids |
| `--contro-il-disco` | `--against-disk` | `--on-disk` | the state of HEAD against the file on disk, as `step finish` does |
| `in_scadenza` | `expiring` | `expiring_soon` | the token expires within the threshold |
| `controller --una-volta` | `--once` | `--single` | the name the plan uses (F27) |
| `controller --giri` | `--rounds` | `--ticks`, `--cycles` | a round of the controller as its user sees it; `tick` is the engine's method (F25) |
| `controller --lancio finto` | `--launcher fake` | `--launcher dry` | `dry` is a surface of `launch` (#460) with another meaning: a request not sent |
| `moviola esporta` | `moviola export` | `moviola dump` | the history as a document |
| `moviola consolida` | `moviola consolidate`, **decided** (#491, Decision A) | `moviola aggregate`; `--folder <dir>` as in `moviola export` | the prototype word for word, as `esporta` → `export`, and the word of the moviola's contract; the prototype has no `--folder`, which comes when it is needed |

## Differences from the prototype

The product is checked against the prototype on recorded cases, and differs from it on purpose in the points below,
each accepted as revisable: changing one goes through the gate of the contract. A section above that states its own
differences keeps them: [`brief`](#brief) (the native brief), [`budget`](#budget), [`setup` and
`init`](#setup-and-init); so do the cases of the moviola's commands, in `fixtures/moviola-export/CASES.md`,
`fixtures/moviola-consolidate/CASES.md` and `fixtures/moviola-write/CASES.md`.

**Tracker reads and the plan.**

- **Status options the configuration does not bind.** Through the facade the prototype fails only on the statuses it
  prints. Natively `task list` and `plan` resolve the status of every issue, and an unknown option stops them with 1;
  `projects` and `task show` resolve only what they print, so an unknown option elsewhere does not stop the list. Why:
  an unknown option is an error (ADR 0001, section 5), and the graph reads every status.
- **`task show --since`.** The prototype's `fromisoformat` takes the compact forms and the week dates too. The product
  takes the extended ISO 8601 forms: a date, or a date and a time after `T` or a space, seconds and fraction optional,
  an offset `Z`, `±hh:mm` or `±hhmm`. Why: one reader of instants for the whole product, which no caller of the compact
  forms needs.
- **The number of `task show`.** The prototype's `int()` takes Unicode digits; the product refuses them with 1. Why:
  an issue number is ASCII digits everywhere else in the product.
- **`plan --root` and `--max-nodes` past a 64-bit integer.** The prototype takes them; the product exits with 1,
  `invalid int value`. With such a root the prototype exits with 1 too: the issue does not exist.
- **An external node with no project label.** In the tree the prototype writes `[None]`, the product `[?]`; in the
  diagram both write `?`. Why: the product has no `None`, and writes an unknown value as the diagram does.
- **`plan`'s warnings on stderr.** The prototype writes a line per cycle, per number and per pair; the product writes
  the catalog's words, one line per cycle, one for the dependencies read in part and one for the children waiting for
  their parent. Why: they are text for a person; the comparison counts whether they are there.

**The checks.**

- **A `CLAUDE.md` of a BOM alone**, or of a BOM and blank lines. The prototype's `harness_dossier` fails on the first
  of no lines (`IndexError`), and `controlla` with it. The product gives the `harness-claude-md` finding with the text
  `(vuoto)`, as for an empty file. Why: a check never stops the command (#894, decided by its orchestrator).
- **A junction on Windows**, on the way of the walk that looks for a bare file name cited by an `AGENTS.md`. The
  prototype's `os.walk` enters it; the product does not, as it enters no link.

**The controller.**

- **`--launcher fake` resumes nothing.** The prototype's `--lancio finto` resumes a suspended session for real. The
  product marks the attempt with no process: after two attempts the failed resumes count 2, and from the third round
  the session is among those to resume. Why: a fake launcher starts no process, a resume included.
  The same holds for the resume message to a session of the app: the product does not send it, while the prototype's
  `--lancio finto` sends it for real. The attempt is recorded all the same as `inviato`, with a null `messaggio` in
  place of the message's id. On the live folder that attempt stays in the registry: the controller sends no other
  message for that limit, and once ten minutes have passed a later round puts the session among those to resume by
  hand, with the reason that the resume message was sent and had no answer, though nothing was sent. To try a round
  without touching the live registry there is `--shadow`, which works on a copy (#769).
- **`--shadow` and the sessions allowed to resume.** Where the live controller would resume a session of the opt-in
  file, the shadow reads it as an agents' app that does not answer, and decides to wait for it. Why: the shadow has no
  chat host; it is the one known case where the shadow does not decide as the live controller does.
- **The errors of the scheduled operations' configuration**, in the round's line of `controller.log` (the key
  `operazioni_config`): English sentences in the product, Italian in the prototype. Why: the product's sentences come
  from its catalog.
- **Why the precheck failed.** When the precheck ends in error, the round's line in `controller.log` and
  `controller-stato.json` also have, under `precheck`, the key `errore`: the whole sentence, on as many lines as it
  has, up to 2,000 characters. The prototype writes that key only for a precheck that gave no usable answer. The line
  of `controller run` has the same sentence, on one line, after the decision. Why: the detail in the precheck's own
  line stays cut at 300 characters, as the format has it, and without the sentence a timeout and a refusal of the
  tracker read the same (#768).

**The app's moviola**, which reads the files the prototype's viewer reads.

- **Closed lists and types.** A direction's kind, health or status outside its closed list, or a value of the wrong
  type (a task number as a string), makes the file unreadable, with the file and the line; the prototype passes them to
  its viewer as they are. Why: the moviola's writers refuse them already, so such a file was written by hand.
- **Keys the contract does not name** do not reach the view; the prototype passes every key.
- **Text.** Titles and texts are normalized, and a title is one line of 200 characters at most; ids stay as written.
  The prototype passes them as they are.
- **Links.** A link on the way to the moviola's files is refused; the prototype follows it. Why: a link could lead the
  app outside the dossier.
- **The registry of projects** comes from the tracker, through `gh`; the prototype's viewer reads a file or a folder,
  with no network.
- **`project_url`.** One that is not a string is null; the prototype passes it as it is.
- **The time range** is new: the prototype's view has none. With a range, a milestone whose `ts` does not read is an
  error.

## Known limits

- **A legacy `events` cursor.** The prototype still reads an `events` cursor written as a bare ISO string, the
  form before #406. The table expects an object, so `step start --json` on such a cursor would exit 1 after the
  lock is taken. No writer of today writes the string form; the fixtures do not hold one.
- **The fixtures' instant.** Every case is recorded and checked at `2026-01-10T09:00:00Z` with local time UTC:
  the prototype through `crates/regia-conformance/oracle/fixed_now.py`, the product through `REGIA_NOW`
  ([Variables](#variables)).

# The cases of `due`, `collect` and `record` (#492)

`oracle.json` holds 34 cases, recorded on the prototype by `crates/regia-conformance/oracle/moviola_write_oracle.py`
and replayed on the product, step by step, by `crates/regia-conformance/tests/moviola_write.rs`: one test each,
named as the case with `_` for `-`, and every case once more through the product's command line,
`through_the_command::<case>`. Every step must give the prototype's result, fail where the prototype raised, and leave
the same bytes in every file of the case but git's own. The case's dossier is a git repository made with the same
commands on both sides, so its commits have the same hashes (`head` of the recording). The data is synthetic: the
project is `prova`, the issues, reports, decisions and commits are invented, and the clock is fixed at
`2026-10-20T12:00:00Z`.

The prototype's tests are named as in the dossier: `tools/tests/test_moviola_cli.py`. Each case keeps the name of its
test in `from`.

## The prototype's tests

| Prototype's test | Case |
|---|---|
| `TestDue.test_primo_snapshot_periodico_con_delta` | `due-first-snapshot-periodic-with-changes` |
| `TestDue.test_senza_delta_non_e_dovuto` | `due-no-change-is-not-due` |
| `TestDue.test_tetto_giornaliero_e_giorno_dopo` | `due-daily-cap-and-the-next-day` |
| `TestDue.test_eccezione_supera_il_tetto` | `due-an-exception-passes-the-cap` |
| `TestDue.test_report_failed_e_eccezione_ma_una_volta_citato_non_ritorna` | `due-a-failed-report-once-cited-does-not-return` |
| `TestDue.test_stallo_una_sola_volta` | `due-a-stall-once` |
| `TestDue.test_tetto_di_round_dagli_aggregati` | `due-the-cap-of-rounds-from-the-aggregates` |
| `TestDue.test_fine_fase_quando_si_chiude_un_padre` | `due-end-of-phase-when-a-parent-closes` |
| `TestDue.test_manuale_non_si_ferma_al_tetto` | `due-manual-does-not-stop-at-the-cap` |
| `TestDue.test_da_riga_di_comando` | `cli-due-from-the-command-line`: `--adesso` becomes `REGIA_NOW` |
| `TestRaccogli.test_puntatori_dall_ultima_milestone` | `collect-pointers-since-the-last-milestone` |
| `TestRaccogli.test_dal_una_data_e_senza_milestone` | `collect-since-a-date-and-without-a-milestone` |
| `TestRaccogli.test_una_decisione_spostata_nell_archivio_si_raccoglie_per_il_suo_giorno` | `collect-a-decision-moved-to-the-archive` |
| `TestRaccogli.test_dal_non_valido` | `cli-collect-since-not-valid`: exit 1 and the prototype's sentence, word for word |
| `TestRaccogli.test_da_riga_di_comando` | `cli-collect-from-the-command-line` |
| `TestRegistra.test_scrive_milestone_sidecar_e_processo` | `record-writes-milestone-sidecar-and-process` |
| `TestRegistra.test_processo_nullo_se_gli_aggregati_non_ci_sono` | `record-process-null-without-aggregates` |
| `TestRegistra.test_rifiuta_i_campi_numerici_del_cronista` | `record-refuses-numeric-fields` |
| `TestRegistra.test_rifiuta_url_nel_testo` | `record-refuses-urls-in-text` |
| `TestRegistra.test_in_breve_facoltativo_si_registra_nel_sidecar` | `record-in-brief-optional-in-the-sidecar` |
| `TestRegistra.test_senza_in_breve_il_sidecar_non_lo_ha` | `record-without-in-brief-the-sidecar-has-none` |
| `TestRegistra.test_in_breve_di_tipo_sbagliato_si_rifiuta` | `record-in-brief-of-the-wrong-type` |
| `TestRegistra.test_rifiuta_schema_non_rispettato` | `record-refuses-what-the-schema-does-not-allow`: an unknown field at every level of `/v0` (#430) |
| `TestRegistra.test_rifiuta_riferimenti_inesistenti` | `record-refuses-missing-references` |
| `TestRegistra.test_genitori_obbligatori_dopo_la_prima` | `record-parents-required-after-the-first` |
| `TestRegistra.test_da_riga_di_comando_messaggio_chiaro_e_exit_1` | `cli-record-a-clear-message-and-exit-1`: the problems one a line, and a record that is not JSON; the JSON parser's own words match as far as `same_up_to` |
| `TestRegistra.test_apre_direzione_e_registra_direzione` | `record-opens-a-direction-and-records-a-direction` |
| `TestRegistra.test_annulla_toglie_tutto_e_rifiuta_i_genitori` | `undo-removes-everything-and-refuses-parents` |

The 10 cases of `due` are those of `TestDue`, the 5 of `collect` those of `TestRaccogli`, the 13 of `record` and
`undo` those of `TestRegistra`.

## The cases of this port

| Case | What it tries |
|---|---|
| `own-a-direction-created-then-its-opener-undone` | a direction recorded by hand on the first milestone (`aperta_da`) and a milestone in it, undone alone; a milestone that opens a direction, which `undo` refuses while another milestone is in that direction and removes, with the direction, once it is alone; last the first milestone, whose undo takes away the direction recorded on it and the files left empty |
| `cli-own-errors-of-the-writers` | through the command line: a `--ts` that is not an instant, a record file that is not there, an id that is not in the moviola, a milestone with a direction recorded on it by hand and its undo, which takes both away, an unknown project |
| `cli-own-due-caps-from-the-environment` | the stall's hours and the cap of rounds from `MOVIOLA_ORE_STALLO` and `MOVIOLA_TETTO_ROUND`, and an issues file that is not there |
| `cli-own-due-from-the-tracker` | `due` with the issues read from the tracker, before any milestone and after one: the count of the changed issues, the closed ones among them |
| `cli-own-collect-from-the-tracker` | `collect` with the issues read from the tracker, from the start and since an instant: number, URL, status, last update, Objective and parent of each |
| `cli-own-a-tracker-that-does-not-answer` | `due` and `collect` when `gh` fails: exit 1, nothing on stdout, and the reason `gh` gave |

## The issues read from the tracker (#826)

Without `--tracker` and `MOVIOLA_TASKS`, `collect` and `due` read the issues from the tracker by themselves (`due` by
hand, with `--manual`, needs no issue and reads none). The last three cases above give their commands no issues' list.
Instead, a command step names in `gh` the file of this folder that the harness's fake `gh` answers from:

- `responses.json`: a tracker whose list is in two pages. The project `prova` has its Objective, a parent with its
  child, an open issue with no parent that is not on the board and so has no status, and a discarded one, updated after
  it was closed. A sixth issue is another project's, whose name starts with the same word. The file also has the list
  of the open issues alone, `issue_pages`: a reader that forgot the closed ones gets that, so it gives wrong facts
  instead of failing on a page the fixture does not have.
- `responses-down.json`: a tracker that does not answer. Every call to `gh` fails.

No test can reach a real tracker. For the prototype the fake is the first `gh` on `PATH`, and before each of these
steps the oracle makes a call that reaches nothing and stops unless the fake has logged it. For the product the fake is
the file that `REGIA_GH` names, and the tests take the issues' variable away only where they set that one.

The answers are compared, not the calls, which differ by construction: the prototype runs `tools/regia.py --json task
list` and reads one page after the other, the product reads the pages at once, with a walk that finds where they end.
On each side the fake's log must only show that the read went through it.

The product has this read twice. The command's is `tracker_issues` in `crates/regia-cli/src/moviola/writers.rs`. The
chronicler's, which the controller runs by itself, is `tracker_issues` in `crates/regia-runtime/src/chronicler.rs`, and
its tests are in `controller_chronicler.rs`, on the same two files: it must say what the command says.

## The command line

Through the command line the prototype's names become the product's provisional ones (#492, «Nomi nuovi»):
`due` → `moviola due`, `raccogli` → `moviola collect`, `registra milestone|direzione|annulla` → `moviola record
milestone|direction|undo`, `--progetto` → `--project`, `--registro` → `--registry`, `--manuale` → `--manual`, `--dal`
→ `--since`, and `--adesso` → the variable `REGIA_NOW`. The JSON keys the product prints are mapped back to the
prototype's by the test's table before the comparison. A milestone's id is random there: the test maps the product's
id to the recorded one after checking that they share their instant, the first ten characters.

## Beyond the recording

Three tests of `moviola_write.rs` have no case of the prototype, which has neither a lock nor a commit of the moviola:

- `after_the_chronicler_s_commit_the_moviola_s_folder_is_clean`: #492, Acceptance 2. A milestone recorded through the
  command line, `stato.md` modified meanwhile, then `moviola commit`: the moviola's folder is clean, its files are on
  the dossier's remote in a commit that names the milestone and holds nothing else, and `stato.md` is still modified.
  `crates/regia-git/tests/sync.rs` proves the same on `sync_only` alone, with a deleted sidecar and a writer's lock.
- `v15_writers_of_the_aggregates_at_the_same_time_lose_no_row`: V15 (b) of the threat model. Six processes of the
  product run `moviola consolidate` at once, each with a raw store of its own: every row is there and whole.
- `v15_writers_of_the_milestones_at_the_same_time_lose_no_line`: six processes record a milestone each at once.

Differences, declared:

- **The lock** (`.regia/moviola/.write.lock`): the product's writers hold it from their read to their write, and
  wait for it up to 30 seconds; the prototype has none. A writer that died holding it leaves it, and the next one
  fails with a sentence that names it.
- **The clock**: `--adesso` is the variable `REGIA_NOW`.
- **The links** of the issues that carry no URL: the tracker's configuration, read before the facts, where the
  prototype reads it while it gathers them. The answer is the same.
- **A cap of `due` that is not a whole number** (`MOVIOLA_ORE_STALLO`, `MOVIOLA_TETTO_ROUND`): the product says so
  on stderr with exit 1, when the command runs; the prototype stops with a traceback when it loads the module.
- **A stall whose hours overflow the date** (`OverflowError` in the prototype) is skipped by the product.
- **`NaN` or `Infinity` in a record**, which Python's `json` reads, is a record that is not JSON for the product.
- **A hash of `rif.commit`** that is no value of an argument (a space, a letter outside ASCII) names no commit for
  the product, as an unknown hash for the prototype: the record is refused the same.
- **A tracker that does not answer**: both sentences end with the reason `gh` gave, and what comes before it is each
  side's own. The prototype quotes the command it ran, `regia task list ha fallito (exit 1): errore: gh api graphql -f…:
  <reason>`, and keeps 300 characters of what that command said; the product says `non riesco a leggere le issue dalla
  regia: tracker unavailable: gh api graphql: <reason>`.
- **How long the read of the tracker may take**: 180 seconds in all for the prototype, 120 for each call to `gh` for the
  product. No case covers it.
- **The JSON** is the same document: the product prints it with two spaces, the prototype with its own indentation and
  key order; the files of the moviola are the same bytes.

## The functions of the prototype's modules, and the tests that cover them

| Python | Rust | Covered by |
|---|---|---|
| `due.ORE_STALLO`, `due.TETTO_ROUND` | `DueSettings` (its default from the format), `due_variables` | `due-a-stall-once`, `due-the-cap-of-rounds-from-the-aggregates`, `cli-own-due-caps-from-the-environment` |
| `due._esito` | `Due` and `DueReason`; the sentence in `due_reason` of `regia-runtime`, the command's and the chronicler's | every `due-*` case; through the command, the sentence word for word |
| `due._eccezioni` | `due::due` (the exceptions), `due::at_cap` | `due-an-exception-passes-the-cap`, `due-a-failed-report-once-cited-does-not-return`, `due-a-stall-once`, `due-the-cap-of-rounds-from-the-aggregates` |
| `due.due` | `due` | every `due-*` case, `cli-due-from-the-command-line` |
| `util.oggi_utc` | the day of `now` in UTC, in `due` | `due-daily-cap-and-the-next-day` |
| `raccogli.SCHEMA` | the format's `schemas` | every `collect-*` case |
| `raccogli._DECISIONE` | `collect::decision_line` | `collect-pointers-since-the-last-milestone`, `collect-a-decision-moved-to-the-archive` |
| `raccogli.risolvi_dal` | `collect::resolve_since` | `collect-since-a-date-and-without-a-milestone`, `cli-collect-since-not-valid` |
| `raccogli._decisioni` | `collect::decisions`, `collect::is_archive` | `collect-a-decision-moved-to-the-archive`; unit test `an_archive_of_the_decisions_is_the_prototype_s_glob` |
| `raccogli.raccogli` | `collect` | every `collect-*` case, `cli-collect-from-the-command-line` |
| `registra`'s constants (`TIPI_MILESTONE`, `STATI_DIREZIONE`, `SALUTE`, `RUOLI`, `SEZIONI_*`, `CHIAVI_DEVIAZIONE`, `RIPRODOTTE`, `PRINCIPALE`) | the format (`formats/moviola_v1.toml`) | `record-refuses-what-the-schema-does-not-allow`, `record-in-brief-*` |
| `registra.MAX_TESTO` | `MAX_TEXT` | `record-refuses-what-the-schema-does-not-allow` |
| `registra._ID_DIREZIONE`, `_COMMIT`, `_URL` | `record::direction_slug`, `record::commit_hash`, `record::url` | `record-refuses-urls-in-text`, `record-refuses-missing-references`; unit test `a_slug_and_a_hash_end_where_python_s_dollar_does` |
| `registra._CROCKFORD`, `nuovo_id` | `new_id`, `random_bits` | unit test `an_id_is_a_ulid_of_the_instant_and_the_random_bits`; every recorded milestone's id |
| `registra.ErroreValidazione` | `RecordError::Invalid` with its `Problem`s | every refused record; through the command, the lines word for word |
| `registra._numeri_e_url` | `Check::numbers_and_urls` | `record-refuses-numeric-fields`, `record-refuses-urls-in-text` |
| `registra._nome` | `record::under` | every refused record (the problems' paths) |
| `registra._chiavi` | `Check::keys` | `record-refuses-what-the-schema-does-not-allow` |
| `registra._testo`, `_lista_testi` | `Check::text`, `Check::texts` | `record-in-brief-of-the-wrong-type`, `record-refuses-what-the-schema-does-not-allow` |
| `registra._valida_snapshot` | `record::validate_snapshot` | `record-in-brief-*`, `record-refuses-what-the-schema-does-not-allow` |
| `registra._valida_rif` | `record::validate_refs`, `record::report_exists` | `record-refuses-missing-references` |
| `registra._valida_autore` | `record::validate_author` | `record-refuses-what-the-schema-does-not-allow` |
| `registra._valida_apre` | `record::validate_opens` | `record-opens-a-direction-and-records-a-direction` |
| `registra.valida_milestone` | `record::validate_milestone` | every `record-*` case |
| `registra.valida_direzione` | `record::validate_direction` | `record-opens-a-direction-and-records-a-direction`, `own-a-direction-created-then-its-opener-undone` |
| `registra.calcola_processo` | `record::process` | `record-writes-milestone-sidecar-and-process`, `record-process-null-without-aggregates` |
| `registra._riga`, `_scrivi_jsonl` | `record::jsonl`, `record::write` (atomic, under the lock) | the files of every `record-*` case, byte for byte; the V15 tests |
| `registra.registra_milestone` | `record_milestone` | every `record-*` case; the V15 and commit tests |
| `registra.registra_direzione` | `record_direction` | `record-opens-a-direction-and-records-a-direction`, `own-a-direction-created-then-its-opener-undone` |
| `registra.annulla` | `undo` | `undo-removes-everything-and-refuses-parents`, `own-a-direction-created-then-its-opener-undone`, `cli-own-errors-of-the-writers` |
| `fonti._git` | the trait `ProjectGit`; `DossierGit` in the CLI over `regia_git::Git` | every case with a commit |
| `fonti.commit_dal` | `commits_since`, `regia_git::Git::commit_log` | `collect-pointers-since-the-last-milestone`; unit test `commits_after_the_start_oldest_first_and_the_last_ones_only` |
| `fonti.commit_esiste` | `regia_git::Git::has_commit` | `record-refuses-missing-references` |
| `fonti.commit_completo` | `regia_git::Git::commit_hash` | the record cases with `rif.commit` |
| `fonti.carica_issue` | `writers::issues` (CLI): `--tracker`, `MOVIOLA_TASKS`, else the tracker with `issue_record` | every `due-*` and `collect-*` case, by the file; the three cases on the tracker |
| `fonti.carica_issue`, for the controller | `Reads::issues` of `regia-runtime`'s chronicler, a copy of the command's | `controller_chronicler.rs`: `the_chronicler_reads_on_the_tracker_the_facts_of_the_command`, `a_tracker_that_does_not_answer_tells_the_chronicler_why` |
| `cli._adesso` | `Clock::read` (`REGIA_NOW`) | `cli-due-from-the-command-line` |
| `cli.cmd_due`, `cmd_raccogli` | `writers::due`, `writers::collect` | `through_the_command::*` |
| `cli._leggi_record`, `cmd_registra` | `writers::read_record`, `record_milestone`, `record_direction`, `undo` | `cli-record-a-clear-message-and-exit-1`, `cli-own-errors-of-the-writers`, `through_the_command::*` |
| `cli.costruisci_parser`, `main` (these subcommands) | `MoviolaCommand`, `RecordCommand` | unit test `the_writers_take_their_provisional_names` |
| none | `versioned_folder`, `is_transient`, `regia_git::sync_only`, `writers::commit` | `after_the_chronicler_s_commit_the_moviola_s_folder_is_clean`; `sync.rs`; unit test `the_writers_own_files_are_transient_and_the_moviola_s_are_not` |
| none | `WriteLock` | the V15 tests; unit test `one_writer_at_a_time_and_nothing_left_behind` |

Not in this slice: `util.norm_path`, `util.dentro`, `util.percorso_di_worktree` and `util.ts_utc` serve only the store's
adapters (`alias.py`, `attribuzione.py`, `orca.py`), which `sync` runs and which are not ported; `util.mese` is
`store::month` (#491); `cli.cmd_build` is not ported (DD2).

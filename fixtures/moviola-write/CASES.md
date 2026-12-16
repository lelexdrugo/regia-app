# The cases of `due`, `collect` and `record` (#492)

`oracle.json` holds 31 cases, recorded on the prototype by `crates/regia-conformance/oracle/moviola_write_oracle.py`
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

## The command line

Through the command line the prototype's names become the product's provisional ones (#492, «Nomi nuovi»):
`due` → `moviola due`, `raccogli` → `moviola collect`, `registra milestone|direzione|annulla` → `moviola record
milestone|direction|undo`, `--progetto` → `--project`, `--registro` → `--registry`, `--manuale` → `--manual`, `--dal`
→ `--since`, and `--adesso` → the variable `REGIA_NOW`. The JSON keys the product prints are mapped back to the
prototype's by the test's table before the comparison. A milestone's id is random there: the test maps the product's
id to the recorded one after checking that they share their instant, the first ten characters.

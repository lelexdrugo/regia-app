# The cases of `moviola export`

`oracle.json` holds 38 cases, recorded on the prototype by `crates/regia-conformance/oracle/moviola_export_oracle.py`
and replayed on the product, step by step, by `crates/regia-conformance/tests/moviola_export.rs`: one test each, named
as the case with `_` for `-`. A document must be the prototype's byte for byte in the Italian catalog, an error must be
its sentence, and a run of the command line must give its exit, stdout, stderr and the file it wrote. No export may
change a byte of the moviola's files. The case's dossier is a git repository made with the same commands on both
sides, so its commit has the same hash (`head` of the recording), with a remote that carries credentials, which no
document may show.

The data is synthetic: the project is `prova`, and its titles, directions, reasons, reports, decisions and remote are
invented. The prototype's tests use titles of the regia's own story; the cases keep their shape and change their
words.

The prototype's tests are those of `tools/tests/test_moviola_esporta.py` in the dossier. Each case keeps the name of
its test in `from`.

## The prototype's tests

| Prototype's test | Case |
|---|---|
| `TestContenuto.test_ogni_milestone_compare_una_volta_in_ordine_di_ts` | `content-every-milestone-once-in-order` |
| `TestContenuto.test_a_parita_di_ts_il_genitore_precede_il_figlio` | `content-the-parent-before-the-child-at-the-same-instant` |
| `TestContenuto.test_genitori_rami_e_confluenze` | `content-parents-branches-and-rejoins` |
| `TestContenuto.test_una_sezione_per_direzione_anche_senza_milestone` | `content-a-section-for-each-direction` |
| `TestContenuto.test_riferimenti` | `content-references` |
| `TestContenuto.test_report_tolto_diventa_non_presente_su_questa_macchina` | `content-a-removed-report-is-not-on-this-machine` |
| `TestContenuto.test_commit_assente_e_snapshot_assente` | `content-an-absent-commit-and-snapshot` |
| `TestContenuto.test_in_breve_dal_sidecar_entra_nella_scheda_e_senza_non_c_e` | `content-in-brief-from-the-sidecar` |
| `TestContenuto.test_percorso_fuori_dal_dossier_non_si_risolve` | `content-a-path-outside-the-dossier` |
| `TestContenuto.test_percorso_assoluto_con_unita_non_si_risolve` | `content-an-absolute-path-with-a-drive`: the absolute path of a file outside the dossier with `/`, and `C:/altro/report.md`; the prototype's third form, the same path with the system's separator, is the first one on Linux and macOS, and is left out |
| `TestContenuto.test_direzione_senza_record_si_puo_filtrare` | `content-a-direction-without-a-record-can-be-filtered` |
| `TestContenuto.test_senza_remote_il_commit_resta_senza_link` | `content-without-a-remote-no-commit-link` |
| `TestContenuto.test_nessuna_credenziale_del_remote` | `content-no-credential-of-the-remote`: the remote read from the repository's `origin` |
| `TestDecisioni.test_puntatori_per_giorno_sull_ultima_milestone_del_giorno` | `decisions-pointers-by-day-on-the-day-s-last-milestone` |
| `TestDecisioni.test_non_copia_il_testo_delle_decisioni` | `decisions-not-copied` |
| `TestDecisioni.test_voci_dopo_l_ultima_milestone` | `decisions-after-the-last-milestone` |
| `TestDecisioni.test_voce_spostata_nell_archivio_si_esporta_per_il_suo_giorno` | `decisions-an-entry-moved-to-the-archive` |
| `TestDecisioni.test_senza_file_di_decisioni_nessun_puntatore` | `decisions-without-files-no-pointer` |
| `TestFiltri.test_periodo_con_data_inclusiva` | `filters-a-period-with-an-inclusive-date` |
| `TestFiltri.test_direzione` | `filters-a-direction` |
| `TestFiltri.test_direzione_principale_e_sconosciuta` | `filters-the-main-direction-and-an-unknown-one` |
| `TestFiltri.test_data_non_valida` | `filters-a-date-not-valid` |
| `TestFiltri.test_filtro_vuoto_dichiara_che_non_c_e_nulla` | `filters-an-empty-filter-says-so` |
| `TestFiltri.test_store_vuoto_e_un_errore` | `filters-an-empty-store-is-an-error` |
| `TestDeterminismo.test_due_esportazioni_sono_identiche_byte_per_byte` | `determinism-two-exports-are-the-same-bytes` |
| `TestDeterminismo.test_l_ordine_delle_righe_del_file_non_conta` | `determinism-the-order-of-the-file-s-lines-does-not-count` |
| `TestDeterminismo.test_sola_lettura_dello_store` | `determinism-read-only` |
| `TestCli.test_su_stdout` | `cli-on-stdout` |
| `TestCli.test_uscita_su_file_e_riepilogo` | `cli-output-to-a-file-and-its-summary` |
| `TestCli.test_cartella_senza_registro` | `cli-a-folder-without-the-registry` |
| `TestCli.test_errore_atteso_exit_1` | `cli-an-expected-error-exits-1` |
| `TestCli.test_usa_la_cartella_del_registro` | none: it counts the milestones `dati.milestones` reads, not an export |

## The cases of this port

| Case | What it tries |
|---|---|
| `own-references-that-are-not-paths` | the resolver's five forms that are not paths (a link, a command, a location on a machine, a `<nome>` placeholder, an unknown placeholder), each with its sentence, then `{dati}` and a folder of the dossier |
| `own-process-snapshot-and-parents-outside-the-store` | a process with round, checks and defects; one with only the closed defects, whose line ends with a space as the prototype's; one with only the found ones; an empty `snapshot`; a parent and an opener that are not in the store; the direction filter on a direction without milestones |
| `own-indented-entries-and-a-file-with-crlf` | entries of the decisions after spaces or a tab, which the export takes (its pattern is `^\s*- `, where `moviola collect` takes only `^- `), one with two spaces after the dash, which it does not, and a journal's file with `\r\n` line ends |
| `own-titles-and-checks-past-two-hundred-characters` | a milestone's title, a direction's title and a check over 200 characters, whole in the document where the view's records cut them; a title and a reason over more lines, on one |
| `cli-own-no-milestone-exits-1` | an empty store through the command line: exit 1 and `errore: nessuna milestone né direzione in <folder>` |
| `cli-own-an-unknown-project` | a project the registry does not have |
| `cli-own-a-folder-that-is-not-there` | a `--folder` that is not there |

`the_english_document_is_the_same_story_in_other_words` has no case of the prototype, which speaks Italian only: in the
English catalog the document has the same lines, none of the prototype's Italian words, and the same bytes twice.

## The chat package

`the_core_s_pack_is_the_prototype_s` replays on the core's `pack` the packages that the webview's proof replays on
`app/ui/src/lib/moviola/pack.ts` (`app/ui/harness/moviola.json`, recorded on the prototype's viewer): 17 packages, the
long one with its summary shortened and its references counted. The contract changed, and is declared here: the
prototype cites its local server's page of the snapshot (`location.origin`), the product the sidecar's path in the
dossier, `.regia/moviola/snapshot/<id>.json`. The test puts the recorded page where the product puts the path, so the
rest of the text is compared byte for byte. No code of the core composes a milestone's package yet: the webview's
`pack.ts` does, and the test assembles the references and the summary as it does.

The prototype's tests of the package, `tools/tests/test_moviola_viewer.py`, and the recorded packages that try the same:

| Prototype's test | Recorded packages |
|---|---|
| `test_pacchetto_con_pochi_riferimenti_ha_le_cinque_righe_del_contratto` | every package has the five lines; alpha's first, with two issues and two reports, is the few references' |
| `test_pacchetto_con_molti_riferimenti_sta_sotto_1500_senza_url_tagliati` | frame's last: thirty issues, 1,499 characters, the summary shortened and the references dropped whole and counted |
| `test_pacchetto_preferisce_in_breve_e_senza_usa_la_direzione_di_prima` | alpha's first and frame's first, with `in_breve`; alpha's second, third and sixth, with the direction alone |
| `test_pacchetto_senza_riferimenti` | the viewer's five, alpha's fourth and frame's third |
| `test_pacchetto_un_report_assente_entra_con_il_testo_non_con_il_percorso` | alpha's first (its second report) and beta's |
| `test_pacchetto_un_report_presente_entra_con_il_percorso` | alpha's first and third, and frame's first |
| `test_pacchetto_un_riferimento_senza_percorso_entra_con_il_testo_e_mai_null` | alpha's second: `{dati}`, absolute and outside references, which have no path |
| `test_pacchetto_un_report_senza_esiste_si_comporta_come_prima` | none, and none can be: the product's link of a report always says whether it exists |

## The command line

Through the command line the prototype's names become the product's ratified ones: `esporta` → `moviola export`,
`--progetto` → `--project`, `--registro` → `--registry`, `--cartella` → `--folder`, `--dal` → `--from`, `--al` → `--to`,
`--direzione` → `--direction`, `--uscita` → `--output`. The summary of `--output` has the prototype's `uscita`,
`sha256`, `milestone` and `byte` as `output`, `sha256`, `milestones` and `bytes`, provisional names; the test maps them
back before it compares.

## Differences, declared

- **The records are read as the rest of the product reads them**: titles and texts normalized (controls and invisible
  characters, threat model T19), a value outside a closed list or of another type than its field's an error, a link on
  the way to a file refused. The prototype reads the records raw. Titles and checks are not cut at 200 characters, as
  the view's records cut them: the document writes them whole, as the prototype does.
- **A decisions' file that is a link** is skipped, as `moviola collect` skips it; the prototype reads it.
- **A milestone whose instant does not read** under a filter of dates is an error; the prototype fails on Python's
  `TypeError`.
- **A sidecar that is not a JSON object** is an error; the prototype reads `in_breve` of an empty list as none and
  fails on any other.
- **Line ends on stdout**: the product writes `\n` on every system; the prototype's text mode writes `\r\n` on Windows.
- **The summary's keys** come in the order `serde_json` writes them; the comparison is on the parsed JSON.
- **An error that names a folder** is compared with `/` for the system's separator: the prototype joins the moviola's
  folder with Python's `Path`, which writes `\` on Windows even after a folder given with `/`.

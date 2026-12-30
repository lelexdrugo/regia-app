"""Dev only: the prototype's `due`, `raccogli` and `registra` on synthetic cases, the Python side of
`tests/moviola_write.rs`. It loads `tools/moviola/` from the copy of the prototype in REGIA_HOME and changes nothing
there.

    python moviola_write_oracle.py <work folder>

Each case is a list of steps, run in a folder of its own under the work folder: a dossier with its own git repo
(`project/`), the runtime's folder (`rt/`, with a synthetic `tracker.json`), and beside the case's folder the
projects' registry and the issues' list that the command steps read. The cases are the prototype's tests of
`test_moviola_cli.py` (`TestDue`, `TestRaccogli`, `TestRegistra`), with invented projects and texts, then cases of this
port's own. After each step the case records what the step gave, or the name and the message of the exception it
raised (a refused record changes nothing, so the case goes on), and every file of its folder but git's own, as text.
The ids of the milestones are ULIDs: the oracle fixes the random part of each (`random` of the step), so they are the
same on every run. Paths are written relative to the case's folder, `<root>` and `/`. A command step runs the
prototype's `cli.main` in this process with its clock fixed, and records its exit, its JSON and its stderr. It prints
one JSON document.

A command step with `gh` has no issues' list (#826): neither `--tracker` nor MOVIOLA_TASKS, so the prototype reads the
tracker as it does by itself, with `tools/regia.py --json task list` in a process of its own, which asks the `gh` on
PATH. The test puts the harness's fake first there, and `gh` names the file of `fixtures/moviola-write/` it answers
from. No such step starts before the `gh` on PATH has proved to be the fake (`only_the_fake_gh`): run by hand, with the
real one there, this script stops. The step also records the calls the fake logged, in `calls`.
"""
import io
import json
import os
import shutil
import stat
import subprocess
import sys
from contextlib import contextmanager, redirect_stderr, redirect_stdout
from datetime import datetime
from pathlib import Path

sys.path.insert(0, str(Path(os.environ["REGIA_HOME"]) / "tools"))

from moviola import due as due_module  # noqa: E402
from moviola import raccogli, registra  # noqa: E402
from moviola.util import parse_ts  # noqa: E402

PROJECT = "prova"
NOW = "2026-10-20T12:00:00Z"
FIRST = "2026-10-18T09:00:00Z"
TS = "2026-10-19T18:00:00Z"
TITLE = "TITOLO-RISERVATO-DELLA-ISSUE"
# What the fake `gh` answers: a tracker, and one that does not answer.
ANSWERS = Path(__file__).resolve().parents[3] / "fixtures" / "moviola-write"
ON_TRACKER, DOWN = "responses.json", "responses-down.json"
# Git with no configuration of the machine: the same commits, and the same hashes, on every machine.
GIT_ENV = {"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1", "GIT_AUTHOR_NAME": "t",
           "GIT_AUTHOR_EMAIL": "t@example.invalid", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@example.invalid"}
STATUSES = ("Inbox", "Proposta", "Approvato", "In corso", "Decisione", "Fatto", "Scartato")
TRACKER = json.dumps({"owner": "acme", "repo": "tasks", "project_number": 7, "project_id": "PVT_prova",
                      "project_url": "https://github.com/users/acme/projects/7", "status_field_id": "PVTSSF_prova",
                      "status_options": {name: f"opt{n}" for n, name in enumerate(STATUSES, 1)}}, indent=1) + "\n"


def remove(path):
    """rmtree that also removes the read-only files of `.git` (on Windows `ignore_errors` would leave them)."""
    def force(function, p, _):
        os.chmod(p, stat.S_IWRITE)
        function(p)
    shutil.rmtree(path, onexc=force)


def git(folder, *args, when=None):
    env = {**os.environ, **GIT_ENV}
    if when:
        env["GIT_COMMITTER_DATE"] = env["GIT_AUTHOR_DATE"] = when
    done = subprocess.run(["git", "-C", str(folder), *args], capture_output=True, text=True, env=env, check=True)
    return done.stdout.strip()


@contextmanager
def random_bits(value):
    """The random part of the next ULID, fixed."""
    saved = registra.secrets.randbits
    registra.secrets.randbits = lambda bits: value
    try:
        yield
    finally:
        registra.secrets.randbits = saved


def ulid(ts, random):
    """The id `registra` gives a milestone of instant `ts` with the random part `random`."""
    with random_bits(random):
        return registra.nuovo_id(parse_ts(ts))


# ---------------------------------------------------------------- the prototype's fixtures (test_moviola_cli.py)
def issue(n, status="Approvato", state="OPEN", updated="2026-10-19T10:00:00Z", **kw):
    return {"number": n, "title": TITLE, "state": state, "stateReason": None, "stato": status,
            "progetto": PROJECT, "obiettivo": False, "sub": [], "updatedAt": updated,
            "url": f"https://github.com/acme/tasks/issues/{n}", **kw}


BASE_ISSUES = [issue(12, "Fatto", "CLOSED", "2026-10-19T14:00:00Z"), issue(27, "Fatto", "CLOSED", "2026-10-19T16:00:00Z")]


def snapshot(**kw):
    s = {"cambiato": ["Il precheck esce con 3"], "direzione": "Si procede con il controller",
         "decisioni_aperte": [], "rischi": ["Storage Sense"], "prossimo": "Attivare il giro"}
    s.update(kw)
    return s


def milestone(**kw):
    m = {"tipo": "milestone", "direzione": "principale", "genitori": [], "titolo": "Precheck verificato",
         "salute": "in salute", "rif": {"issue": [12, 27]},
         "autore": {"ruolo": "cronista", "agente": "claude", "modello": "sonnet", "sessione": "ctx_x"},
         "snapshot": snapshot()}
    m.update(kw)
    return m


def setup(issues=None):
    """`Base.setUp`: the project's repo with one commit, the runtime's tracker configuration, the issues' list."""
    return [*tracked(), {"op": "issues", "issues": BASE_ISSUES if issues is None else issues}]


def tracked():
    """`setup` with no issues' list: the command steps that follow read the tracker."""
    return [{"op": "git_init"}, {"op": "write", "path": "rt/tracker.json", "text": TRACKER}]


def write(path, text):
    return {"op": "write", "path": path, "text": text}


def report(name, front):
    return write(f"project/.regia/report/{name}", "---\n" + front + "\n---\n")


def aggregates(rows):
    return write("project/.regia/moviola/aggregati.jsonl", "".join(json.dumps(r) + "\n" for r in rows))


def record(rec=None, ts=TS, now=NOW, random=1):
    """`Base.registra`: a milestone at 18:00 of the 19th, unless the step says otherwise."""
    return {"op": "registra", "record": rec if rec is not None else milestone(), "ts": ts, "now": now, "random": random}


def refused(rec):
    """`TestRegistra.rifiutato`: `registra_milestone` with no instant, which a refused record never reaches."""
    return {"op": "registra", "record": rec, "ts": None, "now": NOW, "random": 9}


def due(issues, now=NOW, manual=False):
    return {"op": "due", "issues": issues, "manual": manual, "now": now}


def collect(issues, since=None, now=NOW):
    return {"op": "raccogli", "issues": issues, "since": since, "now": now}


def command(*args, now=NOW, stdin=None, random=None, env=None, same_up_to=None, gh=None):
    step = {"op": "command", "args": list(args), "now": now, "stdin": stdin, "random": random, "env": env or {}}
    if same_up_to is not None:
        step["same_up_to"] = same_up_to
    if gh is not None:
        step["gh"] = gh
    return step


def cases(head):
    first = ulid(TS, 1)
    second = ulid("2026-10-19T19:00:00Z", 2)
    review = ("tipo: done\ntask: 30\ncontrolli:\n  - tipo: revisione-avversaria\n    esito: difetti\n"
              "    difetti: [D1]")
    stall = [issue(40, "In corso", updated="2026-10-18T08:00:00Z")]
    parent = issue(38, "Fatto", "CLOSED", "2026-10-20T08:00:00Z", sub=[[56, "CLOSED"], [58, "CLOSED"]])
    decisions = "# Decisioni\n- 2026-10-18 · una scelta riservata · perché · tu\n- 2026-10-19 · altra scelta · x · y\n"
    archive = ("# Archivio delle decisioni 2026-10\n- 2026-10-18 · spostata, giorno prima · x\n"
               "- 2026-10-19 · spostata, giorno dopo · x\n")
    kept = "# Decisioni\n\nVoci fino al 2026-10-19 in `.regia/decisioni-2026-10.md`.\n\n- 2026-10-19 · rimasta · x\n"
    opened = ulid("2026-10-19T19:00:00Z", 3)
    direction = {"id": "esplora-harness", "titolo": "Harness alternativo", "aperta_da": opened, "stato": "rientrata",
                 "motivo": "ha funzionato"}
    return [
        # TestDue
        {"name": "due-first-snapshot-periodic-with-changes", "from": "TestDue.test_primo_snapshot_periodico_con_delta",
         "steps": [*setup(), due([issue(12, updated="2026-10-19T14:00:00Z")])]},
        {"name": "due-no-change-is-not-due", "from": "TestDue.test_senza_delta_non_e_dovuto",
         "steps": [*setup(), record(), due([issue(12, updated="2026-10-01T00:00:00Z")])]},
        {"name": "due-daily-cap-and-the-next-day", "from": "TestDue.test_tetto_giornaliero_e_giorno_dopo",
         "steps": [*setup(), record(), due([issue(30, updated="2026-10-19T19:00:00Z")], now="2026-10-19T20:00:00Z"),
                   due([issue(30, updated="2026-10-19T19:00:00Z")], now="2026-10-20T08:00:00Z")]},
        {"name": "due-an-exception-passes-the-cap", "from": "TestDue.test_eccezione_supera_il_tetto",
         "steps": [*setup(), record(), report("2026-10-19-30-rev.md", review), due([], now="2026-10-19T20:00:00Z")]},
        {"name": "due-a-failed-report-once-cited-does-not-return",
         "from": "TestDue.test_report_failed_e_eccezione_ma_una_volta_citato_non_ritorna",
         "steps": [*setup(), report("2026-10-19-31-f.md", "tipo: failed\ntask: 31"), due([]),
                   record(milestone(rif={"issue": [31], "report": [".regia/report/2026-10-19-31-f.md"]})),
                   due([], now="2026-10-20T08:00:00Z")]},
        {"name": "due-a-stall-once", "from": "TestDue.test_stallo_una_sola_volta",
         "steps": [*setup(), due(stall), record(), due(stall)]},
        {"name": "due-the-cap-of-rounds-from-the-aggregates", "from": "TestDue.test_tetto_di_round_dagli_aggregati",
         "steps": [*setup(), record(),
                   aggregates([{"task": 50, "round": 3, "finestra": ["2026-10-19T19:00:00Z", "2026-10-19T20:00:00Z"]}]),
                   due([], now="2026-10-19T21:00:00Z")]},
        {"name": "due-end-of-phase-when-a-parent-closes", "from": "TestDue.test_fine_fase_quando_si_chiude_un_padre",
         "steps": [*setup(), record(), due([parent])]},
        {"name": "due-manual-does-not-stop-at-the-cap", "from": "TestDue.test_manuale_non_si_ferma_al_tetto",
         "steps": [*setup(), record(), due([], now="2026-10-19T20:00:00Z", manual=True)]},
        {"name": "cli-due-from-the-command-line", "from": "TestDue.test_da_riga_di_comando",
         "steps": [*setup(), command("due", "--progetto", PROJECT, "--adesso", NOW),
                   command("due", "--progetto", PROJECT, "--manuale")]},
        # TestRaccogli
        {"name": "collect-pointers-since-the-last-milestone", "from": "TestRaccogli.test_puntatori_dall_ultima_milestone",
         "steps": [*setup(), report("2026-10-18-12-vecchio.md", "tipo: done\ntask: 12"),
                   report("2026-10-19-27-nuovo.md", "tipo: done\ntask: 27\nround: 1"),
                   write("project/.regia/decisioni.md", decisions),
                   aggregates([{"task": 27, "round": 1, "finestra": ["2026-10-19T19:00:00Z", "2026-10-19T19:10:00Z"]},
                               {"task": 2, "round": 1, "finestra": ["2026-10-14T15:00:00Z", "2026-10-14T16:10:00Z"]}]),
                   {"op": "commit", "path": "b.txt", "text": "b", "message": "secondo", "date": "2026-10-19T20:00:00Z"},
                   record(milestone(rif={"issue": [12], "report": [".regia/report/2026-10-18-12-vecchio.md"]})),
                   collect([issue(12, "Fatto", "CLOSED", "2026-10-19T14:00:00Z"),
                            issue(27, "Fatto", "CLOSED", "2026-10-19T19:00:00Z"),
                            issue(28, "In corso", "OPEN", "2026-10-19T19:30:00Z")])]},
        {"name": "collect-since-a-date-and-without-a-milestone", "from": "TestRaccogli.test_dal_una_data_e_senza_milestone",
         "steps": [*setup(), collect(BASE_ISSUES, since="2026-10-19T15:00:00Z"), collect(BASE_ISSUES)]},
        {"name": "collect-a-decision-moved-to-the-archive",
         "from": "TestRaccogli.test_una_decisione_spostata_nell_archivio_si_raccoglie_per_il_suo_giorno",
         "steps": [*setup(), write("project/.regia/decisioni-2026-10.md", archive),
                   write("project/.regia/decisioni.md", kept),
                   collect(BASE_ISSUES, since="2026-10-19T00:00:00Z"), collect(BASE_ISSUES)]},
        {"name": "cli-collect-since-not-valid", "from": "TestRaccogli.test_dal_non_valido",
         "steps": [*setup(), command("raccogli", "--progetto", PROJECT, "--dal", "ieri-mattina")]},
        {"name": "cli-collect-from-the-command-line", "from": "TestRaccogli.test_da_riga_di_comando",
         "steps": [*setup(), command("raccogli", "--progetto", PROJECT, "--dal", "2026-10-01")]},
        # TestRegistra
        {"name": "record-writes-milestone-sidecar-and-process", "from": "TestRegistra.test_scrive_milestone_sidecar_e_processo",
         "steps": [*setup(),
                   aggregates([{"task": 12, "round": 1, "controlli": [{"tipo": "revisione-avversaria"}],
                                "difetti": {"trovati": 8, "chiusi": 8}},
                               {"task": 27, "round": 2, "controlli": [], "difetti": {"trovati": None, "chiusi": None}}]),
                   record(milestone(rif={"issue": [27, 12], "commit": [head[:9]]}))]},
        {"name": "record-process-null-without-aggregates", "from": "TestRegistra.test_processo_nullo_se_gli_aggregati_non_ci_sono",
         "steps": [*setup(), record()]},
        {"name": "record-refuses-numeric-fields", "from": "TestRegistra.test_rifiuta_i_campi_numerici_del_cronista",
         "steps": [*setup(), refused(milestone(snapshot=snapshot(rischi=[3]))),
                   refused(milestone(snapshot=snapshot(cambiato=["ok", 12.5]))),
                   refused(milestone(processo={"round": 3})),
                   refused(milestone(id="01ABC", ts="2026-10-19T00:00:00Z", schema="moviola.milestone/v0")),
                   refused(milestone(rif={"issue": [12], "commit": [], "report": [], "extra": 4})),
                   refused(milestone(autore={"ruolo": "cronista", "sessione": 7})),
                   refused(milestone(rif={"issue": ["12"]})), refused(milestone(rif={"issue": [True]}))]},
        {"name": "record-refuses-urls-in-text", "from": "TestRegistra.test_rifiuta_url_nel_testo",
         "steps": [*setup(), refused(milestone(titolo="Vedi https://example.com/x")),
                   refused(milestone(snapshot=snapshot(prossimo="file:///C:/x")))]},
        {"name": "record-in-brief-optional-in-the-sidecar", "from": "TestRegistra.test_in_breve_facoltativo_si_registra_nel_sidecar",
         "steps": [*setup(), record(milestone(snapshot=snapshot(in_breve="Il controller ora riprende da solo i passi "
                                                                          "interrotti. Resta da provare il caso del lock scaduto.")))]},
        {"name": "record-without-in-brief-the-sidecar-has-none", "from": "TestRegistra.test_senza_in_breve_il_sidecar_non_lo_ha",
         "steps": [*setup(), record()]},
        {"name": "record-in-brief-of-the-wrong-type", "from": "TestRegistra.test_in_breve_di_tipo_sbagliato_si_rifiuta",
         "steps": [*setup(), refused(milestone(snapshot=snapshot(in_breve=["una", "lista"]))),
                   refused(milestone(snapshot=snapshot(in_breve=7))), refused(milestone(snapshot=snapshot(in_breve="   "))),
                   refused(milestone(snapshot=snapshot(in_breve="Vedi https://example.com")))]},
        {"name": "record-refuses-what-the-schema-does-not-allow", "from": "TestRegistra.test_rifiuta_schema_non_rispettato",
         "steps": [*setup(), refused(milestone(tipo="festa")), refused({"tipo": "milestone"}),
                   refused(milestone(snapshot={"cambiato": []})), refused(milestone(snapshot=snapshot(cambiato="una frase"))),
                   refused(milestone(titolo="  ")), refused(milestone(autore={"ruolo": "poeta"})),
                   refused(milestone(bonus="x")), refused(milestone(snapshot=snapshot(cambiato=["x" * 2001]))),
                   refused([1, 2])]},
        {"name": "record-refuses-missing-references", "from": "TestRegistra.test_rifiuta_riferimenti_inesistenti",
         "steps": [*setup(), refused(milestone(genitori=["01ZZZZZZZZZZZZZZZZZZZZZZZZ"])),
                   refused(milestone(direzione="fantasma")), refused(milestone(rif={"report": [".regia/report/nessuno.md"]})),
                   refused(milestone(rif={"report": ["../fuori.md"]})), refused(milestone(rif={"commit": ["deadbeef"]})),
                   refused(milestone(rif={"commit": ["NOPE"]}))]},
        {"name": "record-parents-required-after-the-first", "from": "TestRegistra.test_genitori_obbligatori_dopo_la_prima",
         "steps": [*setup(), record(), refused(milestone()),
                   record(milestone(genitori=[first]), ts="2026-10-19T19:00:00Z", random=2)]},
        {"name": "cli-record-a-clear-message-and-exit-1", "from": "TestRegistra.test_da_riga_di_comando_messaggio_chiaro_e_exit_1",
         "steps": [*setup(), write("m.json", json.dumps(milestone(snapshot=snapshot(rischi=[3])))),
                   command("registra", "milestone", "--progetto", PROJECT, "--file", "<root>/m.json"),
                   write("m.json", "{non json"),
                   command("registra", "milestone", "--progetto", PROJECT, "--file", "<root>/m.json", same_up_to="valido ("),
                   write("m.json", json.dumps(milestone())),
                   command("registra", "milestone", "--progetto", PROJECT, "--file", "<root>/m.json", "--ts", TS, random=1),
                   command("registra", "milestone", "--progetto", PROJECT, "--file", "-", "--ts", "2026-10-19T19:00:00Z",
                           stdin=json.dumps(milestone(genitori=[first])), random=2)]},
        {"name": "record-opens-a-direction-and-records-a-direction",
         "from": "TestRegistra.test_apre_direzione_e_registra_direzione",
         "steps": [*setup(), record(),
                   record(milestone(tipo="esplorazione", genitori=[first], direzione="esplora-harness",
                                    apre_direzione={"id": "esplora-harness", "titolo": "Harness alternativo",
                                                    "motivo": "provare"}), ts="2026-10-19T19:00:00Z", random=3),
                   refused(milestone(genitori=[first], direzione="altra",
                                     apre_direzione={"id": "esplora-harness", "titolo": "x", "motivo": ""})),
                   {"op": "direzione", "record": direction},
                   {"op": "direzione", "record": {**direction, "titolo": "altro"}},
                   {"op": "direzione", "record": {**direction, "stato": "abbandonata", "motivo": " "}},
                   {"op": "direzione", "record": {"id": "principale", "titolo": "x", "aperta_da": "?", "stato": "boh",
                                                  "motivo": "", "n": 3}}]},
        {"name": "undo-removes-everything-and-refuses-parents", "from": "TestRegistra.test_annulla_toglie_tutto_e_rifiuta_i_genitori",
         "steps": [*setup(), record(), record(milestone(genitori=[first]), ts="2026-10-19T19:00:00Z", random=2),
                   {"op": "annulla", "id": first},
                   # `build`, which the product does not port (DD4): the two files it writes for a snapshot.
                   write(f"project/.regia/moviola/snapshot/{second}.html", "<!doctype html>\n<p>build</p>\n"),
                   write(f"project/.regia/moviola/snapshot/{second}.svg", "<svg></svg>\n"),
                   {"op": "annulla", "id": second}, {"op": "annulla", "id": first}, {"op": "annulla", "id": first}]},
        # The port's own
        {"name": "own-a-direction-created-then-its-opener-undone", "from": "own",
         "steps": [*setup(), record(),
                   {"op": "direzione", "record": {"id": "ramo-b", "titolo": "Ramo B", "aperta_da": first, "stato": "attiva",
                                                  "motivo": "una prova"}},
                   record(milestone(tipo="esplorazione", genitori=[first], direzione="ramo-b"), ts="2026-10-19T19:00:00Z",
                          random=2),
                   {"op": "annulla", "id": second},
                   record(milestone(tipo="esplorazione", genitori=[first], direzione="esplora-harness",
                                    apre_direzione={"id": "esplora-harness", "titolo": "Harness alternativo",
                                                    "motivo": "provare"}), ts="2026-10-19T19:00:00Z", random=3),
                   record(milestone(genitori=[first], direzione="esplora-harness"), ts="2026-10-19T19:30:00Z", random=4),
                   {"op": "annulla", "id": opened}, {"op": "annulla", "id": ulid("2026-10-19T19:30:00Z", 4)},
                   {"op": "annulla", "id": opened}, {"op": "annulla", "id": first}]},
        {"name": "cli-own-errors-of-the-writers", "from": "own",
         "steps": [*setup(), write("m.json", json.dumps(milestone())),
                   command("registra", "milestone", "--progetto", PROJECT, "--file", "<root>/m.json", "--ts", "ieri"),
                   command("registra", "milestone", "--progetto", PROJECT, "--file", "<root>/nessuno.json",
                           same_up_to="leggere"),
                   command("registra", "annulla", "--progetto", PROJECT, first),
                   command("registra", "milestone", "--progetto", PROJECT, "--file", "<root>/m.json", random=5),
                   write("d.json", json.dumps({"id": "ramo-c", "titolo": "Ramo C", "aperta_da": ulid(NOW, 5),
                                               "stato": "attiva", "motivo": "x"})),
                   command("registra", "direzione", "--progetto", PROJECT, "--file", "<root>/d.json"),
                   command("registra", "annulla", "--progetto", PROJECT, ulid(NOW, 5)),
                   command("due", "--progetto", "ignoto")]},
        {"name": "cli-own-due-caps-from-the-environment", "from": "own",
         "steps": [*setup([issue(40, "In corso", updated="2026-10-19T20:00:00Z")]),
                   aggregates([{"task": 50, "round": 2, "finestra": ["2026-10-19T19:00:00Z", "2026-10-19T20:00:00Z"]}]),
                   command("due", "--progetto", PROJECT),
                   command("due", "--progetto", PROJECT, env={"MOVIOLA_TETTO_ROUND": "2", "MOVIOLA_ORE_STALLO": "12"}),
                   command("raccogli", "--progetto", PROJECT, "--tracker", "<root>/nessuna.json", same_up_to="(")]},
        # The issues read from the tracker (#826)
        {"name": "cli-own-due-from-the-tracker", "from": "own",
         "steps": [*tracked(), command("due", "--progetto", PROJECT, gh=ON_TRACKER),
                   record(milestone(rif={"issue": [3]})), command("due", "--progetto", PROJECT, gh=ON_TRACKER)]},
        {"name": "cli-own-collect-from-the-tracker", "from": "own",
         "steps": [*tracked(), command("raccogli", "--progetto", PROJECT, gh=ON_TRACKER),
                   command("raccogli", "--progetto", PROJECT, "--dal", TS, gh=ON_TRACKER)]},
        {"name": "cli-own-a-tracker-that-does-not-answer", "from": "own",
         "steps": [*tracked(), command("due", "--progetto", PROJECT, gh=DOWN),
                   command("raccogli", "--progetto", PROJECT, gh=DOWN)]},
    ]


# ---------------------------------------------------------------- the runner
def rel(value, root):
    """Every string under the case's folder, written relative to it."""
    if isinstance(value, dict):
        return {key: rel(item, root) for key, item in value.items()}
    if isinstance(value, list):
        return [rel(item, root) for item in value]
    if isinstance(value, str) and value.startswith(root):
        return "<root>" + value[len(root):].replace("\\", "/")
    return value


def files_of(root):
    files = {}
    for path in sorted(p for p in root.rglob("*") if p.is_file()):
        name = path.relative_to(root).as_posix()
        if name.startswith("project/.git/"):
            continue
        files[name] = path.read_bytes().decode("utf-8")
    return files


def instant(text):
    return parse_ts(text)


def beside(root, suffix):
    """A file beside the case's folder: its absolute folders stay out of the case's files."""
    return root.parent / (root.name + suffix)


def registry_file(root):
    return beside(root, ".registry.json")


def issues_file(root):
    return beside(root, ".issues.json")


def scrub(text, root):
    """What the prototype said, with the registry's file and the case's folder by name, as they are and as an OS error
    quotes them (`repr`, backslashes doubled): the recording holds no folder of the machine that made it."""
    for path, name in ((registry_file(root), "<registry>"), (root, "<root>")):
        text = text.replace(str(path), name).replace(repr(str(path))[1:-1], name)
    return text


def fixed_clock(at):
    class Fixed(datetime):
        @classmethod
        def now(cls, tz=None):
            return at.astimezone(tz) if tz is not None else at.replace(tzinfo=None)
    return Fixed


def set_variables(values):
    """Each variable as `values` has it; None is one that is not there."""
    for name, value in values.items():
        if value is None:
            os.environ.pop(name, None)
        else:
            os.environ[name] = value


def fake_gh(answers, log):
    """The variables the fake `gh` reads: what it answers, and an empty log of its calls."""
    log.unlink(missing_ok=True)
    return {"REGIA_FAKE_GH_RESPONSES": str(ANSWERS / answers), "REGIA_FAKE_GH_LOG": str(log)}


def calls_of(log):
    return log.read_text(encoding="utf-8").splitlines() if log.is_file() else []


def only_the_fake_gh(root):
    """Stops the recording unless the `gh` on PATH is the fake one, which logs even this call. The real one would only
    print its version, and reach nothing. SystemExit, since `run` records an Exception as the prototype's answer."""
    log = beside(root, ".gh-probe.log")
    try:
        subprocess.run(["gh", "--version"], capture_output=True, env={**os.environ, **fake_gh(DOWN, log)})
    except OSError as error:
        raise SystemExit(f"no `gh` on PATH, not even the fake one: {error}") from error
    if not calls_of(log):
        raise SystemExit("the `gh` on PATH is not the fake one, and would read a real tracker: run this script through "
                         "the ignored test of tests/moviola_write.rs")


def command_line(step, root):
    """`python -m tools.moviola <args>` in this process, as `Base.lancia` runs it, with the clock fixed: its exit, its
    JSON and its stderr. The caps of `due` are read from the environment when the module loads: a step that sets them
    sets them on the module, as a new process would read them. A step with `gh` reads the tracker, and gives its calls
    too."""
    from moviola import cli
    env = {"MOVIOLA_PROGETTI": str(registry_file(root)), "MOVIOLA_TASKS": str(issues_file(root)),
           "REGIA_RUNTIME": str(root / "rt"), "COLUMNS": "100", **step["env"]}
    log = beside(root, ".gh-calls.log")
    if "gh" in step:
        only_the_fake_gh(root)
        env.update(fake_gh(step["gh"], log), MOVIOLA_TASKS=None)
    saved = {name: os.environ.get(name) for name in env}
    clocks = (cli.datetime, registra.datetime)
    caps = (due_module.ORE_STALLO, due_module.TETTO_ROUND)
    out, err = io.StringIO(), io.StringIO()
    set_variables(env)
    cli.datetime = registra.datetime = fixed_clock(instant(step["now"]))
    due_module.ORE_STALLO = int(os.environ.get("MOVIOLA_ORE_STALLO", "24"))
    due_module.TETTO_ROUND = int(os.environ.get("MOVIOLA_TETTO_ROUND", "3"))
    args = [arg.replace("<root>", str(root)) for arg in step["args"]]
    stdin = sys.stdin
    sys.stdin = io.StringIO(step["stdin"] or "")
    try:
        with redirect_stdout(out), redirect_stderr(err), random_bits(step["random"] or 0):
            try:
                code = cli.main(args)
            except SystemExit as stop:  # the parser's refusal of an argument
                code = stop.code
    finally:
        sys.stdin = stdin
        cli.datetime, registra.datetime = clocks
        due_module.ORE_STALLO, due_module.TETTO_ROUND = caps
        set_variables(saved)
    printed = out.getvalue()
    result = {"exit": code, "stdout": rel(json.loads(printed), str(root)) if printed.strip() else None,
              "stderr": scrub(err.getvalue(), root)}
    if "gh" in step:
        result["calls"] = calls_of(log)
        if not result["calls"]:
            raise SystemExit(f"{step['args']}: the tracker was not read through the fake `gh`")
    return result


def execute(step, root):
    op = step["op"]
    project = root / "project"
    if op == "git_init":
        (project / ".regia" / "report").mkdir(parents=True)
        git(project, "init", "-q")
        (project / "a.txt").write_bytes(b"a")
        git(project, "add", "-A")
        git(project, "commit", "-q", "-m", "SOGGETTO-RISERVATO", when=FIRST)
        return git(project, "rev-parse", "HEAD")
    if op == "commit":
        (project / step["path"]).write_bytes(step["text"].encode("utf-8"))
        git(project, "add", "-A")
        git(project, "commit", "-q", "-m", step["message"], when=step["date"])
        return git(project, "rev-parse", "HEAD")
    if op == "write":
        path = root / step["path"]
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(step["text"].encode("utf-8"))
        return None
    if op == "issues":
        issues_file(root).write_bytes(json.dumps(step["issues"]).encode("utf-8"))
        return None
    if op == "registra":
        with random_bits(step["random"]):
            return registra.registra_milestone(PROJECT, project, step["record"], ts=step["ts"], adesso=instant(step["now"]))
    if op == "direzione":
        return registra.registra_direzione(PROJECT, project, step["record"])
    if op == "annulla":
        return registra.annulla(PROJECT, project, step["id"])
    if op == "due":
        return due_module.due(PROJECT, project, step["issues"], manuale=step["manual"], adesso=instant(step["now"]))
    if op == "raccogli":
        return raccogli.raccogli(PROJECT, project, step["since"], step["issues"], instant(step["now"]))
    if op == "command":
        return command_line(step, root)
    raise ValueError(f"unknown step {op}")


def run(case, root):
    if root.exists():
        remove(root)
    root.mkdir(parents=True)
    registry_file(root).write_bytes(json.dumps([{"id": PROJECT, "cartella": str(root / "project")}]).encode("utf-8"))
    steps = []
    for step in case["steps"]:
        try:
            expected = {"result": rel(execute(step, root), str(root))}
        except Exception as error:  # noqa: BLE001 - what the prototype raises is what the product must refuse
            expected = {"error": type(error).__name__, "message": scrub(str(error), root)}
        expected["files"] = files_of(root)
        steps.append({**step, "expected": expected})
    return {"name": case["name"], "from": case["from"], "steps": steps}


def main():
    work = Path(sys.argv[1]).resolve()
    os.environ.update({"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"})
    probe = work / "head"
    if probe.exists():
        remove(probe)
    probe.mkdir(parents=True)
    head = execute({"op": "git_init"}, probe)
    out = {"head": head, "cases": [run(case, work / case["name"]) for case in cases(head)]}
    sys.stdout.reconfigure(encoding="utf-8")
    print(json.dumps(out, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()

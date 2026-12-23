"""Dev only: the prototype's `esporta` on synthetic cases, the Python side of `tests/moviola_export.rs`. It loads
`tools/moviola/` from the copy of the prototype in REGIA_HOME and changes nothing there.

    python moviola_export_oracle.py <work folder>

Each case is a list of steps, run in a folder of its own under the work folder: a dossier with its own git repo
(`project/`), made with git and no configuration of the machine, so its commit has the same hash on every machine. The
cases are the prototype's tests of `test_moviola_esporta.py`, with its synthetic store, then cases of this port's own.
An `export` step calls `esporta.esporta` with the step's filters and links and records the document, or the message
of the error it raised; a `command` step runs the prototype's `cli.main` in this process and records its exit, its
stdout, its stderr and the file it wrote. The case's folder is written `<root>` in every text, with `/`. It prints one
JSON document.
"""
import io
import json
import os
import shutil
import stat
import subprocess
import sys
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(os.environ["REGIA_HOME"]) / "tools"))

from moviola import cli, esporta  # noqa: E402
from moviola.util import ErroreMoviola  # noqa: E402
from moviola.vista import Rimandi  # noqa: E402

GIT_ENV = {"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1", "GIT_AUTHOR_NAME": "t",
           "GIT_AUTHOR_EMAIL": "t@example.invalid", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@example.invalid"}
FIRST_COMMIT = "2026-10-14T09:00:00Z"
REMOTE = "https://user:segreto@github.com/acme/prova.git"
A, B, C, D, E = ("01TEST" + c * 20 for c in "ABCDE")
REPORT = ".regia/report/2026-10-15-2-prova.md"
LINKS = {"owner": "acme", "repo": "tasks", "remote": "https://github.com/acme/prova"}
HEAD = "<head>"  # the hash of the first commit, put in the store's records when the case runs


def remove(path):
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


# ---------------------------------------------------------------- the prototype's fixtures (test_moviola_esporta.py)
def ms(id_, ts, titolo, direzione="principale", genitori=(), tipo="milestone", salute="in salute", **rif):
    return {"schema": "moviola.milestone/v0", "id": id_, "ts": ts, "progetto": "prova", "tipo": tipo,
            "direzione": direzione, "genitori": list(genitori), "titolo": titolo, "salute": salute,
            "rif": {"issue": [], "commit": [], "report": [], **rif},
            "processo": {"round": None, "controlli": [], "difetti": {"trovati": None, "chiusi": None}},
            "autore": {"ruolo": "cronista", "agente": "claude", "modello": "m", "sessione": "s"},
            "snapshot": f"snapshot/{id_}.json"}


def direzione(id_, titolo, aperta_da, stato="attiva", motivo="un motivo"):
    return {"schema": "moviola.direzione/v0", "id": id_, "titolo": titolo, "aperta_da": aperta_da,
            "stato": stato, "motivo": motivo}


BASE_MILESTONES = [
    ms(B, "2026-10-14T17:00:00Z", "Il registro passa al formato nuovo", genitori=[A], tipo="abbandono", issue=[1],
       commit=[HEAD]),
    ms(A, "2026-10-14T16:00:00Z", "Prima stesura dello schema", direzione="coda-vecchia", tipo="decisione"),
    ms(C, "2026-10-15T10:00:00Z", "Prova di carico", genitori=[B], issue=[2, 3], report=[REPORT], salute="a rischio"),
    ms(D, "2026-10-15T10:00:00Z", "Strada alternativa", direzione="variante", genitori=[B], tipo="esplorazione"),
    ms(E, "2026-10-16T10:00:00Z", "Ritorno sulla linea", genitori=[C, D], tipo="rientro"),
]
BASE_DIRECTIONS = [
    direzione("coda-vecchia", "La coda di prima", A, "abbandonata", "Il formato non regge"),
    direzione("variante", "Variante dello schema", B, "rientrata", "Nessuna variante da tenere"),
    direzione("vuota", "Direzione senza milestone", B),
]


def write(path, text):
    return {"op": "write", "path": path, "text": text}


def store(milestones=None, directions=None):
    milestones = BASE_MILESTONES if milestones is None else milestones
    directions = BASE_DIRECTIONS if directions is None else directions
    return [write("project/.regia/moviola/milestones.jsonl", "".join(json.dumps(m) + "\n" for m in milestones)),
            write("project/.regia/moviola/direzioni.jsonl", "".join(json.dumps(d) + "\n" for d in directions))]


def setup(milestones=None, directions=None):
    """`Base.setUp`: the repo with its remote and one commit, the report, the store."""
    return [{"op": "git_init"}, write(f"project/{REPORT}", "---\ntipo: done\n---\n"), *store(milestones, directions)]


def export(links=LINKS, **filters):
    return {"op": "export", "args": {k: filters.get(k) for k in ("dal", "al", "direzione")}, "links": links}


def command(*argv):
    return {"op": "command", "argv": list(argv)}


DECISIONS = [
    write("project/.regia/decisioni.md",
          "# Decisioni\n\n- 2026-10-14 · una · perché · tu\n- 2026-10-14 · due · perché · tu\n"
          "- 2026-10-15 · tre · perché\n- testo senza data\n- 2026-10-20 · dopo tutto · perché\n"),
    write("project/.regia/journal/decisioni-2026-10-14.md", "# j\n\n- 2026-10-14 · vecchia · perché\n"),
]
REGISTRY = write("registro.json", json.dumps([{"id": "prova", "cartella": "<root>/project"}]))
SIDECAR_C = f"project/.regia/moviola/snapshot/{C}.json"


def cases():
    own = "own"
    yield "content-every-milestone-once-in-order", "TestContenuto.test_ogni_milestone_compare_una_volta_in_ordine_di_ts", \
        [*setup(), export()]
    figlio, padre = "01TESTAAAA" + "0" * 16, "01TESTZZZZ" + "0" * 16
    yield "content-the-parent-before-the-child-at-the-same-instant", \
        "TestContenuto.test_a_parita_di_ts_il_genitore_precede_il_figlio", \
        [*setup([ms(figlio, "2026-10-14T10:00:00Z", "Figlio", genitori=[padre]),
                 ms(padre, "2026-10-14T10:00:00Z", "Padre")], []), export()]
    yield "content-parents-branches-and-rejoins", "TestContenuto.test_genitori_rami_e_confluenze", [*setup(), export()]
    yield "content-a-section-for-each-direction", "TestContenuto.test_una_sezione_per_direzione_anche_senza_milestone", \
        [*setup(), export()]
    yield "content-references", "TestContenuto.test_riferimenti", [*setup(), export()]
    yield "content-a-removed-report-is-not-on-this-machine", \
        "TestContenuto.test_report_tolto_diventa_non_presente_su_questa_macchina", \
        [*setup(), {"op": "remove", "path": f"project/{REPORT}"}, export()]
    yield "content-an-absent-commit-and-snapshot", "TestContenuto.test_commit_assente_e_snapshot_assente", \
        [*setup([ms(A, "2026-10-14T10:00:00Z", "Uno", commit=["deadbeef" * 5])], []), export(),
         write(f"project/.regia/moviola/snapshot/{A}.json", "{}"), export()]
    yield "content-in-brief-from-the-sidecar", "TestContenuto.test_in_breve_dal_sidecar_entra_nella_scheda_e_senza_non_c_e", \
        [*setup(), write(SIDECAR_C, json.dumps({"in_breve": "Il lavoro è andato\nsulla prova di carico.  Resta un rischio."})),
         export(), write(SIDECAR_C, json.dumps({"in_breve": ""})), export()]
    yield "content-a-path-outside-the-dossier", "TestContenuto.test_percorso_fuori_dal_dossier_non_si_risolve", \
        [*setup([ms(A, "2026-10-14T10:00:00Z", "Uno", report=["../fuori.md"])], []), export()]
    steps = [*setup([ms(A, "2026-10-14T10:00:00Z", "Uno")], []), write("fuori.md", "x")]
    for reference in ("<root>/fuori.md", "C:/altro/report.md"):
        steps += [*store([ms(A, "2026-10-14T10:00:00Z", "Uno", report=[reference])], []), export()]
    yield "content-an-absolute-path-with-a-drive", "TestContenuto.test_percorso_assoluto_con_unita_non_si_risolve", steps
    yield "content-a-direction-without-a-record-can-be-filtered", \
        "TestContenuto.test_direzione_senza_record_si_puo_filtrare", \
        [*setup([ms(A, "2026-10-14T10:00:00Z", "Uno", direzione="ramo")], []), export(direzione="ramo")]
    yield "content-without-a-remote-no-commit-link", "TestContenuto.test_senza_remote_il_commit_resta_senza_link", \
        [*setup(), export(links={"owner": None, "repo": None, "remote": None})]
    yield "content-no-credential-of-the-remote", "TestContenuto.test_nessuna_credenziale_del_remote", \
        [*setup(), export(links={"owner": None, "repo": None, "remote": "<git>"})]

    yield "decisions-pointers-by-day-on-the-day-s-last-milestone", \
        "TestDecisioni.test_puntatori_per_giorno_sull_ultima_milestone_del_giorno", [*setup(), *DECISIONS, export()]
    yield "decisions-not-copied", "TestDecisioni.test_non_copia_il_testo_delle_decisioni", [*setup(), *DECISIONS, export()]
    yield "decisions-after-the-last-milestone", "TestDecisioni.test_voci_dopo_l_ultima_milestone", \
        [*setup(), *DECISIONS, export(), export(al="2026-10-15")]
    yield "decisions-an-entry-moved-to-the-archive", \
        "TestDecisioni.test_voce_spostata_nell_archivio_si_esporta_per_il_suo_giorno", \
        [*setup(), *DECISIONS,
         write("project/.regia/decisioni.md", "# Decisioni\n\nVoci fino al 2026-10-14 in `.regia/decisioni-2026-10.md`.\n\n"
                                              "- 2026-10-15 · tre · perché\n"),
         write("project/.regia/decisioni-2026-10.md",
               "# Archivio\n- 2026-10-14 · una · perché · tu\n- 2026-10-14 · due · perché · tu\n"), export()]
    yield "decisions-without-files-no-pointer", "TestDecisioni.test_senza_file_di_decisioni_nessun_puntatore", \
        [*setup(), *DECISIONS, {"op": "remove", "path": "project/.regia/decisioni.md"},
         {"op": "remove", "path": "project/.regia/journal/decisioni-2026-10-14.md"}, export()]

    yield "filters-a-period-with-an-inclusive-date", "TestFiltri.test_periodo_con_data_inclusiva", \
        [*setup(), export(dal="2026-10-15", al="2026-10-15")]
    yield "filters-a-direction", "TestFiltri.test_direzione", [*setup(), export(direzione="variante")]
    yield "filters-the-main-direction-and-an-unknown-one", "TestFiltri.test_direzione_principale_e_sconosciuta", \
        [*setup(), export(direzione="principale"), export(direzione="boh")]
    yield "filters-a-date-not-valid", "TestFiltri.test_data_non_valida", [*setup(), export(dal="ieri")]
    yield "filters-an-empty-filter-says-so", "TestFiltri.test_filtro_vuoto_dichiara_che_non_c_e_nulla", \
        [*setup(), export(dal="2027-01-01")]
    yield "filters-an-empty-store-is-an-error", "TestFiltri.test_store_vuoto_e_un_errore", [*setup([], []), export()]

    yield "determinism-two-exports-are-the-same-bytes", \
        "TestDeterminismo.test_due_esportazioni_sono_identiche_byte_per_byte", [*setup(), export(), export()]
    reversed_lines = "\n".join(reversed([json.dumps(m) for m in BASE_MILESTONES])) + "\n"
    yield "determinism-the-order-of-the-file-s-lines-does-not-count", \
        "TestDeterminismo.test_l_ordine_delle_righe_del_file_non_conta", \
        [*setup(), export(), write("project/.regia/moviola/milestones.jsonl", reversed_lines), export()]
    yield "determinism-read-only", "TestDeterminismo.test_sola_lettura_dello_store", [*setup(), export()]

    yield "cli-on-stdout", "TestCli.test_su_stdout", \
        [*setup(), REGISTRY, command("esporta", "--progetto", "prova", "--registro", "<root>/registro.json")]
    yield "cli-output-to-a-file-and-its-summary", "TestCli.test_uscita_su_file_e_riepilogo", \
        [*setup(), REGISTRY, command("esporta", "--progetto", "prova", "--registro", "<root>/registro.json",
                                     "--direzione", "variante", "--uscita", "<root>/uscita/storia.md")]
    yield "cli-a-folder-without-the-registry", "TestCli.test_cartella_senza_registro", \
        [*setup(), command("esporta", "--progetto", "prova", "--cartella", "<root>/project", "--dal", "2026-10-16")]
    yield "cli-an-expected-error-exits-1", "TestCli.test_errore_atteso_exit_1", \
        [*setup(), REGISTRY, command("esporta", "--progetto", "prova", "--registro", "<root>/registro.json",
                                     "--direzione", "boh")]

    # ------------------------------------------------------------ this port's own cases
    not_paths = ["https://example.com/r.md", "python tools/x.py --a", "~/note/r.md", "<nome>/r.md",
                 "{archivio}/r.md", "{dati}/x.json", ".regia/report"]
    yield "own-references-that-are-not-paths", own, \
        [*setup([ms(A, "2026-10-14T10:00:00Z", "Uno", report=not_paths)], []), export()]
    process = ms(A, "2026-10-14T10:00:00Z", "Con processo", genitori=["01TESTFUORI" + "0" * 15])
    process["processo"] = {"round": 2, "controlli": ["test", "revisione"], "difetti": {"trovati": 3, "chiusi": 2}}
    only_closed = ms(B, "2026-10-15T10:00:00Z", "Solo chiusi", genitori=[A])
    only_closed["processo"] = {"round": None, "controlli": [], "difetti": {"trovati": None, "chiusi": 1}}
    only_closed["snapshot"] = ""
    found = ms(C, "2026-10-16T10:00:00Z", "Solo trovati", genitori=[B])
    found["processo"] = {"round": None, "controlli": [], "difetti": {"trovati": 4, "chiusi": None}}
    yield "own-process-snapshot-and-parents-outside-the-store", own, \
        [*setup([process, only_closed, found], [direzione("orfana", "Senza apertura", "01TESTNESSUNA" + "0" * 13)]),
         export(), export(direzione="orfana")]
    yield "own-indented-entries-and-a-file-with-crlf", own, \
        [*setup(),
         write("project/.regia/decisioni.md", "# Decisioni\n\n  - 2026-10-14 · rientrata · perché\n\t- 2026-10-15 · col tab · perché\n"
                                              "-  2026-10-15 · due spazi · non conta\n- 2026-10-16 · piena · perché\n"),
         write("project/.regia/journal/note.md", "# n\r\n\r\n- 2026-10-15 · con crlf · perché\r\n   - 2026-10-20 · dopo · perché\r\n"),
         export()]
    long = "Un titolo molto lungo " * 12
    titled = ms(A, "2026-10-14T10:00:00Z", long + "\n con a capo\t e   spazi")
    titled["processo"] = {"round": 1, "controlli": ["controllo " * 22, "breve"], "difetti": {"trovati": None, "chiusi": None}}
    yield "own-titles-and-checks-past-two-hundred-characters", own, \
        [*setup([titled, ms(B, "2026-10-15T10:00:00Z", "Due", direzione="lunga", genitori=[A])],
                [direzione("lunga", "Una direzione dal nome lungo " * 9, A, motivo="Un motivo\nsu due righe")]),
         export()]
    yield "cli-own-no-milestone-exits-1", own, \
        [*setup([], []), command("esporta", "--progetto", "prova", "--cartella", "<root>/project")]
    yield "cli-own-an-unknown-project", own, \
        [*setup(), REGISTRY, command("esporta", "--progetto", "ignoto", "--registro", "<root>/registro.json")]
    yield "cli-own-a-folder-that-is-not-there", own, \
        [*setup(), command("esporta", "--progetto", "prova", "--cartella", "<root>/altrove")]


# ---------------------------------------------------------------- running a case
class Case:
    def __init__(self, root):
        self.root = root
        self.project = root / "project"
        self.head = None

    def text(self, text):
        """`<root>` and the first commit's hash in a step's text."""
        text = text.replace("<root>", self.root.as_posix())
        return text.replace(HEAD, self.head) if self.head else text

    def said(self, text):
        """A recorded text: the case's folder as `<root>`, both ways it is written."""
        for form in (str(self.root), self.root.as_posix()):
            text = text.replace(form, "<root>")
        return text

    def run(self, step):
        op = step["op"]
        if op == "git_init":
            for sub in ("report", "journal", "moviola/snapshot"):
                (self.project / ".regia" / sub).mkdir(parents=True, exist_ok=True)
            git(self.project, "init", "-q")
            git(self.project, "remote", "add", "origin", REMOTE)
            (self.project / "a.txt").write_text("a", encoding="utf-8")
            git(self.project, "add", "-A")
            git(self.project, "commit", "-q", "-m", "c", when=FIRST_COMMIT)
            self.head = git(self.project, "rev-parse", "HEAD")
            return self.head
        if op == "write":
            path = self.root / step["path"]
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(self.text(step["text"]).encode("utf-8"))
            return None
        if op == "remove":
            (self.root / step["path"]).unlink()
            return None
        if op == "export":
            links = step["links"]
            config = {k: links[k] for k in ("owner", "repo") if links[k]}
            remote = links["remote"]
            rimandi = Rimandi(self.project, config=config) if remote == "<git>" else \
                Rimandi(self.project, config=config, remote=remote or False)
            try:
                return {"text": self.said(esporta.esporta("prova", self.project, rimandi=rimandi, **step["args"]))}
            except ErroreMoviola as error:
                return {"error": self.said(str(error))}
        if op == "command":
            out, err = io.StringIO(), io.StringIO()
            env = {"REGIA_HOME": str(self.root / "home"), "REGIA_RUNTIME": str(self.root / "runtime")}
            with redirect_stdout(out), redirect_stderr(err), mock.patch.dict(os.environ, env):
                os.environ.pop("MOVIOLA_PROGETTI", None)
                code = cli.main([self.text(arg) for arg in step["argv"]])
            files = {}
            for path in sorted((self.root / "uscita").rglob("*")) if (self.root / "uscita").is_dir() else []:
                files[path.relative_to(self.root).as_posix()] = path.read_text(encoding="utf-8")
            return {"exit": code, "stdout": self.said(out.getvalue()), "stderr": self.said(err.getvalue()), "files": files}
        raise ValueError(op)


def main():
    work = Path(sys.argv[1]).resolve()
    out, head = [], None
    for name, origin, steps in cases():
        root = work / name
        if root.exists():
            remove(root)
        root.mkdir(parents=True)
        case = Case(root)
        recorded = []
        for step in steps:
            result = case.run(step)
            if step["op"] in ("git_init", "export", "command"):
                recorded.append({**step, "expected": result})
            else:
                recorded.append(step)
        head = case.head or head
        out.append({"name": name, "from": origin, "steps": recorded})
    print(json.dumps({"head": head, "cases": out}, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()

"""Dev only: the vectors of the six checks on a dossier's and a product's files (#894), written by hand.

The checks are `report_campi`, `credenziale_in_prove` and the four of the harness files of `tools/controlli.py`. The
cases are those of the prototype's own tests (`test_report_campi.py`, `test_credenziale_in_prove.py`,
`test_harness_controlli.py`), each made again here with invented texts: nothing is copied from them, and no value
here is a credential. A value that looks like one is written in pieces, `{"$bytes": [[piece, count], ...]}` (latin-1
text, each piece repeated `count` times), so that no scanner of the repo reads a prefix and its tail together. The
callable `esiste` of the harness checks is `{"$exists": [path, ...]}`: the relative paths it says exist.

    python -I checks_files_vectors.py --out ../tests/checks/dossier_files.json

`checks_oracle.py` replays them on the prototype for the golden; `tests/checks_vectors.rs` on the port.
"""
import argparse
import json
from pathlib import Path

PROJECT = "p"
NAME = "2026-12-01-42-prova.md"
ALWAYS = {"task": "42", "riassunto": '"Ho scritto il modulo, ho visto due casi, resta il terzo."', "round": "1",
          "sottoagenti": "0"}
BY_TYPE = {
    "done": {"resta": "nessuno"},
    "gate": {"stop_reason": "decision_needed", "domanda": '"Prima X o Y?"', "opzioni": '["X: subito", "Y: dopo"]',
             "consiglio": '"X, costa meno"', "se_silenzio": "fermo"},
    "failed": {"stop_reason": "runtime_error", "causa": '"la build si ferma"', "ripresa": '"rilanciare la build"'},
    "proposal": {"relazione": "consecutiva", "bozza_spec": '"una spec breve"'},
}
STOP_REASONS = ("runtime_error", "blocked", "budget_exhausted", "falsified", "stop_rule", "no_viable_branch",
                "decision_needed", "objective_met", "other")
vectors = []


def call(fn, **args):
    vectors.append({"fn": fn, "args": args})


# ---------- report-campi ----------

def fields(kind, /, **changes):
    """The fields of a valid report of `kind`; a change to None removes the field, any other sets it."""
    out = {"tipo": kind, **ALWAYS, **BY_TYPE[kind]}
    for key, value in changes.items():
        if value is None:
            out.pop(key, None)
        else:
            out[key] = value
    return out


def report(campi, eol="\n", body="\n\n# Un titolo\n\nIl corpo.\n", extra=""):
    lines = ["---"] + [f"{k}: {v}" if v != "" else f"{k}:" for k, v in campi.items()]
    if extra:
        lines += extra.split("\n")
    lines.append("---")
    return eol.join(lines) + body.replace("\n", eol)


def reports(*texts, names=None):
    names = names or [f"2026-12-0{i + 1}-{40 + i}-caso.md" for i in range(len(texts))]
    return [[n, t] for n, t in zip(names, texts)]


def campi(texts, names=None, dal=None):
    call("report_campi", report=reports(*texts, names=names) if names or len(texts) != 1 else [[NAME, texts[0]]],
         progetto=PROJECT, dal=dal)


campi([report(fields(k)) for k in BY_TYPE])
for key in ("tipo", "task", "riassunto", "round", "sottoagenti"):
    campi([report(fields("done", **{key: None}))])
for kind, own in BY_TYPE.items():
    for key in own:
        campi([report(fields(kind, **{key: None}))])
campi([report(fields("done", resta=""), extra='  - "V1: rileggere il terzo caso → ?"')])
for kind in BY_TYPE:
    campi([report(fields(kind, stop_reason=None))])
for kind in ("gate", "failed"):
    campi([report(fields(kind, stop_reason="boh"))])
    campi([report(fields(kind, stop_reason="un motivo che non sta nella lista dei valori del contratto"))])
    campi([report(fields(kind, stop_reason='"Blocked"'))])
campi([report(fields("gate", stop_reason=r)) for r in STOP_REASONS])
campi([report(fields("failed", stop_reason=f'"{STOP_REASONS[1]}"')), report(fields("gate", stop_reason=f"'{STOP_REASONS[3]}'"))])
campi([report(fields("gate", domanda=None, opzioni=None, consiglio=None, se_silenzio=None))])
campi([report(fields("done", stop_reason=None, causa=None)), report(fields("proposal", resta=None))])
campi([report(fields("done", sessione="", branch="null", worktree="~", controlli="[]", prove="{}", modello=""))])
campi([report(fields("done", resta=""), extra="  - una riga in prosa senza forma\n  - V2 senza virgolette")])
for empty in ("", "null", "~", "[]", "{}", '""'):
    campi([report(fields("done", riassunto=empty))])
campi([report(fields("done", sottoagenti="0", round="0"))])
campi([report(fields("gate", stop_reason="blocked # un commento"))])
campi([report(fields("done", tipo="done # una nota", resta="nessuno # davvero"))])
# The case of #509: `esito` where `tipo` belongs.
campi([report({"esito": "done", **ALWAYS, "resta": "nessuno"})])
campi([report(fields("gate", tipo=None, stop_reason=None, round=None))])
campi([report(fields("done", tipo="concluso"))])
campi([report(fields("done", tipo="una parola " * 30))])
campi([report(fields("done", tipo="")).replace("tipo:\n", "tipo:\n  - done\n", 1)])
# Reading the front matter.
campi([report(fields("done"), eol="\r\n")])
campi(["\ufeff" + report(fields("gate"), eol="\r\n")])
campi([report(fields("done", riassunto='"Fatto: due cose; resta: una."')), report(fields("done", riassunto="'Fatto: due cose'"))])
campi([report(fields("done", riassunto='"una frase\n  che va a capo"'))])
campi([report(fields("done", riassunto="una frase\n  che va a capo senza virgolette"))])
campi([report(fields("done", riassunto="prima\n  poi: dopo"))])
for text in ("# Un titolo\n\nSolo corpo.\n", "- esito: done\n- task: 42\n\n## Corpo\n", "", "\n---\ntipo: done\n---\n"):
    campi([text])
campi(["---\ntipo: done\ntask: 42\n\nUn corpo senza chiusura.\n"])
for line in ("riassunto: Ho scritto: tre righe", 'riassunto: "mai chiuse', 'riassunto: "ha "virgolette" dentro"',
             'opzioni: ["A", "B"', 'worktree: "C:\\Utenti\\x\\y"', "una riga qualunque", "round: 2", "modello: `uno`",
             "modello: @uno", 'riassunto: "finisce con \\"', 'riassunto: "finisce\\', 'riassunto: "un \\x4 corto"',
             'riassunto: "un \\u00e8 giusto"', "riassunto: 'l''apice doppio'", "opzioni: [A, B]", "opzioni: {a: 1",
             "tipo:done", "riassunto: '", 'riassunto: "a" # nota', "riassunto: |", "riassunto: >\n  testo piegato"):
    key = line.split(":")[0]
    campi([report(fields("done", **({key: None} if key in ("riassunto", "opzioni", "tipo") else {})), extra=line)])
campi(["---\n  rientro\ntipo: done\n---\n"])
campi(["---\n- tipo: done\ntask: 42\n---\n"])
campi([report(fields("done"), extra="controlli:\n  - tipo: test\n    esito: ok\n  - nota: va bene")])
campi([report(fields("done"), extra='controlli:\n  - tipo: "x" y')])
campi([report(fields("done"), extra='controlli:\n  - "chiuso" dopo')])
campi([report(fields("done"), extra="controlli:\n  - [a, b")])
for line in ('worktree: "C:/Utenti/x/y"', "worktree: 'C:\\Utenti\\x\\y'", "worktree: ~/lavoro/x"):
    campi([report(fields("done"), extra=line)])
# Old and new reports: the date of the name.
broken = "---\ntipo: done\n"
campi([broken], names=["2026-11-25-41-vecchio.md"])
campi([broken], names=["2026-11-26-41-primo.md"])
campi([broken], names=["2026-11-27-41-dopo.md"], dal="2026-11-28")
campi([broken], names=["2026-11-20-41-prima.md"], dal="2026-11-20")
campi([broken, broken], names=["nota-senza-data.md", "2026-12-xx-41-strano.md"])
campi([broken, report(fields("done", round=None)), broken, report(fields("gate"))],
      names=["2026-12-03-45-c.md", "2026-12-01-43-a.md", "2026-10-01-40-vecchio.md", "2026-12-02-44-b.md"])
call("report_campi", report=[], progetto=PROJECT, dal=None)


# ---------- credenziale-in-prove ----------

def B(*pieces):
    """Bytes in pieces: each piece a latin-1 text, or (text, count)."""
    return {"$bytes": [[p, 1] if isinstance(p, str) else [p[0], p[1]] for p in pieces]}


def prove(*files):
    call("credenziale_in_prove", prove=[[path, data] for path, data in files], progetto=PROJECT)


PLAIN = B("un testo qualunque\n")
P = ".regia/prove/7/"
for name in ("chiave.pem", "server.key", "id_rsa", "id_rsa.pub", "cert.pfx", "credentials", "credentials.json", ".netrc",
             "token", "token.txt", "tokens.json", "tokenizer.py"):
    prove((P + name, PLAIN))
prove((P + "CHIAVE.PEM", PLAIN), (P + "Token.TXT", PLAIN), (P + "ID_RSA", PLAIN), (".regia\\prove\\7\\token.txt", PLAIN))
prove((P + "token/nota.txt", PLAIN), (P + "x.pem.d/a.txt", PLAIN), (P + "credentials/b.md", PLAIN))
prove((P + "mio-token.txt", PLAIN), (P + "notoken.txt", PLAIN), (P + "il_token.md", PLAIN))
prove((P + "nota.md", PLAIN), (P + "pem.txt", PLAIN), (P + "key.md", PLAIN), (P + "chiave.pem.txt", PLAIN),
      (P + "credential.txt", PLAIN), (P + "netrc", PLAIN), (P + "a.keys", PLAIN))
GH = ("gh", "p_")
for data in (
        B("-----BEGIN RSA ", "PRIVATE KEY-----\nMIIB\n"), B("-----BEGIN ", "PRIVATE KEY-----"),
        B("-----BEGIN OPENSSH ", "PRIVATE KEY-----"), B("-----BEGIN ENCRYPTED ", "PRIVATE KEY-----"),
        B("valore: ", *GH, ("A", 20), "\n"), B("gh", "o_", ("b", 30)), B("github", "_pat_", ("C1_", 10)),
        B("s", "k-", ("d", 20)), B("s", "k-proj-", ("E9", 12)), B("xo", "xb-", ("1", 10)), B("xo", "xp-", ("f-", 6)),
        B("AK", "IA", ("Q7", 8)), B("AK", "IA", ("Q7", 8), "_coda"), B("chiave=AK", "IA", ("Z", 16), " fine")):
    prove((P + "nota.txt", data))
prove((P + "nota.txt", B("in mezzo alla riga ", *GH, ("x", 25), " e poi altro")), (P + "altra.txt", B(*GH, ("Y", 21))))
for data in (B("task-force e disk-usage\n"), B("s", "k-learn"), B("AK", "IA"), B(*GH, ("A", 19)), B("xo", "xb-", ("1", 9)),
             B("-----BEGIN PUBLIC KEY-----"), B("-----BEGIN  ", "PRIVATE KEY-----"), B("-----begin ", "private key-----"),
             B("github", "_pat_", ("a", 19)), B("AK", "IA", ("Q", 15)), B("gh", "o_", ("b", 19))):
    prove((P + "nota.txt", data))
for data in (B("x", *GH, ("A", 22)), B("_", *GH, ("A", 22)), B("9", *GH, ("A", 22)), B("-", *GH, ("A", 22)),
             B("1AK", "IA", ("Q", 16)), B("AK", "IA", ("Q", 17)), B("AK", "IA", ("Q", 16), "a"), B("my-s", "k-", ("d", 22)),
             B("a_s", "k-", ("d", 22)), B("axo", "xb-", ("1", 12)), B("_xo", "xb-", ("1", 12)), B("_AK", "IA", ("Q", 16)),
             B(".s", "k-", ("d", 22)), B("é", *GH, ("A", 22)), B("\xc3\xa9", *GH, ("A", 22))):
    prove((P + "nota.txt", data))
prove((P + "token.txt", B("s", "k-", ("d", 24))))
prove((P + "nota.txt", B("s", "k-", ("d", 24), " poi ", *GH, ("A", 24), " poi -----BEGIN ", "PRIVATE KEY-----")))
prove((P + "b.txt", B("s", "k-", ("d", 24))), (P + "a.pem", PLAIN), (P + "c.txt", PLAIN))
prove()
prove((P + "dati.bin", B("\x00\x01", *GH, ("A", 24))))
prove((P + "cert.pfx", B("\x00\x01binario")))
prove((P + "nota.txt", B(("a", 8192), "\x00", *GH, ("A", 24))))
prove((P + "nota.txt", B(("a", 8191), "\x00", *GH, ("A", 24))))
prove((P + "nota.txt", B(("a", 999_969), "\n", *GH, ("B", 24))))
prove((P + "nota.txt", B(("a", 999_999), "\n", *GH, ("B", 24))))
prove((P + "nota.txt", B(("a", 999_989), "\n", *GH, ("B", 24))))
prove((P + "token.txt", None), (P + "nota.txt", None))
prove((P + "nota.txt", B("\xff\xfe ", *GH, ("A", 24))), (P + "altra.txt", B("\xff\xfe\x80")))


# ---------- harness: AGENTS.md and CLAUDE.md ----------

def exists(*paths):
    return {"$exists": list(paths)}


AGENTS = "# Il dossier di prova\n\nIl piano sta nel tracker; lo stato in `.regia/stato.md`.\n"


def dossier(agents, claude, esiste=None):
    call("harness_dossier", agents=agents, claude=claude, esiste=esiste or exists(".regia/stato.md"), progetto=PROJECT)


dossier(None, "@AGENTS.md\n")
dossier(AGENTS, None)
dossier(None, None)
for claude in ("# Istruzioni\n@AGENTS.md\n", "@AGENTS.md\nAltre righe\n", "@agents.md\n", "", "   \n", "@AGENTS.md\u2028altro",
               "Leggi " + "molte parole " * 20 + "\n"):
    dossier(AGENTS, claude)
for claude in ("@AGENTS.md  \r\n\n", "\ufeff@AGENTS.md\n", "  @AGENTS.md", "@AGENTS.md\r", "@AGENTS.md\ufe0f", "\n\n@AGENTS.md\n\n"):
    dossier(AGENTS, claude)
CITED = ("# Regole\n\n- Il piano: `docs/piano.md` e `docs/piano.md:12`.\n- Gli strumenti: `tools/`, `src/main.rs:3-9`.\n"
         "- Due volte `a/b.md` e `a/b.md` nella stessa riga.\n- Ancora `a/b.md` qui.\n")
dossier(CITED, "@AGENTS.md\n", exists("docs/piano.md"))
dossier(CITED, "@AGENTS.md\n", exists("docs/piano.md", "tools", "src/main.rs", "a/b.md"))
dossier(None, "@AGENTS.md\n", exists())
REAL = ("Veri: `AGENTS.md` `docs/a.md` `src/` `x/y.rs:12` `./a/b.py` `a//c.md` `a/./d.md` `a/../e.md` `.github/workflows/ci.yml`"
        " `Cargo.lock` `file.PY` `x.tex` `x.ipynb` `x.sha256` `docs/città.md` `cartella/` ``f/g.md``\n")
NOT = ("Non percorsi: `npm ci` `{{X}}/a.md` `<N>.md` `*.md` `a=b.md` `chiave:valore.md` `/abs/a.md` `-flag.md` `https://x.y/a.md`"
       " `../out.md` `..` `.` `node_modules` `owner/repo` `C:\\x\\a.md` `~/a.md` `$HOME/a.md` `a,b.md` `a;b.md` `#1.md` `!x.md`"
       " `a'b.md` `(a).md` `[a].md` `@a.md` `a|b.md` `a?.md` `a\u00a0b.md` `.env` `.gitignore` `x.ignota` `x.tar.gz` `Makefile`"
       " `a/Makefile` `a/b.` ` ` `\"q\".md`\n")
dossier(REAL, "@AGENTS.md\n", exists())
dossier(NOT, "@AGENTS.md\n", exists())
dossier("Prima `a/uno.md`\n```\n`a/due.md`\n```\n> citata `a/tre.md`\n~~~~\n`a/quattro.md`\n~~~\n`a/cinque.md`\n~~~~\n`a/sei.md`\n",
        "@AGENTS.md\n", exists())
dossier("Prima `a/uno.md`\n```\n`a/due.md`\nmai chiusa `a/tre.md`\n", "@AGENTS.md\n", exists())
dossier("  ```\n`a/dentro.md`\n  ```\nfuori `a/fuori.md`\n", "@AGENTS.md\n", exists())


def product(repo, agents, esiste=(), ultimo=None, coincide=False, decisioni=None, n=1):
    call("harness_prodotto", prodotto={"repo": repo, "agents": agents, "esiste": exists(*esiste), "ultimo_commit": ultimo,
                                       "coincide": coincide}, progetto=PROJECT, decisioni=decisioni, n_prodotti=n)


PA = "# Il prodotto\n\nLe regole: `src/lib.rs`, `docs/regole.md`.\n"
D = ".regia/decisioni.md"
CASE_A = [[D, "# Decisioni\n\n- 2026-10-02 · una scelta vecchia sul piano\n- 2026-11-20 · Decisione DEC-007: si riconferma la "
              "riga di `AGENTS.md:12` sui test lenti; resta com'è.\n"]]
product("esempio/motore", None)
product("esempio/motore", None, decisioni=CASE_A, ultimo="2026-11-10")
product("esempio/motore", PA, esiste=("src/lib.rs",))
product("esempio/motore", PA, esiste=("src/lib.rs", "docs/regole.md"), ultimo="2026-11-10", decisioni=CASE_A)
product("esempio/motore", PA, esiste=("src/lib.rs", "docs/regole.md"), ultimo="2026-11-21", decisioni=CASE_A)
product("esempio/motore", PA, esiste=("src/lib.rs", "docs/regole.md"), ultimo="2026-11-20", decisioni=CASE_A)
product("esempio/motore", PA, esiste=("src/lib.rs", "docs/regole.md"), ultimo="2026-11-10", decisioni=CASE_A, n=2)
BY_NAME = [[D, "- 2026-11-20 · Per motore vale una regola nuova: niente rete nei test.\n"
               "- 2026-11-21 · Per MOTORE il divieto di scrivere in tmp.\n"
               "- 2026-11-22 · Il motore-2 cambia la policy dei log.\n"
               "- 2026-11-23 · Su motore niente di nuovo, solo un appunto.\n"]]
for n in (1, 2):
    product("esempio/motore", PA, esiste=("src/lib.rs", "docs/regole.md"), ultimo="2026-11-01", decisioni=BY_NAME, n=n)
product("esempio/motore-2", PA, esiste=("src/lib.rs", "docs/regole.md"), ultimo="2026-11-01", decisioni=BY_NAME, n=2)
MANY = [[D, "- 2026-11-12 · motore: d’ora in poi i test girano in parallelo.\n- 2026-11-15 · motore: vietato il push forzato.\n"
            "- 2026-11-15 · motore: gli INVARIANTI del formato restano.\n- 2026-11-14 · motore: non più la vecchia cartella.\n"
            "- 2026-11-09 · motore: una regola prima del commit.\n"]]
product("esempio/motore", PA, esiste=("src/lib.rs", "docs/regole.md"), ultimo="2026-11-10", decisioni=MANY, n=3)
product("esempio/motore", PA, esiste=("src/lib.rs", "docs/regole.md"), ultimo=None, decisioni=MANY, n=3)
product("esempio/motore", PA, esiste=("src/lib.rs", "docs/regole.md"), ultimo="2026-11-10", decisioni=None, n=3)
ARCHIVE = [[".regia/decisioni-2026-10.md", "- 2026-10-30 · motore: una regola che sostituisce la vecchia.\n"],
           [D, "# Riassunto\n\nmotore: una regola senza data.\n\n- 2026-11-02 · un appunto senza parole di regola\n"]]
product("esempio/motore", PA, esiste=("src/lib.rs", "docs/regole.md"), ultimo="2026-10-20", decisioni=ARCHIVE, n=2)
LONG = [[D, "- 2026-11-20 · motore: una voce che va a capo\n  e sulla seconda riga dice regola nuova.\n"
            "* un altro punto che chiude la voce, con la policy\n- 2026-11-21 · motore: un'altra voce\n# Un titolo con la regola\n"
            "- 2026-11-22 · motore senza una parola\n  - un figlio con un vincolo\n- 2026-11-23 senza punto: motore e regola\n"]]
product("esempio/motore", PA, esiste=("src/lib.rs", "docs/regole.md"), ultimo="2026-11-01", decisioni=LONG, n=2)
product("esempio/motore", None, coincide=True, ultimo="2026-11-01", decisioni=CASE_A)
product("esempio/motore", PA, coincide=True)
for word in ("le regole cambiano", "un regolare appunto", "ignoriamo il vecchio", "da ora così", "il vincolo dei tempi",
             "una decisione presa", "le decisioni prese", "la Decisione: sì", "un invariante", "DEC-12 conferma", "la policy",
             "sostituisce", "riconfermato", "vietano", "un appunto", "regola", "una regolamentazione"):
    product("esempio/motore", PA, esiste=("src/lib.rs", "docs/regole.md"), ultimo="2026-11-01",
            decisioni=[[D, f"- 2026-11-20 · motore: {word}\n"]], n=2)


# ---------- the check of a project, with the six ----------

THRESHOLDS = {"inbox_giorni": 7, "approvato_giorni": 21, "in_corso_fermo_giorni": 3, "finestra_commenti_giorni": 14,
              "max_voci_brief": 10, "decisioni_tetto_caratteri": 30000}
NOW = {"$datetime": "2026-12-10T12:00:00+00:00"}


def project(**args):
    base = {"progetto": PROJECT, "adesso": NOW, "soglie": THRESHOLDS, "aperte": {}, "stato": None,
            "solo_aperte_tolte": False, "campo_progetto": False}
    call("controlla_progetto", **{**base, **args})


OVER = [[D, {"$runs": [["- 2026-11-20 · motore: una regola nuova\n", 1], ["parola ", 4300]]}]]
HARNESS = {"dossier": {"agents": "Vedi `manca/qui.md`.\n", "claude": "altro\n", "esiste": exists()},
           "prodotti": [{"repo": "esempio/motore", "agents": PA, "esiste": exists(), "ultimo_commit": "2026-11-01", "coincide": False},
                        {"repo": "esempio/vuoto", "agents": None, "esiste": exists(), "ultimo_commit": None, "coincide": False}]}
project(prove=[[P + "token.txt", PLAIN]], harness=HARNESS, decisioni=OVER, dispatch_orca=[],
        assoluto={"report": [["2026-12-01-42-x.md", "---\ntipo: done\n---\nVedi C:\\Utenti\\x\\a.md\n"]], "decisioni": None})
project(harness=HARNESS, assoluto={"report": [], "decisioni": OVER})
project(harness={"dossier": None, "prodotti": HARNESS["prodotti"]})
project(harness={"dossier": HARNESS["dossier"], "prodotti": []}, prove=[])
project(prove=[[P + "a.pem", PLAIN]], harness=None, assoluto=None)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True)
    a = parser.parse_args()
    text = json.dumps(vectors, ensure_ascii=False, indent=1)
    for tail in ("p_" + "A" * 20, "k-" + "d" * 20, "IA" + "Q" * 16):
        assert tail not in text, "a credential-like value written whole"
    Path(a.out).write_text(text + "\n", encoding="utf-8", newline="\n")
    print(f"{len(vectors)} vectors")


if __name__ == "__main__":
    main()

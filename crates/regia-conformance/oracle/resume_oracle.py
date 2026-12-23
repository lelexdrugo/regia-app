"""Dev only: the prototype's resume of the suspended sessions on a copy of the state, the Python side of
`tests/controller_resume_cross.rs` (#576): the message the Rust controller sent to a session of the app, read from
the steps registry by the prototype's own `_sospese` and `_ripresa_orca`. It loads the dossier's
`tools/controller.py` and changes nothing there. Nothing is sent: the prototype's `invia` is a fake that counts its
calls, from a fixed sender. No session is resumed: `riprendi` is a fake too. It refuses the live state folder.

    python -X utf8 -I -B resume_oracle.py --dossier <dossier> --dir <folder> --at <instant> [--at <instant>]...

One tick of the resume at each instant given (ISO, in order). One JSON line on stdout: the messages the prototype
asked to send, each tick's decision and its list of messages, the records' messages after the last tick, and the
sessions to resume by hand with their reason.
"""
import argparse
import json
import os
import sys
from datetime import datetime
from pathlib import Path


def live_folders():
    """The folders a real installation uses, whatever REGIA_RUNTIME says."""
    out = []
    for var, parts in (("LOCALAPPDATA", ()), ("XDG_STATE_HOME", ()), ("USERPROFILE", ("AppData", "Local")),
                       ("HOME", ("AppData", "Local")), ("HOME", (".local", "state")),
                       ("USERPROFILE", (".local", "state"))):
        value = os.environ.get(var)
        if value:
            out.append(Path(value, *parts, "regia"))
    return out


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--dossier", required=True)
    parser.add_argument("--dir", required=True)
    parser.add_argument("--at", action="append", required=True)
    a = parser.parse_args()
    folder = Path(a.dir).resolve()
    if any(folder == live.resolve() for live in live_folders()):
        print(json.dumps({"error": "the live state folder"}), flush=True)
        return 1
    os.environ["REGIA_RUNTIME"] = str(folder)
    sys.path.insert(0, str(Path(a.dossier) / "tools"))
    import controller as C  # noqa: E402
    import runtime  # noqa: E402

    sent = []

    def invia(canale, mittente):
        sent.append([canale["canale"], canale["a"], mittente])
        return {"messaggio": "python-msg"}

    def riprendi(*args, **kw):
        raise AssertionError("the prototype resumed a session of the app")

    ctl = C.Controller(C._parse(["--una-volta", "--lancio", "finto"]), runtime, cartelle=lambda: {}, invia=invia,
                       mittente="oracle-sender", riprendi=riprendi, cerca_orca=lambda percorso, runner=None: {},
                       optin={"sessioni": [], "cartelle": []},
                       politica={"agente": "claude", "modello": "opus", "effort": "high", "fonte": "oracle"})
    ctl.prendi_lock()
    try:
        ticks = []
        for at in a.at:
            t0 = datetime.fromisoformat(at.replace("Z", "+00:00")).timestamp()
            rec = {}
            ctl._sospese(rec, t0)
            ticks.append({"decisione": rec.get("decisione"), "nudge": rec.get("nudge", [])})
        records = {key: r.get("nudge", []) for key, r in ctl.record.items()}
        voices = [{"sessione": v.get("sessione"), "motivo": v.get("motivo")} for v in ctl.da_riprendere]
    finally:
        ctl.rilascia_lock()
    print(json.dumps({"sent": sent, "ticks": ticks, "records": records, "voices": voices}), flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())

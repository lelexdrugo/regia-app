"""Dev only: the prototype's probe of Claude's accounts (#804 of the dossier) and its budget gate on the synthetic cases
of `fixtures/budget/accounts/table.json`, for the judge of #898 (`tests/budget_accounts.rs`). It loads `tools/usage.py`,
`tools/runtime.py` and `tools/precheck.py` from the dossier and changes nothing there:

- each case's folders are written under `--dir`, a folder under `target/`, with the case's canary tokens;
- in `usage`, `time.time` answers the table's instant and `datetime` is UTC at that instant, as `budget_oracle.py` has it;
- `urllib.request.urlopen` answers each token from the case's answers, or raises the HTTP error the case names, so the
  prototype's own `_get_json` reads it: no endpoint is ever asked;
- the gate is `precheck.controlla_budget` at the table's threshold, after `runtime.sonda_cache` stored the reading, in a
  state folder of the case.

    python -I budget_accounts_record.py --dossier <dossier at a commit> --dir <folder under target/> [--check]

It writes `fixtures/budget/accounts/python.json` with the oracle's commit; with `--check` it compares with that file
instead, and exits 1 on a difference. `--read-cache <state folder>` prints instead Claude's reading as the prototype's
cache gives it from that folder, with no probe (the cache written by the product, read by the prototype).
"""
import argparse
import datetime as _datetime
import importlib.util
import io
import json
import os
import subprocess
import sys
import types
import urllib.error
import urllib.request
from pathlib import Path

sys.dont_write_bytecode = True

ROOT = Path(__file__).resolve().parents[3]
TABLE = ROOT / "fixtures" / "budget" / "accounts" / "table.json"
OUTPUT = ROOT / "fixtures" / "budget" / "accounts" / "python.json"
_UTC = _datetime.timezone.utc
_REAL = _datetime.datetime
TEST_VARIABLES = ("REGIA_CLAUDE_CREDENTIALS", "REGIA_CLAUDE_CARTELLE", "REGIA_ORCA_DATI", "CLAUDE_CONFIG_DIR",
                  "REGIA_CODEX_AUTH")


def fixed_datetime(now):
    class Fixed(_REAL):
        @classmethod
        def now(cls, tz=None):
            moment = _REAL.fromtimestamp(now, _UTC)
            return cls.fromtimestamp(now, tz) if tz is not None else cls(*moment.timetuple()[:6], tzinfo=_UTC)

        def astimezone(self, tz=None):
            aware = self if self.tzinfo is not None else self.replace(tzinfo=_UTC)
            return _REAL.astimezone(aware, tz if tz is not None else _UTC)

    return Fixed


def load(dossier, name):
    sys.path.insert(0, str(Path(dossier) / "tools"))
    spec = importlib.util.spec_from_file_location(name, Path(dossier) / "tools" / f"{name}.py")
    assert spec is not None and spec.loader is not None, f"cannot load tools/{name}.py"
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


def write_folder(folder, spec, now, identity_in_home=None):
    """A folder of Claude Code's as the case says: credentials with the token, the plan and the expiry, and the identity
    file with the organization, a name and an address that must never come out."""
    folder.mkdir(parents=True, exist_ok=True)
    state = spec.get("credentials")
    if state == "absent":
        return
    credentials = folder / ".credentials.json"
    if state == "garbled":
        credentials.write_text("{not json", encoding="utf-8")
        return
    oauth = {"accessToken": spec["token"], "refreshToken": "canary-refresh-never-printed",
             "subscriptionType": spec["plan"]}
    if "expires_in_s" in spec:
        oauth["expiresAt"] = (now + spec["expires_in_s"]) * 1000
    if spec.get("in") == "credentials":
        oauth["organizationUuid"] = spec["organization"]
    credentials.write_text(json.dumps({"claudeAiOauth": oauth}), encoding="utf-8")
    identity = identity_in_home or folder / ".claude.json"
    if spec.get("identity") == "garbled":
        identity.write_text("{not json", encoding="utf-8")
        return
    account = {"emailAddress": "canary.person@example.invalid", "displayName": "Canary Person"}
    if spec.get("in") == "identity":
        account["organizationUuid"] = spec["organization"]
    if "extra_usage_local" in spec:
        account["hasExtraUsageEnabled"] = spec["extra_usage_local"]
    identity.write_text(json.dumps({"oauthAccount": account}), encoding="utf-8")


def lay_out(case, base, now):
    """The case's folders under `base`, and the variables that point the probe at them."""
    env = {}
    if not case.get("home"):
        profiles = []
        for spec in case["folders"]:
            folder = base / ("default" if spec["where"] == "default" else spec["name"])
            write_folder(folder, spec, now)
            if spec["where"] == "default":
                env["REGIA_CLAUDE_CREDENTIALS"] = str(folder / ".credentials.json")
            else:
                profiles.append(str(folder))
        env["REGIA_CLAUDE_CARTELLE"] = os.pathsep.join(profiles)
        return env
    home = base / "home"
    orca = base / "orca"
    env["HOME"] = env["USERPROFILE"] = str(home)
    env["REGIA_ORCA_DATI"] = "" if case.get("environment_is_default") else str(orca)
    for spec in case["folders"]:
        where = spec["where"]
        if where == "default":
            write_folder(home / ".claude", spec, now, identity_in_home=home / ".claude.json")
        elif where == "environment":
            write_folder(base / "environment", spec, now)
            env["CLAUDE_CONFIG_DIR"] = str(base / "environment")
        else:
            write_folder(orca / "claude-profiles" / spec["name"] / "home", spec, now)
    if case.get("environment_is_default"):
        env["CLAUDE_CONFIG_DIR"] = str(home / ".claude")
    if orca.is_dir():
        (orca / "claude-profiles" / "selected-host").write_text("x", encoding="utf-8")
    return env


class Answer(io.BytesIO):
    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.close()
        return False


def run_case(case, base, now, threshold, usage, runtime, precheck):
    for name in TEST_VARIABLES + ("HOME", "USERPROFILE"):
        os.environ.pop(name, None)
    os.environ.update(lay_out(case, base, now))
    os.environ["REGIA_CODEX_AUTH"] = str(base / "no-codex.json")
    calls = []

    def urlopen(request, timeout=None):
        token = request.get_header("Authorization").split(" ", 1)[1]
        calls.append(token)
        answer = case["answers"][token]
        if "http" in answer:
            raise urllib.error.HTTPError(request.full_url, answer["http"], "synthetic", None, None)
        return Answer(json.dumps(answer).encode("utf-8"))

    urllib.request.urlopen = urlopen
    reading = usage.sonda_claude()
    os.environ["REGIA_RUNTIME"] = str(base / "state")
    runtime.sonda_cache(sonda=lambda: {"provider": {"claude": reading}}, forza=True)
    amb = types.SimpleNamespace(rt=runtime, adesso=lambda: _REAL.fromtimestamp(now, _UTC))
    ok, detail = precheck.controlla_budget(amb, threshold)
    return {"reading": reading, "gate": {"ok": ok, "detail": detail}, "calls": calls}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--dossier", required=True)
    parser.add_argument("--dir", required=True)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--read-cache")
    args = parser.parse_args()
    table = json.loads(TABLE.read_text(encoding="utf-8"))
    now = table["now"]
    usage = load(args.dossier, "usage")
    usage.datetime = fixed_datetime(now)
    usage.time = types.SimpleNamespace(time=lambda: float(now))
    runtime = load(args.dossier, "runtime")
    if args.read_cache:
        os.environ["REGIA_RUNTIME"] = args.read_cache
        cached = runtime.sonda_cache(min_intervallo_s=10 ** 9,
                                     sonda=lambda: (_ for _ in ()).throw(AssertionError("no probe")))
        print(json.dumps(cached["provider"]["claude"], ensure_ascii=False, indent=1))
        return 0
    precheck = load(args.dossier, "precheck")
    base = Path(args.dir)
    cases = {}
    for case in table["cases"]:
        cases[case["name"]] = run_case(case, base / case["name"], now, table["threshold"], usage, runtime, precheck)
    commit = subprocess.run(["git", "-C", args.dossier, "rev-parse", "HEAD"], capture_output=True, text=True).stdout
    recorded = {"oracle_commit": commit.strip() or None, "oracle_repository": "lelexdrugo/regia", "now": now,
                "cases": cases}
    if args.check:
        before = json.loads(OUTPUT.read_text(encoding="utf-8"))
        differ = [name for name in cases if before["cases"].get(name) != cases[name]]
        print("same" if not differ else f"different: {differ}")
        return 1 if differ else 0
    OUTPUT.write_text(json.dumps(recorded, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"{len(cases)} cases written to {OUTPUT.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

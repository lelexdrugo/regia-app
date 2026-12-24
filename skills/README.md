# Skills

`regia/` is the skill the agents follow to run the regia: the orchestrator's step, the worker, the brief, the
dailies, the deep-dive sessions, the chronicler, the reconnaissance and the idea search. It is in English; the
agents write for people in the language the user chose (`regia/SKILL.md` §5).

## Provenance

Translated from the Italian skill of the Python prototype, at the prototype's commit
`f26730423f5a64bc5f36014f189b2f188ee54816`. The Italian skill keeps changing until the English one is installed:
whoever installs this skill brings over the difference from that commit first.

## How it is installed

The `regia` binary carries this folder, compiled in when it is built, and `regia init apply` installs it in
`~/.claude/skills/regia` and `~/.agents/skills/regia` when it writes this machine's configuration (not with
`--destination`). `regia init plan` compares the two copies with what it would install. The installer fills four
placeholders, which the text uses wherever a value of the machine or of the person would be:

| Placeholder | Value | From |
|---|---|---|
| `{{REGIA_HOME}}` | the folder of the Python prototype, written once, in `SKILL.md` §1; `none` without it | the variable `REGIA_HOME` |
| `{{HOME}}` | the user's home folder | the home |
| `{{TRACKER_REPO}}` | the tracker's repo, `owner/name` | the tracker `init` names |
| `{{DESK_PROJECT}}` | the id of the desk project, where general chats start and ideas with no project go | `--desk-project` |

A value not given comes from the record of a copy installed before, so a plain `regia init plan` compares with what
was installed. The rules are the prototype installer's (`tools/install_skills.py`), byte for byte for the two
placeholders it has: a part of a path right after `{{REGIA_HOME}}` or `{{HOME}}` takes the machine's separators, and
after the other two stays as it is; an unknown placeholder, one with no value, or double braces left are an error,
and nothing is written. One rule is the product's own: `{{REGIA_HOME}}` alone, with no value, becomes `none`, so the
skill installs on a machine without the prototype. The text names the prototype's files as `<prototype>/…`, which
that line defines, and writes «only with the prototype» before each command that needs it; the test `skill.rs`
holds both. Write a new placeholder in the installer first.

Each copy gets a record, `.installed.json`, written last: the files the installer wrote and the values it used. A
copy with a file changed since, or with a file the installer did not write, is kept, unless `--overwrite-skills`. The
prototype's installer still works on the same folders: run with `--home`, it removes each copy, record included, and
writes the Italian skill, which `regia init apply` then keeps without the option.

## Two languages

The commands, options and JSON keys the skill cites are the English ones of the `regia` binary. The words the
Python controller looks for letter by letter (comment openings, signatures, report fields, file names of the
dossiers, the project label `progetto:<id>`) stay in Italian until the prototype is archived: `regia/SKILL.md` §5
lists them. The other labels go by the name the tracker has: each base label has an Italian name, the prototype's,
and an English id, which is its name on a tracker set up in English (`sessione` and `session`, `parcheggiato` and
`parked`), as §5 says. The chat
phrases have an Italian and an English form.

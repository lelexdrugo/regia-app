# Skills

`regia/` is the skill the agents follow to run the regia: the orchestrator's step, the worker, the brief, the
dailies, the deep-dive sessions, the chronicler, the reconnaissance and the idea search. It is in English; the
agents write for people in the language the user chose (`regia/SKILL.md` §5).

## Provenance

Translated from the Italian skill of the Python prototype, at the prototype's commit
`f26730423f5a64bc5f36014f189b2f188ee54816`. The Italian skill keeps changing until the English one is installed:
whoever installs this skill brings over the difference from that commit first.

## Not installed yet

Nothing installs this skill yet. The installer fills four placeholders, which the text uses wherever a value of
the machine or of the person would be:

| Placeholder | Value |
|---|---|
| `{{REGIA_HOME}}` | the folder of the regia system: the prototype's tools, policies and docs |
| `{{HOME}}` | the user's home folder |
| `{{TRACKER_REPO}}` | the tracker's repo, `owner/name` |
| `{{DESK_PROJECT}}` | the id of the desk project, where general chats start and ideas with no project go |

## Two languages

The commands, options and JSON keys the skill cites are the English ones of the `regia` binary. The words the
Python controller looks for letter by letter (comment openings, signatures, report fields, file names of the
dossiers, labels) stay in Italian until the prototype is archived: `regia/SKILL.md` §5 lists them. The chat
phrases have an Italian and an English form.

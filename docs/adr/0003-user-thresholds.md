# ADR 0003: The user's thresholds in the configuration folder

- **Status:** Accepted, 2026-12-24, within the mandate of the slice that builds it, which leaves these choices to the
  slice. The names of the file, of its sections and keys, and the new keys of `policy show` are contract names:
  provisional until the owner ratifies them.
- **Completes:** the line "Owner's policies" of ADR 0001, for `budget.yaml` and `controlli.yaml`: "defaults plus user
  thresholds, *not designed in detail*". ADR 0001 is not rewritten, and no line of it changes.
- **Scope:** how the CLI (`policy`, `check`, `step finish`, `brief`), the precheck, the controller and the app's levers
  read the budget policy and the checks' thresholds. Out of scope: writing the file from the app or from a command, a
  view of the thresholds in the app, the workers' thresholds (`policies/worker.yaml`) and the gates.

## Context

Two groups of thresholds decide when the product works by itself and what it flags. The budget's say, for example,
that no automatic work starts above 75 % of Claude's 5-hour window; the checks' say, for example, that an Inbox item
untouched for 7 days is a finding. On the owner's machine both come from the prototype's dossier
(`policies/budget.yaml`, `policies/controlli.yaml`). Without the prototype the product has only its compiled
defaults: the budget's can change for a while through the local override of `policy set`, the checks' not at all.

Four places read these values today, each in its own way: `policy` in the CLI, the precheck's sources, the app's
levers and the checks' wiring.

## Decision

### 1. One file, two sections, written by hand

The file is `thresholds.toml`, beside `agents.toml` in the configuration folder. `REGIA_CONFIG_DIR` moves it, as it
moves `agents.toml`. Every key may be left out: a missing key keeps the product's default, and a missing section
keeps all of its defaults. The user writes the file by hand; nothing in the product writes it in this version.

```toml
[budget]
automatic_max_pct = 60   # above 0, at most 100
backfill_max_pct = 40    # above 0, at most 100, and at most automatic_max_pct
open_per_project = 3     # a whole number, at least 1
new_per_week = 5         # a whole number, at least 1
drain = true             # true or false

[checks]
inbox_days = 7
approved_days = 21
in_progress_stalled_days = 3
comment_window_days = 14
brief_max_findings = 10
decisions_cap_chars = 30000   # each a whole number, at least 1
```

| Key | The prototype's | What it sets |
|---|---|---|
| `budget.automatic_max_pct` | `automatico.claude_5h_max_pct` | no automatic work starts at or above this share of Claude's 5-hour window |
| `budget.backfill_max_pct` | `riempimento.claude_5h_max_pct` | the same for the steps started only by new ideas or by the backlog |
| `budget.open_per_project`, `budget.new_per_week` | `proposte.aperte_per_progetto`, `proposte.nuove_per_settimana` | the caps of Proposals |
| `budget.drain` | `scodare.acceso` | whether the backlog is drained |
| `checks.inbox_days` | `inbox_giorni` | days before an Inbox item is stale |
| `checks.approved_days` | `approvato_giorni` | days before an approved task that never started is a finding |
| `checks.in_progress_stalled_days` | `in_corso_fermo_giorni` | days before a task in progress with no live lease is stalled |
| `checks.comment_window_days` | `finestra_commenti_giorni` | how far back the comments are read |
| `checks.brief_max_findings` | `max_voci_brief` | the findings the brief lists per project |
| `checks.decisions_cap_chars` | `decisioni_tetto_caratteri` | the cap of a dossier's decisions file, in characters |

The budget's keys are the names `policy show --json` already gives. The checks' keys are new: the prototype's words
one by one, with the unit last, as the contract's other keys say it.

**The ranges are those the code already applies to the dossier's files: the file opens no new value.** A percentage
may be written as a whole number or a decimal. The rule "backfill at most automatic" is checked on the file's values
over the defaults, as `policy set` checks an override: `automatic_max_pct = 40` alone is refused, because the
default backfill is 50. The switches `proposal_caps` and `backfill` stay with the override: the dossier's file has
no key for them, and a file that turned the caps off for good would open a value the file layer never had.

### 2. Precedence

| Layer | With the prototype here (`REGIA_HOME`) | With no prototype |
|---|---|---|
| 1. The compiled defaults | under layer 2 | under layer 2′ |
| 2. The dossier's `policies/budget.yaml` and `policies/controlli.yaml` | replaces layer 1 whole, as today | — |
| 2′. `thresholds.toml` | not applied; `policy show` says so | over layer 1, key by key |
| 3. The local override of `policy set` (budget only) | over layer 2, until it expires | over layer 2′, until it expires |

An expired override counts for nothing, and the layer under it applies. An override whose values do not fit the
layer under it is ignored, as today.

### 3. With the prototype here

The dossier's `policies/` stays the only source, and the user's file does not apply: otherwise the two programs
would decide differently on the same machine. Every output stays as it is today, except that `policy show` says the
file is there and is not applied.

Someone who moves from the prototype is the case against the assumption that nobody needs both sources at once.
For them the file starts to count when `REGIA_HOME` goes away, and until then `policy show` says it does not apply.
The dossier's values are copied by hand, with the names of the table above.

### 4. A file that does not read

The file is refused whole when it is not UTF-8, when its TOML does not parse, when it has an unknown section or key,
a value of the wrong type or out of its range, a backfill above the automatic threshold, or when the system does not
let it be read. Then both sections are dropped and the defaults apply in full, never half.

The reason is said where it is already said for the dossier's files: the `reason` of `policy show` (and, in its
text, the warning that names the file), the `politica_motivo` of the precheck's line, and the `checks:` line that
`check`, `step finish` and `brief` print on stderr. A reason names no folder of the machine. No command stops for it.

An unknown key is refused rather than skipped: a misspelled threshold would otherwise go unnoticed, and the budget's
thresholds are a brake. An absent file is the normal case: no warning, and every output as before. An empty file
reads, and sets nothing.

### 5. One reading

A new module of `regia-store`, a crate the CLI, the controller and the app already use, finds the file and reads it:
its bytes, nothing when it is absent, or why it did not read. `regia-core`, which reads no file and no clock, parses
and checks those bytes in one function for the whole file. The policy and the checks both call that function, so a
broken `[checks]` drops `[budget]` too. The rule of section 3 is applied once for the policy, in `regia-core`, and
once in the checks' wiring for their thresholds.

### 6. What `policy show` says

`source` keeps its four values. `file` now means a policy file: the dossier's while the prototype is here, else the
user's, when it sets at least one value of the budget. When the user's file is there, the JSON has two more keys,
which an absent file never adds:

- `user`: its `status`, one of `active`, `unreadable` or `ignored` (the prototype is here), the words of `local`;
  with `active`, the `values` it sets.
- `origins`: for each value of the policy, where it comes from: `default`, `user` or `local`. With the prototype
  here this key is not added.

The text adds one line with the file and the values it sets, or the line that says it is not applied. A file that
does not read keeps today's warning, with the file's path in place of the dossier's.

### 7. Who writes the file

The user, by hand. If a later slice lets the app write it, it follows the rule `agents.toml` follows: only the key
that changes is rewritten, every other byte stays, and a file that does not read is never rewritten.

### 8. Later

- The workers' thresholds (`policies/worker.yaml`) can enter as a third section, with the same rules. The gates keep
  their rule from ADR 0001: `gates.add` in `agents.toml` can add a gate and never remove one.
- Section 6 of ADR 0001 lists "budget thresholds per service" among the user's settings. Today the brake reads
  Claude's 5-hour window whatever the principal, so the file's budget thresholds are that window's. Keys per service
  come when the brake reads another service's window; this ADR does not design them.

## Alternatives rejected

| Alternative | Why not |
|---|---|
| The thresholds as sections of `agents.toml` | Its reader refuses an unknown key with an error that stops `agents show`, `launch` and the probes' consent, while a broken threshold must stop nothing; and the app rewrites that file |
| Two files, one per dossier file | Two places to look and two verdicts for what the user edits together |
| The dossier's two-level format instead of TOML | It is the prototype's own hand-written format; the product's other settings (`agents.toml`, `anchor.toml`, `interface.toml`) are TOML |
| A broken file applied key by key | A typo would drop one threshold in silence while the others apply: for a brake, the worse failure |
| Unknown keys skipped, for files written by later versions | A misspelled threshold would go unnoticed |
| The user's file merged over `policies/` while the prototype is here | The product and the prototype would decide differently on the same machine, and their prechecks would disagree |
| The override's switches `proposal_caps` and `backfill` in the file | The dossier's file has no key for them: they would open values the file layer never had |
| New values of `source` (`user`, `user+local`) | They change an enum of the contract that the app's settings map one by one; `file`, with `user`, already says it |
| `origins` always, or in place of `user` | Always would change the outputs of a machine with no file; `user.values` keeps the file's own values even where the override covers them |
| The reader in `regia-core` | The core reads no file (ADR 0001, section 2) |
| A reader in each of the four places | Four ways to find and read one file are how they drift apart |

## Consequences

- The names of the file, of its sections and of the checks' keys, and the keys `user` and `origins` of `policy show`
  with the value `user`, are new contract names, provisional until the owner ratifies them.
- A machine with no file, or with the prototype, sees no difference, except the line of `policy show` that says the
  file is not applied. The recordings of the prototype do not change.

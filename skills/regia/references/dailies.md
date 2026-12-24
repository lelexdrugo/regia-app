# The dailies

The dailies are the owner's daily review, like the dailies a film director watches every day. A regia session, in chat and with the owner present, does three things: it tells what happened on all the projects since last time, it lines up what is waiting for the owner ordered by how much it unblocks, and it asks one question at a time, applying the answers with the helper. You start it by hand with "regia: dailies" or "dailies" («regia: giornalieri», «giornalieri»), or the controller opens it. With "dailies X" (also "dailies X, Y"; «giornalieri X», «giornalieri X, Y») it does the same three things, but only on the projects named (§1, Perimeter). The controller always opens the full dailies:

- **On a schedule**, only with the prototype. The `giornalieri` entry of `<prototype>/config/controller.json` (`ora`, `giorni`, action `chat`, `prompt` «regia: giornalieri», `attiva`) opens an Orca chat waiting for the owner, once a day on the days set, at the first round of the controller after the hour. With `attiva: false` it does nothing. The chat opens only with Orca, never with `claude -p`: without Orca the entry stays «to open» (`to_open`; the text form prints «Da aprire a mano») and `regia brief` says so.
- **On request**, only with the prototype too. `regia dailies start` opens the same chat now, even with the entry switched off; it is the command the app's button will call. Without Orca it exits with 1 and opens nothing.
- **Only one chat waiting.** Neither the schedule nor the command opens a chat if the last one opened does not yet have its closing file (§7), that is no `AAAA-MM-GG-HHMM.md` in `.regia/giornalieri/` with a time equal to or after that of the launch. The scheduled operation skips that day and records `saltata-precedente-aperta` (the brief shows it); the command exits with 3, and `--force` opens it anyway.
- **Never two on the same day.** After a `dailies start`, that day's scheduled operation does not start again.

This is why the chat always closes with the file of §7, even if it is interrupted: it is what tells the controller it can open another one.

`<regia>` is `<prototype>` (SKILL §1), which holds the closing files; without it see §1 point 1 and §7. The commands run from there, each on one line.

## What you do and what you don't

- **You answer, you don't replan.** No project lock, no `step start`, no steps or workers. You do not rewrite specs, `stato.md` or `decisioni.md`.
- **The questions touch only issues in Proposal or Decision.** The other items of the brief (Ready, In progress) go into the story, not into the questions.
- **Every decision goes through the helper** (§5): a comment signed on behalf of the owner and the status change. Do not write on GitHub by hand.
- Never public links. Links to issues are always complete and clickable (`https://github.com/{{TRACKER_REPO}}/issues/N`).

## 1. Data

Use only what exists:

0. **Perimeter.** The projects you talk about. With "dailies" it is the set of ids of `regia projects --json`. With "dailies X" (also "dailies X, Y") it is only the ids named. An id that is not in that list: stop and ask which project the owner meant, do not guess. From here on «the projects» means those of the perimeter; the others are not told, do not enter the queue and are not reviewed.
1. **Since last time, per project.** The `--since` of a project P is the name of the most recent file in `<regia>/.regia/giornalieri/` (`AAAA-MM-GG-HHMM.md`, UTC time, sorted by name) **that covers P**: a file covers P if it has no `Perimetro:` (Perimeter:) line, or if P is in its perimeter. The name becomes `--since AAAA-MM-GGTHH:MM:00Z`. If no file covers P (the first dailies, a project born later, or no `<regia>`), the `--since` of P is seven days ago (`AAAA-MM-GG`) and you say so in the story. It is computed for every project of the perimeter, and the values can differ.
   - **The perimeter of a file** is in its **first** line that starts with `Perimetro:` (the files of §7 write it in a fixed format, `Perimetro: X[, Y]`). You read the ids of `regia projects --json` that appear in that line as whole words (the hyphen is part of the id), **cutting the line at the first «(» or ««»**. Older files write it in prose, for example `Perimetro: **solo alpha** («regia: giornalieri alpha»)`: the cut leaves out the quoted prompt, so the perimeter is `alpha` and not `regia, alpha`. If no id is left after the cut, the line covers no project. Those files are not rewritten.
   - Note the current UTC time: it will name the closing file (§7).
2. **Brief.** `regia brief --json`. You use `waiting_on_owner` (the queue), `ready`, `in_progress` and `by_project` (for each project, how many issues per status). Every item has `number`, `title`, `status`, `project`, `url`, `updated_at`, `unblocks`, `chain`, `cycle`. With a reduced perimeter keep the items whose `project` is in the perimeter, without changing their order, and of `by_project` only its entries.
3. **Facts per project.** For each project of the perimeter: `regia moviola collect --project X --since <the --since of X, point 1>`. A project **has news** if at least one of `issues.closed`, `issues.changed`, `reports`, `commits.list` and `decisions` is not empty. They are pointers: you read the content where they point (the `riassunto` in the front matter of the reports, the lines of `decisioni.md`, `regia task show N --short`).
4. **For the projects with news:** their `<folder>/.regia/stato.md` (the folder is in `regia projects --json`, field `folder`).
5. **For each item of the queue:**
   - in **Decision**, the memo, which is a comment on the issue: `gh issue view N -R {{TRACKER_REPO}} --comments` (the last one that starts with «**Decisione richiesta:**» (Decision requested:)). **Also read every comment after the memo that asks a question**, up to the owner's last answer: questions added later («Domanda 2, aggiunta dopo il report di #N…», Question 2, added after the report of #N…) do not have the heading and the search by heading skips them. Every question still without an answer from the owner enters the queue;
   - in **Proposal**, the spec in the body: `regia task show N`;
   - for **both**, the context for «What it is about» (§3): the spec (`regia task show N`, the Goal and the expected outcome) and the `riassunto` in the front matter of the task's last report (`<folder>/.regia/report/AAAA-MM-GG-N-*.md`, the most recent), if there is one. A Proposal usually has no report: the outcome is then «not done yet» and you say so;
   - for **abbreviations and files** (§3, self-sufficiency rule): the project's repo, from `git -C <folder> remote get-url origin` (field `folder` of `regia projects --json`), serves to turn paths into links; the definitions of abbreviations are searched where the issue cites them (the spec, the report, the document named, `grep` in the project's folder).

## 2. Story

Short, one block per project of the perimeter with news, in the order of `by_project`. If the projects' `--since` values differ (§1 point 1), a line at the top says so («alpha since 30/10, regia since 1/11, the others since 26/10»). For each project, three or four lines: what closed, what changed, which reports arrived (with the `tipo`: a `failed` or a `gate` is said). Every issue cited has the complete link. The projects without news go in a single line at the end («Still: …»). No walls of text: whoever wants the details opens the link.

If the brief gives warnings (`dipendenze in ciclo`, `dipendenze lette solo in parte`, dossiers to fix), report them in one line after the story, as in the brief (SKILL §2).

## 3. Queue

The queue is `waiting_on_owner` (filtered on the perimeter, §1 point 2) **in the order in which it arrives**: the brief already orders it by longest chain, then by how many approved tasks it unblocks. Do not recompute it.

For each item:
- `#N` with the link, the title, the status and the project;
- `· sblocca 7 (9 con Inbox e Proposte) · catena 4` (unblocks 7, 9 with Inbox and Proposals, chain 4), as in the brief: `sblocca` counts only the approved downstream tasks (Approved, In progress, Decision), and the total in brackets appears only when it differs, so also with `sblocca 0`; with nothing downstream the suffix is missing. After it `· entro GG/MM` (by DD/MM) (or `· scaduto GG/MM`, overdue DD/MM) if the spec has a close due date; `· in ciclo` (in a cycle) if `cycle` is true;
- how long it has been waiting (from `updated_at`): it is information, it does not change the order;
- the block **What it is about** (below);
- 2–3 lines of the question, already resolved according to the self-sufficiency rule: the question, the options, the recommendation, taken from the memo (Decision) or from the spec (Proposal). If the item has several questions (§1.5), the queue lists them all, each with its options and its recommendation, and the block **What it is about** holds for all of them. If the memo has the options with a letter (`A) … · B) …`), you can offer, only with the prototype, the page with the matrix: `python -m tools.matrice --issue N` (from `<regia>`) writes it in `.regia/briefings/matrice-N.html` in the project's folder, prints the path and the owner opens it locally; with a table of criteria in the memo (criterion, weight, one score per option) it also computes the weighted totals. It is optional, and the page is not published.

### What it is about

A memo with the **Contesto** (Context) line ([contracts.md](contracts.md), «Decision memo») can be understood on its own: the block starts from that line, rewritten only if it has an abbreviation, a jargon word or a path not resolved, if it names the project without saying what it is, or if it does not fit in two sentences. A memo without that line was written before the rule by someone who had just read the report, and writes for themselves: many questions can be understood only by opening the issue. The dailies do not copy the memo, they translate it. For each item write a block **What it is about.**, in plain words and **at most two sentences**:
- what the task wanted to achieve (from the Goal of the spec);
- what came out of it (from the `riassunto` of the last report); if there is no report, «not done yet» or the outcome the spec gives as expected.

In the queue (§3) the block is a normal message. In the question (§4) it goes **inside the text of the question** asked with the tool, together with the number of the issue and its complete link, and the complete links of the files needed to answer (self-sufficiency rule, below). Why (an observation of the owner): in Orca the text written before the box, in the same question session, is not visible, and neither is what had appeared before; the link inside the question is. Do not overturn this rule without new evidence.

### Self-sufficiency rule

**Never pass the owner an abbreviation or a path you have not resolved.** It holds in this block, in the queue, in the text and in the options of every question.
- **Abbreviation** (R3, V5, D2, F4, N1…): spelled out at the first occurrence, with its meaning in words («R3, the technical error»), or replaced by those words. An answer abbreviation the owner must be able to write (the letter of an option, A or B) stays as it is.
- **File**: a link to the repo, `https://github.com/<owner>/<repo>/blob/main/<path>`, with the owner and repo of the project (§1.5); if the memo cites a commit, use it instead of `main`. The link is clickable in chat: never use a relative path («`evaluation/rubric.md`», without the repo). An absolute path is allowed only here, in chat, for a file that is only on the machine (for example in the experiments' data folder); never in the memo, where the link to the repo holds ([contracts.md](contracts.md), «Decision memo»).
- **Also the heading line of each item**: «waiting for 1 day», not «1 d»; the label `sessione` (`session` on a tracker set up in English) is written «needs a session with you»; and the name of the project, at its first occurrence in the item, is followed by about five words on what it is («alpha, the illustrated cards for a cooking class»).
- **Jargon**: a word that someone who does not know the regia or the project's field would not understand is said with what it is, the first time it appears in the title, in the block or in the question. For example `quota`, `spec`, `memo`, `AI` and `thread`, which were left unexplained in the texts tested.
- **If you cannot resolve them**, say so in the block («I can't find where R3 is defined», «I don't know which repo `rubric.md` is in») instead of copying them. The owner prefers a declared gap to an abbreviation they do not understand.

Example, #7 question 2. As it was: «In the critic's replay 1.1, the dough of card 4, shown already folded while the text says to fold it, comes out as R5a `to_fix`, not as R3 `blocking` as expected.» As it must be:
> **What it is about.** #7 wrote the rubric with which the teachers judge a card of alpha, the illustrated recipe cards for a cooking class: six criteria, from R1 to R6 (https://github.com/<owner>/<repo>/blob/main/evaluation/rubric.md), which an automatic critic applies before the teachers, tested on three existing cards. If R1, R2 or R3 fails (the step is not clear, the picture misleads, there is a technical error) the card is *rejected* and goes back to the outline, the sheet with the dish and the steps; if only R4, R5 or R6 fails (covers the lesson, pacing, style) it is *to be fixed*.
> **Question 2.** In the card on bread dough, at step 4, the photo shows the dough already folded while the text says to fold it. The critic classified it as a picture defect (R5a, «a picture shows only what the step uses»: to be fixed); a technical error was expected (R3: rejected). A) It is fine as it is: the cards to be fixed are fixed anyway before they go to the teachers. B) Add to R3 the rule «a picture that shows the dish before or after the step the text describes counts as an error»; it costs redoing the test on that card.

The queue and the story (§2) are normal messages that **end the turn** before the «Start» question: that message the owner sees. Then ask whether to start answering, with the structured question tool: **Start** (recommended), **Story only** (close with §7, without questions). The text of the question recalls in one line where to find the table of the queue («the table is in the message above»), in case the owner loses sight of it.

## 4. Questions

One at a time, in the order of the queue, with the structured question tool (AskUserQuestion). The question is the one of the memo, **rewritten according to the self-sufficiency rule (§3)**; for a Proposal it is «Do you approve #N?» with the real question in the text.

**All the context goes inside the text of the question**, not in the chat text before the tool (in Orca it is not visible, §3). The text of the question starts with the number of the issue and its **complete link**, then the block **What it is about.** of that item (§3, at most two sentences), then the question, and the complete links to the files needed to answer. An item with several questions (§1.5) repeats number, link and block, or the line that recalls them («Same #N, question 2», with the link), inside each one, and all the questions are asked: question 2 and 3, added later, are no less questions than the first. A message written between two questions is not a rule: it is not known whether it is visible. The text of the question and the labels of the options carry no unresolved abbreviations or paths.

**Options**, in this order:
1. the memo's **recommendation**, first and marked «(recommended)»; for a Proposal the recommendation is Approve, unless the spec says otherwise;
2. the other options of the memo (for a Proposal: Discard);
3. **Postpone**: does nothing and the item stays in the queue for the next dailies;
4. **Let's discuss it**: see below;
5. **Other** is added by the tool itself: the owner writes their answer, and you apply it like the others (§5).

The tool accepts **at most four options**, Other excluded. The recommendation and Let's discuss it are always there; the remaining places go, in order, to the other options of the memo and then to Postpone. An option of the memo that does not fit is written in the text of the question, with its letter, and is chosen with Other; if Postpone is left out, the text of the question says that one can write «rimanda» / "postpone" in Other. Where the tool does not exist (Codex, `~/.agents`), the options go in a numbered list in the text, in the same order, and the owner answers with the number.

**Let's discuss it** opens a consultation: you discuss in chat, you read the files needed, and **nothing is applied**. At the end ask for one of three:
- **decide**: you go back to the question with the same options;
- **postpone**: the item stays in the queue;
- **leave a note**: `regia comment N --body "Consultazione: …"` (Consultation:), without flags. It comes out signed `chat` and does not wake the controller: it is a trace, not a decision. It is the note of a consultation: the rules of SKILL §2 hold ("regia: consultation on X"), that is an **open** issue that will use what emerged (the item in the queue, if it is the one that applies the outcome; otherwise the one that applies it) and never a closed one.

**Exception, the deep-dive session.** If the memo is the three-way variant («**Decisione richiesta: approfondire …**», `references/deep-dive.md` §4), Let's discuss it does not open a consultation: propose opening «regia: approfondisci #N» / "regia: deep-dive #N" in a chat from the project's folder (or from the desk), and the item stays in the queue. The dailies do not conduct the session: it requires the lock, and here the lock is not taken. The three ways of the memo are applied like this, not as in §5:
- **A) open the session:** no comment and no status change. Propose «regia: approfondisci #N» / "regia: deep-dive #N" as above; the item stays in the queue. Never Approved: a task waiting for the owner does not stay Approved + ready, or the controller would launch it with nobody in front of it (deep-dive §4).
- **B) answer here:** ask the gaps of the memo one at a time, then a single comment with `--on-behalf-of-owner` («Decisione: risposte alle lacune: …», Decision: answers to the gaps: …) and **status unchanged**. The comment is an event: at the next step the orchestrator rewrites the spec and decides the status.
- **C) proceed with the defaults:** as in §5 (comment and `approved`).

## 5. Application

Every answer, except Postpone, Let's discuss it and ways A and B of the deep-dive session (§4), becomes two commands:

```
regia comment N --on-behalf-of-owner --body "Decisione: <option chosen and, if there is one, the owner's reason>"
regia task status N approved
```

- The flag `--on-behalf-of-owner` is **mandatory**: it signs the comment «— il titolare, via chat» (the owner, via chat), and only then does the precheck see it as an event and the project advance at the next round. **Without the flag** the comment comes out signed `chat` and does not wake the controller (SKILL §2).
- **Decision** → `approved`: the task restarts with the owner's choice.
- **Proposal** → `approved` if they approve it, `discarded` if they discard it (`regia task status N discarded`, which closes the issue).
- **«Don't do it»**: the answer to a Decision can be not to do the thing. It is not Approved, because nobody would do it: it stays a direct Discarded, with the same comment with the flag and then `regia task status N discarded`. **Before** the status, look at what the item was blocking: the open tasks of `regia task list --json` that have `N` in `blocked_by` (`task show N` does not show them). The Discarded closes a blocker, and without a trace those tasks would become free without anybody having decided it. List them in the closing file under «In coda» (In the queue) (§7): the next step relinks them or proposes them for discarding (protocol §1.2 point 7, «Losing alternatives»). The dailies do not relink on their own (§6).
- After each answer check the outcome with `regia task show N --short` (the status in square brackets), then move on to the next question.

If a command fails, stop on that item, tell the owner and do not retry by hand: the item stays in the queue.

## 6. What is not done

- No `step start` nor `lock acquire`: the dailies do not replan.
- No steps, workers or subagents that work on the tasks are launched.
- The maturity is not changed, specs are not rewritten, the projects' `stato.md` and `decisioni.md` are not touched. If an answer requires rewriting the spec, it is a matter for the orchestrator's step, which reads the decision comment.

## 7. Closing

Every dailies closes by writing `<regia>/.regia/giornalieri/AAAA-MM-GG-HHMM.md`, with the UTC time noted at the start (§1). Even if it is interrupted halfway or the owner chooses Story only; without the prototype there is no `<regia>`: no file, and the last message says so. It contains (headings and line keys as below, in Italian: `Dal:` is since, `Perimetro:` the perimeter, «Racconto» the story, «Domande» the questions, «In coda» in the queue):

```markdown
# Giornalieri AAAA-MM-GG HH:MM UTC

Dal: <value of --since used>
Perimetro: <X[, Y]>

## Racconto
<the summary told, per project, with the links>

## Domande
- #N <link> — <question> → <answer: option, Other with the text, Postpone, Let's discuss it with the outcome>; applied: <comment and status, or nothing>

## In coda
- #N <link> — postponed or not reached
- #M <link> — was blocked by #N, discarded in this dailies (§5, «Don't do it»): to relink or propose for discarding
```

- **`Perimetro:`** goes right under `Dal:`, with the ids of the projects reviewed separated by commas, only in the files of "dailies X". The full dailies does not write it: without the line, the file covers all the projects (§1 point 1). Do not write other lines starting with `Perimetro:` before this one, and do not add by hand the warning about which file to use as `--since`: the rule says it.
- **`Dal:`** carries the value if there is only one. If the projects have different `--since` values, one value per project and one for «altri» (others), for example `Dal: regia 2026-11-01T23:39:00Z; alpha 2026-10-30T21:24:00Z; altri 2026-10-26T11:47:00Z`. No rule reads this line: the `--since` comes from the file name.
- The line of the discarded items under «In coda» appears only if there are any.

Then commit and push the file alone, from the regia repo: `git fetch` and `git pull --ff-only`, `git add .regia/giornalieri/<file>`, commit, push. Do not use `regia checkpoint`: it would also commit `stato.md` and `decisioni.md`, which may contain the work of other sessions.

The final message lists what remains waiting for the owner (SKILL §3): the items postponed or not reached, with the link.

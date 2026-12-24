# Deep dive: from the idea to the work

When an idea becomes something more (a project, a Proposal, an M or L task), it must become **deeper, not wider**. An idea often arrives incomplete: because of cognitive load, or because whoever has it lacks the knowledge of the field. The deep dive is the method by which the regia completes it before breaking it down.

The method belongs to the regia and is all here: you do not need to invoke other skills.

## When

| Moment | What applies | Mode |
|---|---|---|
| New project | Altitude, depth, field (§1–3) | Interactive if the owner is there (§4) |
| Inbox → Proposal | Depth and triage (§2) | Asynchronous, in the step |
| Inbox just created, owner present («nuova idea per X, parliamone» / "new idea for X, let's talk about it") | Altitude, depth, field (§1–3), then the questions | Interactive: the §4 session on an issue that already exists |
| Draft → ready, size M or L | Depth, above all raw material, method and judge (§2) | Asynchronous, in the step |
| Divergent alternatives, reviews | Field (§3) | In the step or in the worker |
| Size S, obvious consecutive tasks | Nothing: the spec is enough | — |

The cost is proportional to the size. A small idea does not get inflated.

## The principle: deeper, not wider

- Going deeper changes **how** the work is done and **how it is proven** right, not **how much** is done.
- Whatever emerges outside the scope becomes a separate Proposal ([protocol.md](protocol.md) §1.2, point 6), never work added to the task.
- The result is the **rewritten** spec, not a longer spec.

## 1. Altitude (projects and high-level tasks)

- **The purpose beyond the purpose.** When this is done, what must happen next? The definition of done describes the outcome, not the artefact.
- **Verbs instead of nouns.** Not "a deck", but "make busy people believe a cause-and-effect story and get them to decide in 30 minutes". The same holds for "a paper", "an exercise", "a tool".
- **The right question.** Often the idea is already a solution. Go back to the problem it solves and check that this solution is the best move. If it is not, say so in the Proposal.

## 2. Depth: the four questions

For each question: what to write, and which field of the spec ([contracts.md](contracts.md)) the answer ends up in.

1. **What would a top professional do that nobody asked for?** Name the real trade (a reviewer of the venue, an SRE, a teacher of the course) and write what they **do**, not how they talk. → **Change**.
2. **Which raw material would they start from, instead of the already digested one?** Data, logs, code, primary sources, transcripts (`orca search`), not summaries, `stato.md` or abstracts. Give paths and commands. Besides the material of the topic, ask for the material **of the project**: open PRs and branches, the state of the testbed or the environment, linked submissions, the history of the dossier (reports, decisions). For software, two typical questions: what it runs on and what it must not depend on; where the persistent data live after a fresh install. → **Target** and input.
3. **With which specific methods and tools?** Verifiable names: a statistical test, a profiler, a simulation, a database instead of markdown tables, a reproducible script. → **Change** and **Constraints**.
4. **What, besides the agent and the owner, would show that the result is right?** Name a piece of evidence that is independent of whoever executes and able to refute the result: a test that reaches the behaviour under examination, data held out of the construction, a reproduction or measurement, the review of a different model, an outside person (with a gate). Also write which outcome would make it fail. If the owner is the only semantic oracle, their verdict remains necessary but is not called an external judge: freeze the labels or the criteria first, use a blind sample and add an independent check of the process. Never "the agent rereads and confirms". → **Acceptance**.

**Challenge the assumptions.** Mark every load-bearing claim of the idea as **source** (verified, with the reference) or **ASSUMPTION**. For the load-bearing assumptions, look for the contrary evidence: where the idea could be wrong.

**Before the advice** of a Proposal or a Decision, reread the owner's preferences, if there are any (`<prototype>/docs/preferenze-titolare.md`, the corrections the owner made more than once): if the advice goes against an entry, say so and explain why.

**Triage** (Inbox → Proposal only). It is **advice** to the owner, because approving and discarding belong to the owner:
- **go ahead:** Proposal with the spec;
- **clarify:** Proposal with a gate (at most 3 questions) or with the session (§4);
- **discard:** Proposal with the advice to discard it and the reason. The owner decides Discarded.

On **the desk** (`{{DESK_PROJECT}}`) the outcome also says where the idea goes: into an existing project or into a new project ([protocol.md](protocol.md) §1.2, point 6).

**Ambitious goals.** Where the result is measured, set the target the professional would set, not the comfortable one. Stay inside the scope.

## 3. Field (alternatives and reviews)

- **Divergent alternatives** (angles, hypotheses, architectures): k independent options, one criterion, the choice, and the losers recorded in `decisioni.md` with the reason.
- **The team.** For an important choice, list the trades that would be needed (analyst, journalist, red team…) and have each one do **what it does**: rebuild the data, look for the weak point, try to take the thesis apart. Do not write "in the style of".
- **The adversarial review** is done by a model different from the one that wrote (`regia agents show --role adversarial_review`; `<prototype>/policies/models.yaml`, entry `revisione_avversaria`, prevails where it is).

## 4. Ask only what only the owner knows

Search first: repo, dossier, local folders, transcripts (`orca search`), tracker. A question whose answer is in the files wastes the scarcest resource.

- **Owner present** (chat): one question at a time, each with a proposed answer. Go through several rounds until the load-bearing gaps are closed; stop when the answers no longer change the spec.
- **Asynchronous** (automatic step): a gate in Decision with at most 3 questions, each with advice and a default.
- **Deep-dive session.** If the gaps are many, or the idea is still raw, the session is the **gate of the task itself**: you do not create a separate task. The task stays (or goes) in **Proposal**, if it is an idea never approved, or in **Decision**, if it was already approved. The memo offers three paths:
  - A) open the session: «regia: approfondisci #N» / "regia: deep-dive #N", in a chat from the desk or from the project's folder;
  - B) answer the main questions here;
  - C) proceed with the stated defaults.

  A task waiting for the owner never stays Approved + ready: the controller would launch it with nobody in front of it. An automatic step never opens the session: it only proposes it.

**On an idea just left** («nuova idea per X, parliamone» / "new idea for X, let's talk about it", SKILL §2) the issue is born **before** the first question: in Inbox, with the owner's raw text. The session starts from that issue, applies §1–3 to the raw text and closes as below, with the idea in Proposal or Approved (an existing status, no new one). If the chat breaks off halfway, the idea is not lost: it stays in Inbox and the orchestrator formulates it.

The session is held only with the owner present, and follows this file interactively (§1–3, then the questions one at a time). For the project's context: `regia moviola export --project <project> [--from YYYY-MM-DD]` writes its history to stdout, which you read (or into a file with `--output` under `<runtime>` or `runtime/` of `<prototype>`, outside git: never in `%TEMP%`, never committed); without milestones it exits with 1 and «no milestone and no direction» («nessuna milestone né direzione» in Italian): carry on without it. It closes like this:
1. **Take the lock** of the project: `regia lock acquire <project> --holder <session id> --ttl 900`. If it exits with 3, an orchestrator is active: wait for it to finish, then try again. Do not use `step start`, because `step finish` would advance the cursor over events the session has not processed.
2. Reread the issue: it may have changed during the session.
3. Rewrite the spec in the issue, with the «Approfondimento» (Deep dive) section, and add the choices to the project's `decisioni.md`.
4. Leave the summary with `regia comment N --on-behalf-of-owner --body "Decisione: …"`: they are the owner's choices, and the flag signs them as the owner's.
5. **Status and maturity:**
   - the owner approves in chat → `regia task status N approved`, and if the spec meets the definition of ready also `regia task maturity N ready`, so the controller sees it;
   - the owner does not approve, or the spec stays incomplete → the task stays in Proposal or in Decision, with the reason.
6. Commit and push the dossier files you touched, then `regia lock release <project> --holder <id>`.

If new branches come out of the session, they become Proposals: the task does not widen.

## 5. What it leaves

- **The rewritten spec**: the fields of [contracts.md](contracts.md) absorb the answers.
- **The «Approfondimento» section** (at most 12 lines) in the Proposal or in the spec:
  - the four answers, one line each;
  - the load-bearing assumptions and the contrary evidence found;
  - what was left out, and why;
  - the triage, if there is one.
- **The «Piano» (Plan) section** ([contracts.md](contracts.md), «Mandate»), next to the «Approfondimento» and not inside its 12 lines, when the work becomes more than one task. The «Approfondimento» says why and with what; the «Piano» says in what order and where it stops to wait for the owner.
- **For a new project**, the same summary in the Objective issue and in the mandate, and the choices in `decisioni.md`. The automatic sessions will not see the conversation: what matters must be there.

## 6. Checks

- **Method, not vocabulary.** A model asked to reason like a professional often changes the words and not the method. For each answer leave a resolvable trace: (1) the professional's action and the material that justifies it; (2) path or resolver and the command that reads the raw material; (3) the named method or tool and its check; (4) the evidence, the branch reached and the outcome that would make it fail. A file name that cannot be located, a generic practice or a run that ends before the code under examination do not count. If the answer could have been written without looking at the material, it is not a deep dive.
- **Independent critique.** For a new project and for L tasks, if the budget allows: a different model critiques the deep dive before the Proposal.
- **Who judges.** The owner approves the Proposal, but the fourth question stands: something external to both proves the result.

Source of the four questions: Felix Rieseberg, "How to be more ambitious: A tutorial for humans with models" (13 October 2026), https://felixrieseberg.com/how-to-be-more-ambitious-a-tutorial-for-humans-with-models/

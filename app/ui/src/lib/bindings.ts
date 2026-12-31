// Generated from app/src-tauri/src/ipc.rs by its tests: do not edit by hand.
// After changing a type: cargo test -p regia-app -- --ignored write_bindings

export type AppInfo = { product_name: string, version: string, 
/**
 * A language tag of the catalog, such as `en` or `it`.
 */
language: string, 
/**
 * The operating system, as Rust names it: `windows`, `macos`, `linux`.
 */
os: string, 
/**
 * True only in a test build that reports what it rendered (`smoke` feature).
 */
smoke: boolean, 
/**
 * The host app of the sessions is on this machine (#478): its sessions and its setting are offered.
 */
host: boolean, 
/**
 * This machine has a tracker's configuration, readable or not (#483): without one the app opens the guided setup.
 */
configured: boolean, 
/**
 * Where gh is downloaded, for the setup of a machine without it (#820).
 */
gh_url: string, };

export type UpdateCheck = { "kind": "up_to_date" } | { "kind": "ready", version: string, } | { "kind": "busy" } | { "kind": "unavailable" } | { "kind": "failed", reason: string, };

export type BriefView = { waiting_on_owner: Array<TaskView>, 
/**
 * The tasks of `waiting_on_owner` that need a working session with the owner, in the same order.
 */
session: Array<TaskView>, ready: Array<TaskView>, in_progress: Array<TaskView>, graph: GraphView | null, due_ignored: Array<IgnoredDueView>, controller: ControllerView | null, 
/**
 * Empty from `get_brief`, which reads the queue only: `get_machine_sections` brings it (#450).
 */
dossier: Array<DossierView>, 
/**
 * Keyed by project. Empty from `get_brief`, as `dossier`.
 */
outside_tracker: { [key in string]: OutsideTrackerView }, 
/**
 * The sections of the contract this build does not produce: the view says so, instead of an all-clear.
 */
not_ported: Array<string>, 
/**
 * The decisions taken in the app today, from the decisions' journal (#477): what was chosen, and what was written;
 * and the deferrals that still hold their tasks (#968).
 */
done_today: Array<DoneView>, };

export type TaskView = { number: number, title: string, status: StatusView | null, 
/**
 * The project's id, from its label: `null` without one, or with an empty one.
 */
project: string | null, 
/**
 * The graph's measures, on the sections it orders; `null` in a cycle and in `in_progress`.
 */
unblocks: number | null, unblocks_total: number | null, chain: number | null, cycle: boolean, 
/**
 * The due date the spec declares, `YYYY-MM-DD`, when the core could read one.
 */
due: string | null, due_soon: boolean, overdue: boolean, };

export type StatusView = "inbox" | "proposal" | "approved" | "in_progress" | "decision" | "done" | "discarded";

export type GraphView = { cycles: Array<Array<number>>, truncated: Array<number>, };

export type IgnoredDueView = { number: number, value: string, };

export type DoneView = { 
/**
 * When, in UTC: a decision's outcome, or the owner's press for a deferral.
 */
at: string, 
/**
 * When the day it was made in ends on this machine, in UTC (#968): «Done today» lists it until then, and a
 * deferral lasts as long. The core computes it from `at`, and the journal does not keep it.
 */
until?: string, number: number, title: string, decision: DoneDecision, option: string | null, outcome: DecidedOutcome, 
/**
 * The status written; `null` when none was.
 */
status: StatusView | null, 
/**
 * The address of the comment written.
 */
comment_url: string | null, 
/**
 * Why it was not written, or not all of it, in the core's words.
 */
reason: string | null, };

export type GateDecision = "approve" | "discard" | "answer";

export type DoneDecision = "approve" | "discard" | "answer" | "defer";

export type DecidedOutcome = "written" | "partial" | "declined" | "changed" | "failed" | "deferred";

export type TaskDetailView = { number: number, title: string, status: StatusView | null, project: string | null, 
/**
 * The issue's address, from the configuration: `null` without an owner and a repo.
 */
url: string | null, 
/**
 * The issue's own text, its data block last (#972): where a Proposal has its question, and a Decision with no
 * memo. `null` when the issue has none.
 */
body: TextView | null, memo: MemoView | null, 
/**
 * The open tasks whose dependencies name this one (#397/D20): what a decision unblocks.
 */
blocks: Array<TaskRefView>, 
/**
 * The spec says the decision cannot be undone: the core asks the native confirmation first (§3.8).
 */
irreversible: boolean, 
/**
 * The memo asks for a working session with the owner.
 */
session: boolean, spec_hash: string, 
/**
 * What approving and discarding write, as the core plans them; `null` where the core refuses: a Decision is
 * answered, not approved, and discarded only with an answer.
 */
approve: PlanView | null, discard: PlanView | null, 
/**
 * The words that open an answer in the owner's own words: format v1's, never translated.
 */
answer_prefix: string, 
/**
 * The line that ends the comment of a Decision discarded, after the answer (#972): format v1's, never translated.
 */
discard_line: string, };

export type TextView = { text: string, truncated: boolean, };

export type TaskRefView = { number: number, title: string, status: StatusView | null, };

export type MemoView = { question: string, questions: Array<QuestionView>, 
/**
 * The numbered points that are none of `questions`, by their number as written (#969): one may be a question
 * the owner did not answer, so the pane says they are there before the confirmation.
 */
unread: Array<string>, 
/**
 * The whole comment, without its signature.
 */
whole: TextView, 
/**
 * When the memo's comment was written, as the tracker says.
 */
at: string | null, 
/**
 * The template's fields, as they were written, their words and their links apart (#820).
 */
context: Array<TextPart> | null, fact: Array<TextPart> | null, gaps: Array<TextPart> | null, proofs: Array<TextPart> | null, criterion: Array<TextPart> | null, advice: string | null, silence: Array<TextPart> | null, };

export type QuestionView = { 
/**
 * The number an answer names it by («1: A; 2: B»), as the memo gives it; `null` when an answer by number could
 * be taken for another point's, and a memo with several questions is then answered in words.
 */
number: number | null, title: string, options: Array<OptionView>, 
/**
 * The recommendation's text when it names none of the options.
 */
advice: string | null, };

export type OptionView = { letter: string, title: string, detail: string, recommended: boolean, 
/**
 * What choosing it writes; `null` when the core refuses it, as a session's first road, which opens a chat
 * instead, and in a memo with several questions, whose answers go together as words.
 */
writes: PlanView | null, };

export type PlanView = { comment: string | null, status: StatusView | null, };

export type ControllerView = { last_round: string | null, stale: boolean, budget: ControllerBudgetView | null, to_open: Array<ControllerToOpenView>, held_by_previous: Array<ControllerHeldView>, to_resume: Array<ControllerToResumeView>, };

export type ControllerBudgetView = { rounds: number, since: string | null, reason: string | null, };

export type ControllerToOpenView = { name: string, folder: string | null, prompt: string | null, reason: string | null, };

export type ControllerHeldView = { name: string, 
/**
 * When the one before opened, as the controller wrote it.
 */
open_since: string | null, };

export type ControllerToResumeView = { project: string | null, session: string | null, resumes: string | null, how: string | null, reason: string | null, };

export type DossierView = { project: string, folder: string, problem: DossierProblem, branch: string | null, ahead: number | null, detail: string | null, };

export type DossierProblem = "folder_missing" | "not_a_repo" | "no_remote" | "no_upstream" | "detached_head" | "git_failed" | "not_pushed" | "branch_not_pushed" | "product_without_clone";

export type OutsideTrackerView = { total: number, items: Array<OutsideTrackerItemView>, more: number, };

export type OutsideTrackerItemView = { check: string, project: string, where: string | null, text: string, why: string | null, };

export type MachineSectionsView = { dossier: Array<DossierView>, 
/**
 * Keyed by project.
 */
outside_tracker: { [key in string]: OutsideTrackerView }, 
/**
 * By cause, one entry each: `outside_tracker` may lack what the checks would have found there.
 */
unchecked: Array<Unchecked>, };

export type UncheckedCause = "thresholds" | "checks" | "host" | "git" | "closed_tasks" | "reservations";

export type UncheckedWhy = "program_missing" | "program_unconfirmed" | "not_a_repo" | "remote_silent";

export type Unchecked = { cause: UncheckedCause, places: Array<UncheckedPlace>, };

export type UncheckedPlace = { project: string | null, why: UncheckedWhy | null, reason: string | null, };

export type ControllerStatusView = { state: ControllerStateView, 
/**
 * A single round is running.
 */
round: boolean, 
/**
 * The controller was asked to stop and finishes its round: then it releases the lock.
 */
stopping: boolean, 
/**
 * What starts as soon as that round ends, asked for meanwhile: a stop or a pause calls it off (#958). `null`
 * when nothing waits.
 */
waiting: WaitingView | null, 
/**
 * When the owner consented to the workers' permission mode; `null` without a consent to the current one.
 */
consent_at: string | null, 
/**
 * The workers' permission mode: each service and the flag it starts with.
 */
permissions: Array<PermissionView>, 
/**
 * The other controller whose lock stopped the last start.
 */
blocked_by: string | null, 
/**
 * Why the controller stopped by itself, or what it could not write.
 */
error: string | null, 
/**
 * Minutes between two rounds.
 */
minutes: number, 
/**
 * The agent of the controller at work, the one it started with: the settings may name another by now (#954).
 * `null` when none is at work; a round asked for, or one that ends before a stop, is at work.
 */
agent: AgentView | null, 
/**
 * The agent the settings give now, which the next start takes, one that waits included: `null` when the
 * controller is on with it already, and when the settings do not read.
 */
next_agent: AgentView | null, 
/**
 * The sessions to resume by hand that the owner let go (`release_session`, #992), by their ids: they stay in the
 * list until the controller's next round, which stops waiting for them. Absent when there is none.
 */
released?: Array<string>, };

export type WaitingView = "controller" | "round";

export type ControllerStateView = "off" | "on" | "paused" | "blocked" | "failed";

export type PermissionView = { service: string, flag: string, };

export type AgentView = { service: string, model: string | null, effort: string | null, };

export type ControllerAction = "start" | "pause" | "resume" | "stop" | "round";

export type WordView = { name: string | null, word: string, };

export type RoundKind = "tick" | "failed" | "wakeup";

export type RoundView = { kind: RoundKind, t: string | null, round: number | null, decision: WordView | null, precheck: PrecheckView | null, projects: Array<ProjectRowView>, launched: Array<LaunchView>, error: string | null, budget_alarm: boolean, 
/**
 * A round that failed, or whose precheck or launch did: the failures' badge counts it (N20).
 */
failure: boolean, };

export type PrecheckView = { exit: number | null, outcome: WordView | null, reason: WordView | null, error: string | null, };

export type ProjectRowView = { project: string, outcome: WordView | null, reason: WordView | null, action: WordView | null, error: string | null, };

export type LaunchView = { project: string | null, 
/**
 * How the step was started.
 */
surface: string | null, 
/**
 * Who runs it.
 */
service: string | null, model: string | null, effort: string | null, };

export type JournalView = { t: string, action: JournalAction, 
/**
 * The action as the journal has it, when it is `other`: a word this version does not know (#961).
 */
action_word?: string, outcome: JournalOutcome, 
/**
 * The outcome as the journal has it, when it is `other`.
 */
outcome_word?: string, detail: string | null, 
/**
 * The consent was given with this action.
 */
consent: boolean, };

export type JournalAction = "start" | "pause" | "resume" | "stop" | "round" | "cancel_round" | "quit" | "release_session" | "other";

export type JournalOutcome = "done" | "not_confirmed" | "blocked" | "not_now" | "cancelled" | "failed" | "other";

export type StepView = { project: string | null, 
/**
 * Who runs it.
 */
service: string | null, model: string | null, effort: string | null, 
/**
 * How the step was started.
 */
surface: string | null, state: WordView | null, 
/**
 * It ended: the registry keeps the steps of the last seven days too, and they are not at work (#932).
 */
finished: boolean, started: string | null, updated: string | null, };

export type LockRowView = { project: string, 
/**
 * The controller's own lock.
 */
controller: boolean, state: LockState, holder: string | null, expires_in_s: number | null, };

export type LockState = "free" | "held" | "expired" | "busy" | "unreadable";

export type BudgetView = { 
/**
 * `false` until the first read ends.
 */
read: boolean, generated: string | null, providers: Array<ProviderBudgetView>, error: string | null, };

export type ProviderBudgetView = { provider: string, status: UsageState, plan: string | null, reason: string | null, windows: Array<WindowView>, };

export type UsageState = "ok" | "unknown" | "probe_off";

export type WindowView = { name: string, state: WindowState, used_pct: number | null, remaining_pct: number | null, 
/**
 * When it resets, local time to the minute, and in how many seconds from the reading.
 */
reset: string | null, reset_in_s: number | null, reason: string | null, };

export type WindowState = "open" | "not_open" | "unknown";

export type ProjectCardView = { project: string, dossier: Array<DossierView>, 
/**
 * How many files the dossier has not committed; `null` when nobody counted them, so a dossier is in order only
 * with a zero here and no warning.
 */
uncommitted: number | null, last: ProjectRowView | null, last_t: string | null, };

export type ProjectsView = { 
/**
 * `false` until the first read of the dossiers ends.
 */
read: boolean, error: string | null, 
/**
 * By project, in the order of their names: never by activity (N19).
 */
cards: Array<ProjectCardView>, };

export type ConsoleFeedView = { status: ControllerStatusView, 
/**
 * The log's last rounds, oldest first: the order they ran in (N19).
 */
rounds: Array<RoundView>, 
/**
 * Older rounds exist: a larger cursor shows them.
 */
more: boolean, 
/**
 * The owner's actions, oldest first.
 */
journal: Array<JournalView>, steps: Array<StepView>, locks: Array<LockRowView>, budget: BudgetView, 
/**
 * What the controller left for the owner, in the brief's shape: the same warning, the same cause (#476/V11).
 */
warnings: ControllerView | null, projects: ProjectsView, 
/**
 * The tracker's Project, when the configuration names one.
 */
project_url: string | null, 
/**
 * The starts the check of the confirmed programs refused since the app started, the last of each program,
 * in the programs' order: a caller that turned one into an absence (no remote, a fallback to another way
 * of working) does not hide it.
 */
refused: Array<RefusedView>, };

export type RefusedView = { program: string, change: ProgramChange, at: string, path: string, from: string | null, };

export type Document = { blocks: Array<Block>, 
/**
 * The text was longer than the cap (`text::DOCUMENT_LIMIT`), and its end is missing.
 */
truncated: boolean, };

export type Block = { "kind": "paragraph", content: Array<Inline>, } | { "kind": "heading", level: number, content: Array<Inline>, } | { "kind": "quote", blocks: Array<Block>, } | { "kind": "code", text: string, } | { "kind": "list", ordered: boolean, items: Array<Array<Block>>, } | { "kind": "table", head: Array<Array<Inline>>, rows: Array<Array<Array<Inline>>>, } | { "kind": "rule" };

export type Inline = { "kind": "text", text: string, } | { "kind": "emphasis", content: Array<Inline>, } | { "kind": "strong", content: Array<Inline>, } | { "kind": "code", text: string, } | { "kind": "break" } | { "kind": "link", content: Array<Inline>, target: LinkTarget, } | { "kind": "image", alt: string, host: string | null, };

export type LinkTarget = { "kind": "external", url: string, host: string, confirm: boolean, } | { "kind": "refused", reason: LinkRefusal, };

export type LinkRefusal = "invalid" | "scheme" | "credentials" | "too_long";

export type TextPart = { "kind": "words", text: string, } | { "kind": "link", text: string, url: string, host: string | null, };

export type LinkOutcome = { "kind": "opened" } | { "kind": "refused", reason: LinkRefusal, } | { "kind": "declined" } | { "kind": "failed", reason: string, };

export type Settings = { direction: Direction, density: Density, 
/**
 * The language chosen in the app, or `null` when none was: then the system's.
 */
language: LanguageTag | null, 
/**
 * The system opens the app at login (#481): off unless the owner turns it on. Opening the app never turns
 * the controller on without the owner's consent (`controller.rs`).
 */
open_at_login: boolean, 
/**
 * The tabs of the steps and the workers at the end of their work, in the host app (#478, R06).
 */
host_tabs: HostTabs, };

export type SettingsChange = { direction?: Direction, density?: Density, language?: LanguageTag, open_at_login?: boolean, host_tabs?: HostTabs, 
/**
 * The agents' principal service: sensitive, so it asks the system's confirmation first, and goes to the
 * agents' settings, not to this file.
 */
principal?: Service, };

export type Direction = "montaggio" | "foglio" | "nero";

export type Density = "compact" | "comfortable";

export type LanguageTag = "en" | "it";

export type HostTabs = "keep_open" | "close";

export type DailyView = { 
/**
 * The brief read when the dailies opened: their queue is its waiting tasks, in its order.
 */
brief: BriefView, 
/**
 * When the dailies opened, in UTC (`YYYY-MM-DDTHH:MM:SSZ`).
 */
opened: string, 
/**
 * The note the closing writes, named by the UTC minute the dailies opened: `YYYY-MM-DD-HHMM.md`.
 */
note: string, 
/**
 * The newest note there is, by name: the story starts there for the projects it covers.
 */
last_note: string | null, 
/**
 * Whether the regia's home is known: without it no note can be written.
 */
home: boolean, 
/**
 * Each project's start, in the registry's order.
 */
since: Array<SinceView>, 
/**
 * The projects with news, in the registry's order.
 */
stories: Array<StoryView>, 
/**
 * The projects without news.
 */
idle: Array<string>, 
/**
 * The projects whose story was not read.
 */
unread: Array<UnreadView>, 
/**
 * «What it is about» of each task of the queue.
 */
about: Array<AboutView>, };

export type SinceView = { project: string, 
/**
 * An instant of a note (`YYYY-MM-DDTHH:MM:00Z`), or the day seven days ago (`YYYY-MM-DD`).
 */
at: string, 
/**
 * The note it comes from; `null` when no note covers the project, and the story starts a week ago.
 */
note: string | null, };

export type IssueLinkView = { number: number, title: string, url: string | null, };

export type ReportView = { 
/**
 * Its path in the dossier, `.regia/report/<file>`.
 */
path: string, date: string, 
/**
 * Its task, when the tracker has it.
 */
task: number | null, kind: string | null, 
/**
 * Its summary; empty when it has none.
 */
summary: string, };

export type StoryView = { project: string, 
/**
 * Its start, as `SinceView::at`.
 */
since: string, closed: Array<IssueLinkView>, 
/**
 * The issues that changed and are still open.
 */
changed: number, reports: Array<ReportView>, commits: number, decisions: number, 
/**
 * The «in brief» of the project's last milestone, when its moviola has one.
 */
in_brief: string | null, };

export type UnreadView = { project: string, 
/**
 * Why, in the core's words; `null` when its folder is not on this machine.
 */
reason: string | null, };

export type AboutView = { number: number, 
/**
 * The issue's address, when the tracker gave one.
 */
url: string | null, goal: string | null, report: ReportView | null, };

export type NoteSync = "pushed" | "local_commit" | "nothing" | "no_remote" | "unavailable";

export type ClosedView = { 
/**
 * The note's name.
 */
note: string, 
/**
 * The note as it was written.
 */
text: string, sync: NoteSync, 
/**
 * The commit, pushed or left here.
 */
sha: string | null, 
/**
 * Why the commit or the push did not go, in git's words.
 */
reason: string | null, 
/**
 * The decisions of the dailies that reached the tracker.
 */
applied: number, 
/**
 * The tasks still in the queue.
 */
left: number, };

export type SessionMode = "host" | "headless" | "terminal";

export type SessionState = "running" | "opened" | "stopped" | "ended" | "unheld";

export type TranscriptSource = "log" | "transcript";

export type SessionRecordView = { 
/**
 * The core's own reference, handed back to read or stop it.
 */
reference: string, number: number, title: string, mode: SessionMode, 
/**
 * The service it started with, which it keeps.
 */
service: string, 
/**
 * When it started, in UTC (`YYYY-MM-DDTHH:MM:SSZ`).
 */
started: string, state: SessionState, 
/**
 * What went wrong after it started, in the core's words.
 */
reason: string | null, 
/**
 * Its transcript is known: the agent wrote it, or will.
 */
transcript: boolean, 
/**
 * On a system whose terminal does not start the agent: the agent's program, to start by hand.
 */
command: string | null, };

export type SessionView = { number: number, title: string, project: string | null, status: StatusView | null, 
/**
 * The issue's address, from the configuration.
 */
url: string | null, 
/**
 * The prompt a session would get, composed by the core.
 */
prompt: string, 
/**
 * The host app is on this machine: a session can open there.
 */
host: boolean, 
/**
 * The principal service now: a new session starts with it.
 */
principal: string, 
/**
 * The registry names the project's folder: a session can open.
 */
folder: boolean, 
/**
 * A worker is at work on the task, by the tracker: no second session (#439/D24).
 */
busy: boolean, 
/**
 * The task is an idea in the Inbox: its session is the deep-dive, a conversation, never with no interface.
 */
deepen: boolean, 
/**
 * The newest session the app opened on the task.
 */
record: SessionRecordView | null, 
/**
 * Why the session asked for with the idea did not open, while there is none: the other ways are on the screen.
 */
refused: string | null, };

export type SessionEntryView = { 
/**
 * `prompt`, `agent`, `tool`, `result`, `note`.
 */
kind: string, text: string, truncated: boolean, };

export type SessionPage = { entries: Array<SessionEntryView>, 
/**
 * The cursor of the next page.
 */
next: number, 
/**
 * More lines are there already.
 */
more: boolean, state: SessionState, };

export type IdeaView = { number: number, title: string, url: string | null, 
/**
 * The same words were left in the same project a moment ago: this is that issue, and nothing was written.
 */
again: boolean, 
/**
 * The issue exists, and something after it failed: its status, its link, or the Project's field.
 */
warning: string | null, 
/**
 * The session opened on it, with «Let's discuss it».
 */
session: SessionRecordView | null, 
/**
 * Why the session did not open: the issue stays, and only the session is offered again.
 */
session_error: string | null, };

export type FirstProjectStep = { "kind": "look" } | { "kind": "choose_folder" } | { "kind": "start" } & FirstAnswers;

export type FirstAnswers = { work: string, delegate: string, name: string, };

export type FirstStanding = "ready" | "exists" | "no_desk" | "desk_unusable";

export type FirstProjectView = { standing: FirstStanding, 
/**
 * The desk project's id.
 */
desk: string | null, 
/**
 * The tracker, `owner/repo`.
 */
tracker: string | null, 
/**
 * The desk's Objective, when it is on the tracker already: a run that stopped goes on from it.
 */
project: number | null, 
/**
 * The project's folder on this computer, on one line.
 */
folder: string | null, 
/**
 * The folder is there, with its files.
 */
folder_ready: boolean, 
/**
 * The host app is on this computer: the folder is added there, and the conversation opens in it.
 */
host: boolean, };

export type FirstOutcome = "shown" | "declined" | "changed" | "stopped" | "done";

export type FirstProjectAnswer = { outcome: FirstOutcome, view: FirstProjectView, 
/**
 * Why it stopped, in the core's words.
 */
reason: string | null, 
/**
 * What went wrong while the project was made, without stopping it.
 */
warnings: Array<string>, 
/**
 * The idea left, and its session.
 */
idea: IdeaView | null, };

export type Service = "claude" | "codex";

export type JobsView = { orchestrator: Service, writing: Service, code: Service, review: Service, 
/**
 * One service enabled: the review runs on the writer's, in a clean context.
 */
review_degraded: boolean, 
/**
 * Where the review goes past its deadline: the only role with a fallback.
 */
review_fallback: Service | null, review_deadline_minutes: number | null, };

export type ServiceRowView = { service: Service, 
/**
 * Enabled in the agents' settings: only these can be the principal.
 */
enabled: boolean, };

export type CandidateView = { service: Service, jobs: JobsView, };

export type ServicesView = { principal: Service, services: Array<ServiceRowView>, 
/**
 * Who does what now; none when the settings do not read.
 */
jobs: JobsView | null, 
/**
 * Each other enabled service, and what it would give as the principal.
 */
candidates: Array<CandidateView>, 
/**
 * The agents' settings do not read: nothing can change until the owner fixes them.
 */
error: string | null, };

export type PolicySource = "file" | "default" | "file_local" | "default_local";

export type OverrideState = "active" | "expired" | "unreadable" | "ignored";

export type BudgetLever = "automatic_max_pct" | "backfill_max_pct" | "open_per_project" | "new_per_week" | "proposal_caps" | "backfill";

export type OverrideView = { state: OverrideState, 
/**
 * When it ends, as an instant in UTC that the view shows in this computer's time; none when it does not end.
 */
until: string | null, note: string | null, 
/**
 * The values it changes.
 */
levers: Array<BudgetLever>, 
/**
 * Why it does not apply, when it does not.
 */
reason: string | null, };

export type PolicyView = { 
/**
 * Above this share of Claude's 5-hour window no automatic work starts, whatever the principal.
 */
automatic_max_pct: number, backfill_max_pct: number, open_per_project: number, new_per_week: number, proposal_caps: boolean, backfill: boolean, 
/**
 * Only the dossier's file sets it.
 */
drain: boolean, source: PolicySource, 
/**
 * The policy file did not read: the product's defaults apply.
 */
reason: string | null, local: OverrideView | null, };

export type LeversView = { services: ServicesView, policy: PolicyView | null, policy_error: string | null, 
/**
 * The quota, as the console has it: `probe_off` for each service without the consent.
 */
budget: BudgetView, 
/**
 * The owner said yes to the usage probes in the agents' settings.
 */
consent: boolean, };

export type ProjectLeversView = { project: string, objective: number, wip: number | null, priority: number | null, };

export type ProjectLeversSetView = { levers: ProjectLeversView, written: boolean, 
/**
 * Each lever that changed, as the Objective's comment says it.
 */
changed: Array<string>, comment: number | null, 
/**
 * The body is written, but the comment was not: why.
 */
warning: string | null, };

export type Expiry = "keep" | "never" | "until";

export type BudgetChange = { automatic_max_pct?: number, backfill_max_pct?: number, open_per_project?: number, new_per_week?: number, proposal_caps?: boolean, backfill?: boolean, expiry?: Expiry, until?: string, note?: string, 
/**
 * `policy reset`: no value may come with it.
 */
reset?: boolean, };

export type DailiesConfigured = "no_home" | "missing" | "unreadable" | "no_entry" | "schedule";

export type DailiesView = { configured: DailiesConfigured, reason: string | null, 
/**
 * The hour and minute of the machine's local time, the days (0 is Monday), the switch: with a schedule only.
 */
hour: number | null, minute: number | null, days: Array<number>, active: boolean | null, 
/**
 * When the last chat started, as an instant, and whether it has no closing file yet.
 */
last_launched: string | null, open: boolean, 
/**
 * The name of the closing file that would close it, in the dossier's dailies folder.
 */
closing_file: string | null, 
/**
 * The chats' host is on this machine: without it the button opens nothing.
 */
host: boolean, state_error: string | null, };

export type DailiesChange = { hour: number, minute: number, days: Array<number>, active: boolean, };

export type DailiesStart = { "outcome": "launched", session: string | null, } | { "outcome": "held_by_previous", launched_at: string, closing_file: string, } | { "outcome": "unavailable", reason: string, } | { "outcome": "launch_failed", reason: string, };

export type FileState = "no_home" | "no_repo" | "clean" | "uncommitted" | "unknown";

export type DailiesFileView = { 
/**
 * Relative to the home: never where the home is.
 */
file: string | null, state: FileState, };

export type ProgramState = "confirmed" | "to_confirm" | "not_found";

export type ProgramChange = "new" | "moved" | "replaced";

export type ProgramView = { name: string, path: string | null, state: ProgramState, change: ProgramChange | null, 
/**
 * The confirmed path, when it is another one.
 */
from: string | null, 
/**
 * Why it was not found.
 */
missing: string | null, 
/**
 * The last refused start, as an instant in UTC.
 */
refused_at: string | null, };

export type ProgramsView = { programs: Array<ProgramView>, 
/**
 * The confirmations' file does not read: everything is asked again.
 */
unreadable: boolean, };

export type ProgramsOutcome = "nothing" | "confirmed" | "declined";

export type ProgramsAnswer = { outcome: ProgramsOutcome, programs: ProgramsView, };

export type AccountState = "signed_in" | "signed_out" | "refused" | "missing" | "unconfirmed" | "late" | "failed";

export type TrackerState = "configured" | "not_configured" | "unreadable";

export type GithubView = { account: AccountState, 
/**
 * The account's login, when gh is signed in.
 */
login: string | null, 
/**
 * What changed since the owner confirmed gh, when it is not confirmed.
 */
change: ProgramChange | null, 
/**
 * The seconds the command waited, for the late account's sentence.
 */
wait_s: number, tracker: TrackerState, 
/**
 * `owner/repo` of the tracker, on one line.
 */
repo: string | null, 
/**
 * The Project's page as the configuration names it: its title is not known to the app.
 */
project_url: string | null, 
/**
 * Why the configuration does not read, in the app's language.
 */
reason: string | null, };

export type SetupStepName = "welcome" | "tools" | "github" | "tracker" | "services" | "finish";

export type ItemScope = "environment" | "tracker" | "local" | "manual";

export type ItemOutcome = "present" | "missing" | "different" | "error";

export type ItemAction = "none" | "create" | "update" | "manual" | "install";

export type SetupItemView = { item: string, name: string, scope: ItemScope, outcome: ItemOutcome, action: ItemAction, detail: string, };

export type SetupMissing = { "kind": "unchecked", step: SetupStepName, } | { "kind": "program", program: string, why: string, } | { "kind": "unconfirmed", change: ProgramChange, } | { "kind": "plan", why: string, } | { "kind": "item", item: SetupItemView, } | { "kind": "login", login: string, owner: string, } | { "kind": "configuration", why: string, } | { "kind": "local_different", path: string, } | { "kind": "local_to_write" } | { "kind": "settings", why: string, } | { "kind": "probes" } | { "kind": "other_tracker", configured: string, };

export type SetupStepView = { id: SetupStepName, done: boolean, missing: Array<SetupMissing>, };

export type SetupPlaceView = { "kind": "tracker", repo: string, writes: number, } | { "kind": "folder", path: string, } | { "kind": "file", path: string, };

export type SetupTrackerView = { 
/**
 * `owner/repo`, on one line.
 */
repo: string, project_title: string, };

export type ProbesAnswer = "granted" | "refused";

export type SetupView = { 
/**
 * The six steps, in order.
 */
steps: Array<SetupStepView>, 
/**
 * The account gh is signed in as, when the plan read it.
 */
login: string | null, tracker: SetupTrackerView | null, 
/**
 * The items of the plan, in its order.
 */
items: Array<SetupItemView>, 
/**
 * The writes to the tracker applying the plan would make: each one's item, in order.
 */
writes: Array<string>, 
/**
 * Where applying the plan writes, in order; none when it would write nothing.
 */
places: Array<SetupPlaceView>, 
/**
 * Applying can start: there is a plan, and nothing only the user can settle stops it.
 */
can_apply: boolean, 
/**
 * `None` while there is no answer, which is no consent.
 */
probes: ProbesAnswer | null, 
/**
 * The desk project the skill is rendered with, as given; `None` for the one of the installed copies.
 */
desk: string | null, 
/**
 * The skill needs the desk project's id, and neither the field nor an installed copy gives it.
 */
needs_desk: boolean, 
/**
 * The id the installed copies name, when no project can have it and the field gives no other (#846): the screen
 * says so, and nothing changes it but the owner.
 */
desk_unusable: string | null, 
/**
 * The page of the tracker's board, as this machine's configuration names it (#820): the last step opens it, for the
 * views only the owner can make.
 */
board_url: string | null, };

export type SetupStep = "apply_plan" | "grant_probes" | "refuse_probes";

export type SetupOutcome = "done" | "nothing" | "declined" | "changed" | "blocked" | "failed";

export type SetupAnswer = { outcome: SetupOutcome, 
/**
 * Why it failed, in the app's language.
 */
reason: string | null, 
/**
 * The setup as it is now.
 */
view: SetupView, };

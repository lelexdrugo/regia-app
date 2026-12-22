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
smoke: boolean, };

export type UpdateCheck = { "kind": "up_to_date" } | { "kind": "ready", version: string, } | { "kind": "busy" } | { "kind": "unavailable" } | { "kind": "failed", reason: string, };

export type BriefView = { waiting_on_owner: Array<TaskView>, 
/**
 * The tasks of `waiting_on_owner` that need a working session with the owner, in the same order.
 */
session: Array<TaskView>, ready: Array<TaskView>, in_progress: Array<TaskView>, graph: GraphView | null, due_ignored: Array<IgnoredDueView>, controller: ControllerView | null, dossier: Array<DossierView>, 
/**
 * Keyed by project.
 */
outside_tracker: { [key in string]: OutsideTrackerView }, 
/**
 * The sections of the contract this build does not produce: the view says so, instead of an all-clear.
 */
not_ported: Array<string>, 
/**
 * The decisions taken in the app today, from the decisions' journal (#477): what was chosen, and what was written.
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
 * When, in UTC.
 */
at: string, number: number, title: string, decision: GateDecision, option: string | null, outcome: DecidedOutcome, 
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

export type DecidedOutcome = "written" | "partial" | "declined" | "changed" | "failed";

export type TaskDetailView = { number: number, title: string, status: StatusView | null, project: string | null, 
/**
 * The issue's address, from the configuration: `null` without an owner and a repo.
 */
url: string | null, memo: MemoView | null, 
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
 * answered, not approved.
 */
approve: PlanView | null, discard: PlanView | null, 
/**
 * The words that open an answer in the owner's own words: format v1's, never translated.
 */
answer_prefix: string, };

export type TaskRefView = { number: number, title: string, status: StatusView | null, };

export type MemoView = { question: string, questions: Array<QuestionView>, skipped: Array<string>, 
/**
 * When the memo's comment was written, as the tracker says.
 */
at: string | null, context: string | null, fact: string | null, gaps: string | null, proofs: string | null, criterion: string | null, advice: string | null, silence: string | null, };

export type QuestionView = { title: string, options: Array<OptionView>, 
/**
 * The recommendation's text when it names none of the options.
 */
advice: string | null, };

export type OptionView = { letter: string, title: string, detail: string, recommended: boolean, 
/**
 * What choosing it writes; `null` when the core refuses it: a session's first road opens a chat instead.
 */
writes: PlanView | null, };

export type PlanView = { comment: string | null, status: StatusView | null, };

export type ControllerView = { last_round: string | null, stale: boolean, budget: ControllerBudgetView | null, to_open: Array<ControllerToOpenView>, to_resume: Array<ControllerToResumeView>, };

export type ControllerBudgetView = { rounds: number, since: string | null, reason: string | null, };

export type ControllerToOpenView = { name: string, folder: string | null, prompt: string | null, reason: string | null, };

export type ControllerToResumeView = { project: string | null, session: string | null, resumes: string | null, how: string | null, reason: string | null, };

export type DossierView = { project: string, folder: string, problem: DossierProblem, branch: string | null, ahead: number | null, detail: string | null, };

export type DossierProblem = "folder_missing" | "not_a_repo" | "no_remote" | "no_upstream" | "detached_head" | "git_failed" | "not_pushed" | "branch_not_pushed" | "product_without_clone";

export type OutsideTrackerView = { total: number, items: Array<OutsideTrackerItemView>, more: number, };

export type OutsideTrackerItemView = { check: string, project: string, where: string | null, text: string, why: string | null, };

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
 * The agent of a step, as the policy assigns it; `null` when the settings do not read.
 */
agent: AgentView | null, };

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

export type LaunchView = { project: string | null, adapter: string | null, agent: string | null, model: string | null, effort: string | null, };

export type JournalView = { t: string, action: JournalAction, outcome: JournalOutcome, detail: string | null, 
/**
 * The consent was given with this action.
 */
consent: boolean, };

export type JournalAction = "start" | "pause" | "resume" | "stop" | "round" | "quit";

export type JournalOutcome = "done" | "not_confirmed" | "blocked" | "not_now" | "failed";

export type StepView = { project: string | null, agent: string | null, model: string | null, effort: string | null, adapter: string | null, state: WordView | null, started: string | null, updated: string | null, };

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

export type ProjectCardView = { project: string, dossier: Array<DossierView>, last: ProjectRowView | null, last_t: string | null, };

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
project_url: string | null, };

export type Document = { blocks: Array<Block>, 
/**
 * The text was longer than the cap (`text::DOCUMENT_LIMIT`), and its end is missing.
 */
truncated: boolean, };

export type Block = { "kind": "paragraph", content: Array<Inline>, } | { "kind": "heading", level: number, content: Array<Inline>, } | { "kind": "quote", blocks: Array<Block>, } | { "kind": "code", text: string, } | { "kind": "list", ordered: boolean, items: Array<Array<Block>>, } | { "kind": "table", head: Array<Array<Inline>>, rows: Array<Array<Array<Inline>>>, } | { "kind": "rule" };

export type Inline = { "kind": "text", text: string, } | { "kind": "emphasis", content: Array<Inline>, } | { "kind": "strong", content: Array<Inline>, } | { "kind": "code", text: string, } | { "kind": "break" } | { "kind": "link", content: Array<Inline>, target: LinkTarget, } | { "kind": "image", alt: string, host: string | null, };

export type LinkTarget = { "kind": "external", url: string, host: string, confirm: boolean, } | { "kind": "refused", reason: LinkRefusal, };

export type LinkRefusal = "invalid" | "scheme" | "credentials" | "too_long";

export type Settings = { direction: Direction, density: Density, 
/**
 * The language chosen in the app, or `null` when none was: then the system's.
 */
language: LanguageTag | null, 
/**
 * The system opens the app at login (#481): off unless the owner turns it on. Opening the app never turns
 * the controller on without the owner's consent (`controller.rs`).
 */
open_at_login: boolean, };

export type SettingsChange = { direction?: Direction, density?: Density, language?: LanguageTag, open_at_login?: boolean, };

export type Direction = "montaggio" | "foglio" | "nero";

export type Density = "compact" | "comfortable";

export type LanguageTag = "en" | "it";

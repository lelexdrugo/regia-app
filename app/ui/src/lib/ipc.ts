// The app's commands, one wrapper each, written by hand over the types ts-rs generates (bindings.ts). A
// command that is not here is not called: the capability allows exactly these (V02).
import { invoke as ask, type InvokeArgs, type InvokeOptions } from "@tauri-apps/api/core";

import type {
  AppInfo,
  BriefView,
  BudgetChange,
  DailiesChange,
  DailiesFileView,
  DailiesStart,
  DailiesView,
  GithubView,
  ProgramsAnswer,
  ProgramsView,
  ClosedView,
  ConsoleFeedView,
  ControllerAction,
  ControllerStatusView,
  DailyView,
  DoneView,
  FirstProjectAnswer,
  FirstProjectStep,
  IdeaView,
  LeversView,
  LinkOutcome,
  MachineSectionsView,
  PolicyView,
  ProjectLeversSetView,
  ProjectLeversView,
  SessionMode,
  SessionPage,
  SessionRecordView,
  SessionView,
  Settings,
  SettingsChange,
  SetupAnswer,
  SetupStep,
  SetupView,
  TaskDetailView,
  TranscriptSource,
  UpdateCheck,
} from "./bindings";
import type { GateRequest } from "./decisions.svelte";
import type { ProjectSummary, Snapshot, Timeline } from "./moviola/types";

/** The commands this page has asked the core for, each with how many times: bounded by the commands there are. */
const asked = new Map<string, number>();

/** A copy of the counts so far. app-smoke compares two of them to see that the guided demo asks for nothing (#845):
 * Tauri's own `invoke` cannot be wrapped in the webview, and every command of the app goes through here. */
export function commandsAsked(): Map<string, number> {
  return new Map(asked);
}

/** Tauri's `invoke`, counted. */
function invoke<T>(command: string, args?: InvokeArgs, options?: InvokeOptions): Promise<T> {
  asked.set(command, (asked.get(command) ?? 0) + 1);
  return ask<T>(command, args, options);
}

export function getAppInfo(): Promise<AppInfo> {
  return invoke<AppInfo>("get_app_info");
}

/** Checks for a newer release; the core downloads it and answers whether one is ready (#812, #834). */
export function checkForUpdate(): Promise<UpdateCheck> {
  return invoke<UpdateCheck>("check_for_update");
}

/** «Restart to update»: installs the release the check downloaded; the app closes. Rejects when it couldn't. */
export function installUpdate(): Promise<void> {
  return invoke<void>("install_update");
}

/** The brief's queue, and what the controller left. Rejects with the core's error, as text. */
export function getBrief(): Promise<BriefView> {
  return invoke<BriefView>("get_brief");
}

/** The brief's second phase (#450): the dossiers and the commitments outside the tracker, read from the queue the last
 * `getBrief` read. Rejects with the core's error, as text. */
export function getMachineSections(): Promise<MachineSectionsView> {
  return invoke<MachineSectionsView>("get_machine_sections");
}

/** The moviola's portfolio (L0): the projects with a folder here, by id. Rejects with the core's error, as text. */
export function listProjects(): Promise<ProjectSummary[]> {
  return invoke<ProjectSummary[]>("list_projects");
}

/** A project's timeline, its sidecars left out; `from` included and `to` excluded, each a date or an instant. The
 * moviola's commands take their arguments in snake_case. */
export function getTimeline(projectId: string, from: string | null = null, to: string | null = null): Promise<Timeline> {
  return invoke<Timeline>("get_timeline", { project_id: projectId, from, to });
}

/** A milestone's sidecar, `null` when the project has no such milestone or the milestone no sidecar. */
export function getSnapshot(projectId: string, milestoneId: string): Promise<Snapshot | null> {
  return invoke<Snapshot | null>("get_snapshot", { project_id: projectId, milestone_id: milestoneId });
}

/** The story as text: `moviola export` of the whole project, the document the CLI writes, in the app's language.
 * Rejects with the core's error, as text. */
export function getStory(projectId: string): Promise<string> {
  return invoke<string>("get_story", { project_id: projectId });
}

export function getSettings(): Promise<Settings> {
  return invoke<Settings>("get_settings");
}

/** Saves the fields given and answers what is saved; rejects with the reason, as text. */
export function setSettings(settings: SettingsChange): Promise<Settings> {
  return invoke<Settings>("set_settings", { settings });
}

/** The controller's state, as the console shows it. */
export function getControllerStatus(): Promise<ControllerStatusView> {
  return invoke<ControllerStatusView>("get_controller_status");
}

/** An action of the owner on the controller. Starting, resuming and one round ask the system's confirmation first;
 * the answer is the state after it. Rejects with the reason, as text. */
export function setControllerState(action: ControllerAction): Promise<ControllerStatusView> {
  return invoke<ControllerStatusView>("set_controller_state", { action });
}

/** «I won't resume it» (#992), for a session the controller left to resume by hand, by its id: from its next round the
 * controller stops waiting for it. The answer is the state after it. Rejects with the reason, as text. */
export function releaseSession(session: string): Promise<ControllerStatusView> {
  return invoke<ControllerStatusView>("release_session", { session });
}

/** The console: the state, the newest `cursor` rounds of the log (the core's default without one), the owner's
 * actions, the steps, the locks, the quota, the projects. Rejects with the core's error, as text. */
export function getConsoleFeed(cursor: number | null = null): Promise<ConsoleFeedView> {
  return invoke<ConsoleFeedView>("get_console_feed", { cursor });
}

/** A task and its memo, read now, with what each choice writes (#477). Rejects with the core's error, as text. */
export function getTask(number: number): Promise<TaskDetailView> {
  return invoke<TaskDetailView>("get_task", { task_ref: number });
}

/** The owner's decision, after its eight seconds: the core reads the task again, asks the system's confirmation when
 * it is irreversible, writes, and answers what it did. Rejects only on arguments of another shape. */
export function decideGate(request: GateRequest): Promise<DoneView> {
  return invoke<DoneView>("decide_gate", { ...request });
}

/** «Defer», after its eight seconds (#968): the core keeps on this machine that the task, in the version shown, is out of
 * the queue until the day ends. Nothing goes to the tracker. Rejects on a version it did not show. */
export function deferGate(number: number, specHash: string): Promise<DoneView> {
  return invoke<DoneView>("defer_gate", { task_ref: number, spec_hash: specHash });
}

/** «Copy for chat»: the core composes the pack and writes it to the clipboard; the webview never reads it. */
export function copyContextPack(number: number): Promise<void> {
  return invoke<void>("copy_context_pack", { task_ref: number });
}

/** Opens a link's address in the system's browser (#820). The core checks the address again, and asks in the system's own
 * window before a page outside github.com; the answer says whether it opened. */
export function openExternalLink(url: string): Promise<LinkOutcome> {
  return invoke<LinkOutcome>("open_external_link", { url });
}

/** The dailies (#479): the open ones, or read now, with the story since the last note and the queue. Rejects with the
 * core's error, as text. */
export function getDaily(): Promise<DailyView> {
  return invoke<DailyView>("get_daily");
}

/** Closes the dailies with their note: the core takes the answers from its journal; the webview names only the tasks
 * it deferred or took to a chat. Rejects with the core's error, as text: then no note was written. */
export function closeDaily(deferred: number[], discussed: number[]): Promise<ClosedView> {
  return invoke<ClosedView>("close_daily", { deferred, discussed });
}

/** «Leave an idea» (#478): one issue in the project's Inbox with the owner's words; with `discuss`, the session on it
 * after the issue. */
export function leaveIdea(projectId: string, text: string, discuss: boolean): Promise<IdeaView> {
  return invoke<IdeaView>("leave_idea", { project_id: projectId, text, discuss });
}

/** The session screen of a task, read now. */
export function getSession(taskRef: number): Promise<SessionView> {
  return invoke<SessionView>("get_session", { task_ref: taskRef });
}

/** A session on a task: in the host app, with no interface (after the system's own confirmation) or in a terminal. */
export function openSession(taskRef: number, mode: SessionMode): Promise<SessionRecordView> {
  return invoke<SessionRecordView>("open_session", { task_ref: taskRef, mode });
}

/** A page of a session's log or transcript, from line `cursor`: normalized text. */
export function getSessionTranscript(sessionRef: string, source: TranscriptSource, cursor: number): Promise<SessionPage> {
  return invoke<SessionPage>("get_session_transcript", { session_ref: sessionRef, source, cursor });
}

/** Stops a session the app holds. */
export function stopSession(sessionRef: string): Promise<SessionRecordView> {
  return invoke<SessionRecordView>("stop_session", { session_ref: sessionRef });
}

/** The sessions the app opened, newest first. */
export function listSessions(): Promise<SessionRecordView[]> {
  return invoke<SessionRecordView[]>("list_sessions");
}

/** The agents' services, the budget policy and the quota: what the settings' levers and the sidebar read. */
export function getLevers(): Promise<LeversView> {
  return invoke<LeversView>("get_levers");
}

/** Each project's wip and priority, from its Objective's registry. */
export function getProjectLevers(): Promise<ProjectLeversView[]> {
  return invoke<ProjectLeversView[]>("get_project_levers");
}

/** A project's wip and priority, as `project set` writes them: the registry, and the Objective's comment. */
export function setProjectLevers(projectId: string, wip: number | null, priority: number | null): Promise<ProjectLeversSetView> {
  return invoke<ProjectLeversSetView>("set_project_levers", { project_id: projectId, wip, priority });
}

/** The budget's levers: the local override of `policy set`, or its removal. */
export function setBudgetLevers(change: BudgetChange): Promise<PolicyView> {
  return invoke<PolicyView>("set_budget_levers", { change });
}

/** The dailies' chat: its schedule in the controller's configuration, the last chat, and whether the host is here. */
export function getDailiesSchedule(): Promise<DailiesView> {
  return invoke<DailiesView>("get_dailies_schedule");
}

export function setDailiesSchedule(change: DailiesChange): Promise<DailiesView> {
  return invoke<DailiesView>("set_dailies_schedule", { change });
}

/** The programs the app starts: their paths, as the core resolved them, their state and their last refusal. */
export function getPrograms(): Promise<ProgramsView> {
  return invoke<ProgramsView>("get_programs");
}

/** The system's question for every program to confirm; the core answers the area again. */
export function confirmPrograms(): Promise<ProgramsAnswer> {
  return invoke<ProgramsAnswer>("confirm_programs");
}

/** Whether the dailies' configuration file is committed in the regia's home: git, within its deadline. */
export function getDailiesFile(): Promise<DailiesFileView> {
  return invoke<DailiesFileView>("get_dailies_file");
}

/** The GitHub area, read only: the account gh signed in with, waited for at most ten seconds, and the tracker. */
export function getGithub(): Promise<GithubView> {
  return invoke<GithubView>("get_github");
}

/** Opens the dailies' chat now, never over one still open. */
export function startDailies(): Promise<DailiesStart> {
  return invoke<DailiesStart>("start_dailies");
}

/** The guided setup as the core reads it (#483), with the desk project's id when the field gives one. The core keeps
 * the state it read: the next step is checked against it. Rejects with the core's error, as text. */
export function getSetupStatus(desk: string | null = null): Promise<SetupView> {
  return invoke<SetupView>("get_setup_status", { desk });
}

/** A step of the setup: one value of a closed list. What it would write is asked first in the system's own window. */
export function runSetupStep(step: SetupStep): Promise<SetupAnswer> {
  return invoke<SetupAnswer>("run_setup_step", { step_id: step });
}

/** A step of the first project (#846): the look at the tracker, the system's folder picker, or the start with the three
 * answers, whose writes the system's own window asks about first. Rejects with the core's error, as text. */
export function runFirstProjectStep(step: FirstProjectStep): Promise<FirstProjectAnswer> {
  return invoke<FirstProjectAnswer>("run_first_project_step", { step });
}

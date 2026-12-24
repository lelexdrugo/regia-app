// The levers' fixtures, synthetic, in the shapes of app/src-tauri/src/levers.rs. `levers=` picks a state:
// `off` (the default: the probes refused, so no quota anywhere), `on` (the probes read), `error` (the read fails),
// `broken` (the agents' settings do not read), `override` (a change of the policy with an expiry and a note), `one`
// (one service enabled), `unread` (the consent given, the usage not read), `worst` (long names, everything on, a
// policy file that does not read).
import type {
  BudgetChange,
  BudgetView,
  DailiesChange,
  DailiesStart,
  DailiesView,
  ProgramView,
  ProgramsAnswer,
  ProgramsView,
  JobsView,
  LeversView,
  PolicyView,
  ProjectLeversSetView,
  ProjectLeversView,
  Service,
} from "../src/lib/bindings";
import type { LeversSource } from "../src/lib/levers";

function jobs(principal: Service, one: boolean): JobsView {
  const other: Service = principal === "claude" ? "codex" : "claude";
  return {
    orchestrator: principal,
    writing: principal,
    code: principal,
    review: one ? principal : other,
    review_degraded: one,
    review_fallback: principal,
    review_deadline_minutes: 20,
  };
}

function budget(read: boolean, unread = false): BudgetView {
  const window = (name: string, used: number) => ({
    name,
    state: "open" as const,
    used_pct: used,
    remaining_pct: 100 - used,
    reset: "2026-12-23 22:40",
    reset_in_s: 9000,
    reason: null,
  });
  const provider = (name: string, five: number) =>
    unread
      ? { provider: name, status: "unknown" as const, plan: null, reason: "the endpoint did not answer", windows: [] }
      : read
      ? { provider: name, status: "ok" as const, plan: "max", reason: null, windows: [window("5h", five), window("7d", 45)] }
      : { provider: name, status: "probe_off" as const, plan: null, reason: null, windows: [] };
  return { read: true, generated: "2026-12-23T18:00:00Z", providers: [provider("claude", 6), provider("codex", 40)], error: null };
}

function policy(state: string): PolicyView {
  const base: PolicyView = {
    automatic_max_pct: 75,
    backfill_max_pct: 50,
    open_per_project: 3,
    new_per_week: 5,
    proposal_caps: true,
    backfill: true,
    drain: false,
    source: "file",
    reason: null,
    local: null,
  };
  if (state === "override") {
    return {
      ...base,
      automatic_max_pct: 90,
      proposal_caps: false,
      source: "file_local",
      local: { state: "active", until: "2026-12-30 23:59", note: "a quiet week", levers: ["automatic_max_pct", "proposal_caps"], reason: null },
    };
  }
  if (state === "worst") {
    return {
      ...base,
      drain: true,
      source: "default_local",
      reason: "line 3: no `key: value`",
      local: {
        state: "ignored",
        until: null,
        note: null,
        levers: ["backfill_max_pct"],
        reason: "the backfill threshold is above the automatic work's",
      },
    };
  }
  return base;
}

const PROJECTS: ProjectLeversView[] = [
  { project: "alpha", objective: 1, wip: 2, priority: 1 },
  { project: "beta", objective: 2, wip: 3, priority: 2 },
  { project: "gamma", objective: 3, wip: null, priority: null },
];

const WORST: ProjectLeversView[] = [
  ...PROJECTS,
  { project: "a-very-long-project-identifier-that-goes-on-and-on-and-on-1234567", objective: 999999, wip: 10, priority: 1000 },
];

function dailiesOf(state: string): DailiesView {
  const schedule = state !== "nohome";
  return {
    configured: schedule ? "schedule" : "no_home",
    reason: null,
    hour: schedule ? 9 : null,
    minute: schedule ? 0 : null,
    days: schedule ? [0, 1, 2, 3, 4] : [],
    active: schedule ? true : null,
    last_launched: state === "open" ? "2026-12-22T08:10:21Z" : null,
    open: state === "open",
    closing_file: state === "open" ? "2026-12-22-0810.md" : null,
    host: state !== "nohost",
    state_error: null,
  };
}

/** Invented paths, never a machine's. */
function programsOf(state: string): ProgramsView {
  const row = (name: string, path: string | null, rest: Partial<ProgramView> = {}): ProgramView => ({
    name,
    path,
    state: path ? "confirmed" : "not_found",
    change: null,
    from: null,
    missing: path ? null : `${name} not found: install it, or set REGIA_${name.toUpperCase()} to its absolute path`,
    refused_at: null,
    ...rest,
  });
  const confirmed = state === "confirmed";
  const long = "D:\\tools\\a-folder-with-a-very-long-name-that-goes-on-and-on-and-on-1234567890\\été‹U+202E›\\bin\\claude.exe";
  return {
    unreadable: state === "unreadable",
    programs: [
      row("gh", "D:\\tools\\gh\\gh.exe"),
      row("git", "D:\\tools\\git\\cmd\\git.exe", confirmed ? {} : { state: "to_confirm", change: "moved", from: "E:\\old\\git\\git.exe" }),
      row("python", null),
      row("claude", state === "worst" ? long : "D:\\tools\\claude\\claude.exe", confirmed ? {} : { state: "to_confirm", change: "replaced", refused_at: "2026-12-23T08:15:00Z" }),
      row("codex", "D:\\tools\\npm\\codex.cmd", confirmed || state === "mixed" ? {} : { state: "to_confirm", change: "new" }),
      row("orca", state === "unreadable" ? "D:\\tools\\orca\\orca.exe" : null, state === "unreadable" ? { state: "to_confirm", change: "new" } : {}),
    ],
  };
}

export function leversOf(params: URLSearchParams): LeversSource {
  const state = params.get("levers") ?? "off";
  const principal: Service = params.get("principal") === "codex" ? "codex" : "claude";
  const one = state === "one";
  let current = policy(state);
  // `dailies=` picks the dailies' chat: `on` (the default: weekdays at 9, the host here, no chat open), `open` (the
  // last chat has no closing file yet), `nohost` (the host is not on this machine), `nohome` (no configuration),
  // `error` (the state does not read).
  const dailiesState = params.get("dailies") ?? "on";
  // `programs=` picks the programs: `mixed` (the default: one moved, one replaced and refused), `confirmed`, `unreadable`
  // (the file does not read: everything found is asked again), `worst` (every one to confirm, a long path), `error`.
  const programsState = params.get("programs") ?? "mixed";
  let programsView = programsOf(programsState);
  let dailiesView = dailiesOf(dailiesState);
  const view = (): LeversView => {
    const others: Service[] = one ? [] : [principal === "claude" ? "codex" : "claude"];
    return {
      services: {
        principal,
        services: [
          { service: "claude", enabled: state !== "broken" },
          { service: "codex", enabled: !one && state !== "broken" },
        ],
        jobs: state === "broken" ? null : jobs(principal, one),
        candidates: state === "broken" ? [] : others.map((service) => ({ service, jobs: jobs(service, false) })),
        error: state === "broken" ? "unknown field `colour`, expected one of `principal`, `services`" : null,
      },
      policy: current,
      policy_error: null,
      budget: budget(state === "on" || state === "worst", state === "unread"),
      consent: state === "on" || state === "worst" || state === "unread",
    };
  };
  return {
    read: () => (state === "error" ? Promise.reject("the agents' settings do not read") : Promise.resolve(view())),
    projects: () => (state === "error" ? Promise.reject("gh: not logged in") : Promise.resolve(state === "worst" ? WORST : PROJECTS)),
    setProject: (project: string, wip: number | null, priority: number | null): Promise<ProjectLeversSetView> => {
      const before = PROJECTS.find((row) => row.project === project) ?? PROJECTS[0]!;
      const changed = [
        ...(wip !== null ? [`wip ${before.wip ?? "—"} → ${wip}`] : []),
        ...(priority !== null ? [`priorità ${before.priority ?? "—"} → ${priority}`] : []),
      ];
      return Promise.resolve({
        levers: { ...before, wip: wip ?? before.wip, priority: priority ?? before.priority },
        written: changed.length > 0,
        changed,
        comment: 4242,
        warning: null,
      });
    },
    setBudget: (change: BudgetChange): Promise<PolicyView> => {
      if (change.reset) {
        current = policy("off");
        return Promise.resolve(current);
      }
      current = {
        ...current,
        automatic_max_pct: change.automatic_max_pct ?? current.automatic_max_pct,
        proposal_caps: change.proposal_caps ?? current.proposal_caps,
        source: "file_local",
        local: { state: "active", until: change.until ? "2026-12-24 06:00" : null, note: change.note ?? null, levers: ["automatic_max_pct"], reason: null },
      };
      return Promise.resolve(current);
    },
    dailies: () => (dailiesState === "error" ? Promise.reject("the state does not read") : Promise.resolve(dailiesView)),
    setDailies: (change: DailiesChange): Promise<DailiesView> => {
      dailiesView = { ...dailiesView, hour: change.hour, minute: change.minute, days: change.days, active: change.active };
      return Promise.resolve(dailiesView);
    },
    programs: () => (programsState === "error" ? Promise.reject("the programs do not read") : Promise.resolve(programsView)),
    confirmPrograms: (): Promise<ProgramsAnswer> => {
      programsView = {
        unreadable: false,
        programs: programsView.programs.map((row) => (row.state === "to_confirm" ? { ...row, state: "confirmed", change: null, from: null } : row)),
      };
      return Promise.resolve({ outcome: "confirmed", programs: programsView });
    },
    startDailies: (): Promise<DailiesStart> => {
      if (!dailiesView.host) return Promise.resolve({ outcome: "unavailable", reason: "orca: not found" });
      if (dailiesView.open) {
        return Promise.resolve({ outcome: "held_by_previous", launched_at: dailiesView.last_launched ?? "", closing_file: dailiesView.closing_file ?? "" });
      }
      dailiesView = { ...dailiesView, last_launched: "2026-12-23T09:00:00Z", open: true, closing_file: "2026-12-23-0900.md" };
      return Promise.resolve({ outcome: "launched", session: "chat-1" });
    },
  };
}

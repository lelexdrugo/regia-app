// The levers of the settings: the agents' services and principal, each project's wip and priority, and the
// budget's override. The app's commands, or the harness's fixtures, behind one source; and the sidebar's quota, which
// the same read gives.
import type {
  BudgetChange,
  DailiesChange,
  DailiesFileView,
  DailiesStart,
  DailiesView,
  GithubView,
  LeversView,
  PolicyView,
  ProgramsAnswer,
  ProgramsView,
  ProjectLeversSetView,
  ProjectLeversView,
  Service,
} from "./bindings";

export interface LeversSource {
  read: () => Promise<LeversView>;
  projects: () => Promise<ProjectLeversView[]>;
  setProject: (project: string, wip: number | null, priority: number | null) => Promise<ProjectLeversSetView>;
  setBudget: (change: BudgetChange) => Promise<PolicyView>;
  /** The dailies' chat: when the controller opens it by itself, and the button that opens it now. */
  dailies: () => Promise<DailiesView>;
  setDailies: (change: DailiesChange) => Promise<DailiesView>;
  startDailies: () => Promise<DailiesStart>;
  /** Whether the configuration's file is committed: asked once the form is drawn, so the form never waits on git. */
  dailiesFile: () => Promise<DailiesFileView>;
  /** The programs the app starts, and the system's question for those to confirm. */
  programs: () => Promise<ProgramsView>;
  confirmPrograms: () => Promise<ProgramsAnswer>;
  /** The GitHub area: the account gh signed in with, and the tracker of the configuration. */
  github: () => Promise<GithubView>;
}

/** The share of `service`'s 5-hour window used, when its probes read it; none otherwise. */
export function usedOf(view: LeversView, service: Service): number | null {
  const provider = view.budget.providers.find((p) => p.provider === service);
  if (!provider || provider.status !== "ok") return null;
  return provider.windows.find((w) => w.name === "5h")?.used_pct ?? null;
}

/** The sidebar's quota: the principal's 5-hour window, only with the owner's consent to the probes. The threshold where
 * nothing starts by itself is read on Claude's window, so it marks the meter only when Claude is the principal. */
export function quotaOf(view: LeversView): { service: string; used: number; threshold: number | null } | null {
  if (!view.consent) return null;
  const service = view.services.principal;
  const used = usedOf(view, service);
  if (used === null) return null;
  return { service, used, threshold: service === "claude" ? (view.policy?.automatic_max_pct ?? null) : null };
}

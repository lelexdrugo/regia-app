// The guided setup (#483): what the screens ask of the core, and the words of what a step misses. The core reads the
// state and keeps it; the screens only say it, and send one value of a closed list for each write.

import type { FirstProjectAnswer, FirstProjectStep, SetupAnswer, SetupItemView, SetupMissing, SetupStep, SetupStepName, SetupStepView, SetupView } from "./bindings";
import type { Catalog } from "./i18n";

/** The setup's commands: the app's, or the harness's fixtures. */
export interface SetupSource {
  status: (desk: string | null) => Promise<SetupView>;
  run: (step: SetupStep) => Promise<SetupAnswer>;
  /** A step of the first project (#846): the look, the folder, the start. */
  first: (step: FirstProjectStep) => Promise<FirstProjectAnswer>;
}

/** The longest id a desk project can have, as the core takes it (`DeskProject::MAX`). */
export const DESK_MAX = 41;

export function stepOf(view: SetupView | null, id: SetupStepName): SetupStepView | null {
  return view?.steps.find((step) => step.id === id) ?? null;
}

/** What `step` misses, with the reasons of the step it waits for in place of «checked after it»: the step that
 * stops it says why. */
export function reasons(view: SetupView | null, step: SetupStepView | null): SetupMissing[] {
  return (step?.missing ?? []).flatMap((missing): SetupMissing[] => {
    if (missing.kind !== "unchecked") return [missing];
    const before: SetupMissing[] = stepOf(view, missing.step)?.missing.filter((reason) => reason.kind !== "unchecked") ?? [];
    return before.length > 0 ? before : [missing];
  });
}

/** The items of the plan in one scope, in the plan's order. */
export function itemsIn(view: SetupView, scope: SetupItemView["scope"]): SetupItemView[] {
  return view.items.filter((item) => item.scope === scope);
}

/** The command that gives gh the scopes the plan asks for, from an item's own words: the text between the backticks
 * that runs `gh auth`, or none. */
export function ghCommand(detail: string): string | null {
  const found = /`(gh auth [^`]+)`/.exec(detail);
  return found?.[1] ?? null;
}

/** What a step misses, in the catalog's words, for its notice. The plan's own words, gh's and the files', are data. */
export function missingText(missing: SetupMissing, strings: Catalog): { text: string; raw: string | null } {
  switch (missing.kind) {
    case "unchecked":
      return { text: strings.message("setup-missing-unchecked", { step: strings.message(`setup-step-${missing.step}`) }), raw: null };
    case "program":
      return { text: strings.message("setup-missing-program", { program: missing.program }), raw: missing.why };
    case "unconfirmed":
      return { text: strings.message("setup-missing-unconfirmed"), raw: null };
    case "plan":
      return { text: strings.message("setup-missing-plan"), raw: missing.why };
    case "item":
      return { text: strings.message("setup-missing-item", { item: missing.item.name }), raw: missing.item.detail };
    case "login":
      return { text: strings.message("setup-missing-login", { login: missing.login, owner: missing.owner }), raw: null };
    case "configuration":
      return { text: strings.message("setup-missing-configuration"), raw: missing.why };
    case "local_different":
      return { text: strings.message("setup-missing-local-different"), raw: missing.path };
    case "local_to_write":
      return { text: strings.message("setup-missing-local-to-write"), raw: null };
    case "settings":
      return { text: strings.message("setup-missing-settings"), raw: missing.why };
    case "probes":
      return { text: strings.message("setup-missing-probes"), raw: null };
    case "other_tracker":
      return { text: strings.message("setup-missing-other-tracker"), raw: missing.configured };
  }
}

/** Whether the tracker step stops on something the guided setup leaves to the command line (#928/V4): another
 * login than the tracker's owner, a tracker that is not the configured one, a local configuration that says
 * something else. */
export function leftToTheCommandLine(view: SetupView): boolean {
  return view.steps.some((step) => step.missing.some((missing) => missing.kind === "login" || missing.kind === "other_tracker" || missing.kind === "local_different"));
}

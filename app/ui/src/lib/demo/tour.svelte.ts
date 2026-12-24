// The guided demo's tour (#845): seven steps over the app's own screens, each with the address that shows it and
// its words in the catalog (`demo-step-<id>`, `demo-text-<id>`). Back, Next and Skip move it; it never opens by
// itself, and it remembers nothing once the demo is left.
import { DECISION, PROJECT, PROPOSAL } from "./sample";

export interface Step {
  id: string;
  address: string;
}

export const STEPS: readonly Step[] = [
  { id: "brief", address: "#/brief" },
  { id: "proposal", address: `#/brief/${PROPOSAL}` },
  { id: "decision", address: `#/brief/${DECISION}` },
  { id: "daily", address: "#/daily" },
  { id: "moviola", address: `#/moviola/${PROJECT}` },
  { id: "console", address: "#/console" },
  { id: "idea", address: "#/idea" },
];

/** The index of the step named `id`, or none. */
export function stepIndex(id: string | null | undefined): number | null {
  const index = STEPS.findIndex((step) => step.id === id);
  return index < 0 ? null : index;
}

/** Where the tour is: its step, or skipped, with the bar left to explore the sample freely. */
export class Tour {
  index: number = $state(0);
  skipped: boolean = $state(false);

  constructor(index = 0) {
    this.index = Math.min(Math.max(0, index), STEPS.length - 1);
  }

  get step(): Step {
    return STEPS[this.index] ?? STEPS[0]!;
  }

  get first(): boolean {
    return this.index === 0;
  }

  get last(): boolean {
    return this.index === STEPS.length - 1;
  }
}

// Links that open in the system's browser (#820, threat model §3.7 point 6). The page opens none by itself: it sends the
// address of the link pressed to the core, which checks it again and, before a page outside github.com, asks the owner in
// the system's own window. What can open a link is given once, by the shell, to every screen under it: the app's command,
// the harness's record of it, or the guided demo's, which opens nothing.
import { getContext, setContext } from "svelte";

import type { LinkOutcome, LinkRefusal } from "./bindings";
import { isUnavailable, Unavailable } from "./demo/unavailable";

/** Asks for `url` to be opened, and answers what became of it. */
export type OpenLink = (url: string) => Promise<LinkOutcome>;

const KEY = Symbol("links");

export function provideLinks(open: OpenLink): void {
  setContext(KEY, open);
}

/** What opens a link here; where nobody gave it, as in a screen drawn alone by a proof, nothing opens. */
export function opensLinks(): OpenLink {
  return getContext<OpenLink | undefined>(KEY) ?? (() => Promise.reject(new Unavailable()));
}

/** Why the last link pressed did not open, for the page to say it with the address to copy. */
export type Unopened = { url: string } & (
  | { kind: "failed"; reason: string }
  | { kind: "refused"; reason: LinkRefusal }
  | { kind: "demo" }
);

/** A link pressed, and what is left to say of it. */
export class Press {
  /** Nothing for a link that opened, and for one the owner said no to: they know. */
  unopened: Unopened | null = $state.raw(null);
  #open: OpenLink;
  #busy = false;

  constructor(open: OpenLink) {
    this.#open = open;
  }

  /** A press while the last one waits for its answer, as when the system's window asks, opens nothing more. */
  async open(url: string): Promise<void> {
    if (this.#busy) {
      return;
    }
    this.#busy = true;
    this.unopened = null;
    try {
      const outcome = await this.#open(url);
      if (outcome.kind === "failed") {
        this.unopened = { url, kind: "failed", reason: outcome.reason };
      } else if (outcome.kind === "refused") {
        this.unopened = { url, kind: "refused", reason: outcome.reason };
      }
    } catch (error) {
      this.unopened = isUnavailable(error) ? { url, kind: "demo" } : { url, kind: "failed", reason: String(error) };
    } finally {
      this.#busy = false;
    }
  }
}

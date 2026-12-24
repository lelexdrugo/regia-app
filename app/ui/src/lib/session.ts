// The sessions on a task and the ideas (#478): what the screens ask of the core, the app's commands or the harness's
// fixtures, and the draft of an idea, kept on this computer until it is left (#551/V10).
import type { IdeaView, SessionMode, SessionPage, SessionRecordView, SessionView, TranscriptSource } from "./bindings";
import type { ProjectSummary } from "./moviola/types";

export interface SessionSource {
  /** The projects an idea can go to: the moviola's portfolio, the projects with a folder here. */
  projects: () => Promise<ProjectSummary[]>;
  leave: (project: string, text: string, discuss: boolean) => Promise<IdeaView>;
  view: (task: number) => Promise<SessionView>;
  open: (task: number, mode: SessionMode) => Promise<SessionRecordView>;
  page: (reference: string, source: TranscriptSource, cursor: number) => Promise<SessionPage>;
  stop: (reference: string) => Promise<SessionRecordView>;
  list: () => Promise<SessionRecordView[]>;
  /** Where the draft of an idea is kept: this computer's storage by default; none keeps no draft, as the guided demo
   * does (#845), so the person's own draft is never read or replaced there. */
  drafts?: Storage | null;
}

/** How often a running session's log is read again, in milliseconds. */
export const POLL_MS = 2000;

/** The idea being written: its project, its words and the box. */
export interface Draft {
  project: string;
  text: string;
  discuss: boolean;
}

const DRAFT_KEY = "idea-draft";

/** The draft left on this computer, or none. A value that does not read is none. */
export function loadDraft(storage: Storage | null = globalThis.localStorage ?? null): Draft | null {
  try {
    const value: unknown = JSON.parse(storage?.getItem(DRAFT_KEY) ?? "null");
    if (value && typeof value === "object") {
      const draft = value as Partial<Draft>;
      if (typeof draft.text === "string" && typeof draft.project === "string") {
        return { project: draft.project, text: draft.text, discuss: draft.discuss === true };
      }
    }
  } catch {
    // A draft that does not read is none.
  }
  return null;
}

/** Keeps the draft, or forgets it when it has no words. */
export function saveDraft(draft: Draft, storage: Storage | null = globalThis.localStorage ?? null): void {
  try {
    if (draft.text.trim() === "") {
      storage?.removeItem(DRAFT_KEY);
    } else {
      storage?.setItem(DRAFT_KEY, JSON.stringify(draft));
    }
  } catch {
    // A full or refused storage keeps no draft; the field still holds the words.
  }
}

export function forgetDraft(storage: Storage | null = globalThis.localStorage ?? null): void {
  try {
    storage?.removeItem(DRAFT_KEY);
  } catch {
    // Nothing to forget.
  }
}

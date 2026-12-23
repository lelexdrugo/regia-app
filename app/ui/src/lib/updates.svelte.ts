// The app's updates (docs/design/patterns.md, «Updates»): one state for the notice in the corner and for
// Settings › Updates. The check runs once at start and again from Settings; a newer release is downloaded by the
// core and waits for «Restart to update». Nothing installs without that click, and the app never restarts alone.
import type { UpdateCheck } from "./bindings";

/** Where the updates come from: the app's commands, or the harness's fixtures. */
export interface UpdateSource {
  /** This build's version. */
  version: string;
  check: () => Promise<UpdateCheck>;
  /** Installs the release the check downloaded and starts the app again; rejects when it couldn't. */
  install: () => Promise<void>;
}

export class Updates {
  readonly version: string;
  /** The last check's answer, or null before the first and after a failed install. */
  heard: UpdateCheck | null = $state(null);
  checking = $state(false);
  installing = $state(false);
  installFailed = $state(false);
  /** The person asked from Settings: only then does Settings say what the check found. */
  asked = $state(false);
  /** The notice was dismissed for this session. Settings still offers what it offered. */
  dismissed = $state(false);
  readonly #source: UpdateSource;

  constructor(source: UpdateSource) {
    this.#source = source;
    this.version = source.version;
  }

  /** The version ready to install, if any. */
  get ready(): string | null {
    return this.heard?.kind === "ready" ? this.heard.version : null;
  }

  /** The notice shows a ready update or an install that failed, until it is dismissed. */
  get noticed(): boolean {
    return !this.dismissed && (this.ready !== null || this.installFailed);
  }

  /** `asked` is true when the person clicked «Check for updates». */
  async check(asked = false): Promise<void> {
    if (this.checking || this.installing) return;
    this.asked = this.asked || asked;
    this.checking = true;
    try {
      this.heard = await this.#source.check();
    } catch (error) {
      this.heard = { kind: "failed", reason: String(error) };
    } finally {
      this.checking = false;
    }
    if (this.ready !== null) {
      this.installFailed = false;
    }
  }

  /** «Restart to update». On success the app closes; a failure is said, and the next check downloads again. */
  async install(): Promise<void> {
    if (this.installing) return;
    this.installing = true;
    this.installFailed = false;
    try {
      await this.#source.install();
    } catch {
      this.heard = null;
      this.installFailed = true;
      this.dismissed = false;
    } finally {
      this.installing = false;
    }
  }

  dismiss(): void {
    this.dismissed = true;
  }
}

// What a source of the guided demo answers for an action the demo cannot take (#845): copying for a chat, which
// needs the core's clipboard, and starting a session, which starts an agent. A screen that catches it says «Not
// available in the demo» instead of its own error, which would blame the system.
export class Unavailable extends Error {
  constructor() {
    super("not available in the demo");
    this.name = "Unavailable";
  }
}

export function isUnavailable(error: unknown): boolean {
  return error instanceof Unavailable;
}

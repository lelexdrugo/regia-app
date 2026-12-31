// Cargo marks its target/ with a CACHEDIR.TAG when it creates the folder, and the conformance tests find target/
// by that file. The harness writes under target/ too: in a fresh clone it may be the one that creates the folder,
// so it leaves the same mark. A file already there is left as it is.
import { mkdirSync, writeFileSync } from "node:fs";

const target = new URL("../../../target/", import.meta.url);
mkdirSync(target, { recursive: true });
try {
  writeFileSync(
    new URL("CACHEDIR.TAG", target),
    "Signature: 8a477f597d28d172789f06886806bc55\n" +
      "# This file is a cache directory tag created by the app's harness, as cargo would.\n" +
      "# For information about cache directory tags see https://bford.info/cachedir/\n",
    { flag: "wx" },
  );
} catch (error) {
  if (error.code !== "EEXIST") {
    throw error;
  }
}

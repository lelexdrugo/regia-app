// No string written in the code: the UX prototype's prove-i18n, on the app's views. Every view, in every state,
// is rendered in the pseudo-locale xx (harness/pseudo.ts): text with letters must come from the catalog, wrapped
// in ⟦ ⟧, or sit in an element marked data-raw, which holds text from others. The negative control: the harness's
// control page writes a string in the code. As information only, it counts the catalog's messages that no source
// names yet: most belong to screens that come with later slices.
//
// Then no word of format v1 as the app's own (#949): every view in English, where no text of the app has a word of the
// format, and no value stands as the format writes it, as the state of a step and the main direction's id did. The
// words come from the format's own files. Text from others that holds one within a sentence is theirs. Two places are
// left out, since they show what was written as it was written: the story as text, which is the command line's document
// byte for byte, and the details of a run in the console's log, closed until someone asks. The control: the two values
// put back.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";

import { open, show, VIEWS } from "./views.js";

const SCAN = `(() => {
  const found = [];
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const text = node.textContent.trim();
    const parent = node.parentElement;
    if (!/\\p{L}/u.test(text) || !parent || parent.closest("[data-raw], script, style")) continue;
    if (!text.includes("⟦") && !text.includes("⟧")) found.push(text.slice(0, 60));
  }
  for (const element of document.querySelectorAll("[aria-label], [placeholder], [title], [alt]")) {
    if (element.closest("[data-raw]")) continue;
    for (const name of ["aria-label", "placeholder", "title", "alt"]) {
      const value = element.getAttribute(name);
      if (value && /\\p{L}/u.test(value) && !value.includes("⟦")) found.push("@" + name + " " + value.slice(0, 50));
    }
  }
  return [...new Set(found)];
})()`;

/** A table of a format's file, name by name. */
function table(source, name) {
  const body = source.split(`\n[${name}]`)[1]?.split("\n[")[0] ?? "";
  return Object.fromEntries([...body.matchAll(/^(\w+) = "([^"]+)"/gm)].map((match) => [match[1], match[2]]));
}

/** The words a screen could show in place of the catalog's: the format's, but for the two that are English too. */
function formatWords(ui) {
  const read = (path) => readFileSync(join(ui, "../../crates", path), "utf8");
  const moviola = read("regia-core/formats/moviola_v1.toml");
  const controller = read("regia-controller/formats/controller_v1.toml");
  const main = /^main_direction = "([^"]+)"/m.exec(moviola)?.[1];
  const alive = table(controller, "finished.notes").alive;
  const lists = [
    ...["kinds", "health", "direction_status"].map((name) => table(moviola, name)),
    ...["decisions", "actions", "registry.states"].map((name) => table(controller, name)),
  ];
  const words = [main, alive, ...lists.flatMap((list) => Object.values(list))].filter((word) => word && !["gate", "milestone"].includes(word));
  return { main, alive, words: [...new Set(words)], complete: Boolean(main && alive) && lists.every((list) => Object.keys(list).length > 0) };
}

/** Where one of `words` is on the page: within a text of the app, or alone as a value in a text from others. */
const spoken = (words) => `(() => {
  const words = ${JSON.stringify(words)};
  const found = [];
  const look = (text, element, where) => {
    const parts = text.split(/[\\n·,;:()«»“”"\u0060]+/).map((part) => part.trim().toLowerCase());
    const raw = element.closest("[data-raw]") !== null;
    for (const word of words) {
      if (raw ? parts.includes(word) : new RegExp("(?<![\\\\p{L}-])" + word + "(?![\\\\p{L}-])", "iu").test(text)) found.push(where + word);
    }
  };
  const walker = document.createTreeWalker(document.getElementById("root"), NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (node.parentElement && !node.parentElement.closest("script, style, .story-document, .console-details")) look(node.textContent, node.parentElement, "");
  }
  for (const element of document.querySelectorAll("#root [aria-label], #root [placeholder], #root [title], #root [alt]")) {
    for (const name of ["aria-label", "placeholder", "title", "alt"]) look(element.getAttribute(name) ?? "", element, "@" + name + " ");
  }
  return [...new Set(found)];
})()`;

function ids(ui, language) {
  const folder = join(ui, "../../crates/regia-i18n/locales", language);
  return readdirSync(folder)
    .filter((file) => file.endsWith(".ftl"))
    .flatMap((file) => [...readFileSync(join(folder, file), "utf8").matchAll(/^([a-z][\w-]*)\s*=/gm)].map((match) => match[1]));
}

function sources(folder) {
  return readdirSync(folder).flatMap((name) => {
    const path = join(folder, name);
    if (statSync(path).isDirectory()) return sources(path);
    return /\.(svelte|ts)$/.test(name) ? [readFileSync(path, "utf8")] : [];
  });
}

export const catalog = {
  browser: true,
  async run({ ui, page, harness }) {
    const errors = page.consoleErrors.length;
    const failures = {};
    await open(page, harness, `${VIEWS[0]}&lang=xx`);
    for (const view of VIEWS) {
      const route = `${view}&lang=xx`;
      await show(page, route);
      const found = await page.evaluate(SCAN);
      if (found.length > 0) failures[route] = found;
    }
    await show(page, "#/control?data=planted&lang=xx");
    const control = await page.evaluate(SCAN);
    const caught = control.some((text) => text.startsWith("Written in the code"));

    // No word of format v1 in English (#949).
    const format = formatWords(ui);
    const italianisms = {};
    for (const view of VIEWS) {
      const route = `${view}&lang=en`;
      await show(page, route);
      const found = await page.evaluate(spoken(format.words));
      if (found.length > 0) italianisms[route] = found;
    }
    const putBack = [];
    for (const [route, selector, word] of [
      ["#/console?data=demo&lang=en", "[data-step-state]", format.alive],
      ["#/moviola/alpha?data=demo&lang=en", ".lane-facts .mono", format.main],
    ]) {
      await show(page, route);
      await page.evaluate(`(() => { const value = document.querySelector(${JSON.stringify(selector)}); value.textContent = ${JSON.stringify(word)}; value.setAttribute("data-raw", ""); })()`);
      putBack.push((await page.evaluate(spoken(format.words))).includes(word));
    }
    const leftOut = Object.keys(italianisms).length;

    const english = ids(ui, "en");
    const italian = ids(ui, "it");
    const code = sources(join(ui, "src")).join("\n");
    const named = english.filter((id) => code.includes(`"${id}"`));
    const sameIds = [...english].sort().join() === [...italian].sort().join();
    console.log(`views and states rendered in the pseudo-locale: ${VIEWS.length}`);
    console.log(`messages: ${english.length} in en, ${italian.length} in it, the same ids: ${sameIds ? "yes" : "no"}`);
    console.log(`named in src/: ${named.length}; not yet (information only: their screens come later): ${english.length - named.length}`);
    const failed = Object.keys(failures).length;
    console.log(`strings outside the catalog: ${failed === 0 ? "none" : `${failed} views`}`);
    for (const [route, found] of Object.entries(failures)) console.log(`  ${route}: ${JSON.stringify(found.slice(0, 5))}`);
    console.log(`negative control, a string written in the code: ${caught ? "caught" : "NOT CAUGHT"} ${JSON.stringify(control)}`);
    console.log(`views in English with a word of format v1, of ${format.words.length}: ${leftOut === 0 ? "none" : leftOut}`);
    for (const [route, found] of Object.entries(italianisms)) console.log(`  ${route}: ${JSON.stringify(found.slice(0, 5))}`);
    console.log(`negative control, a step's state and the main line's id as the format writes them: ${putBack.every(Boolean) ? "caught" : "NOT CAUGHT"}`);
    const newErrors = page.consoleErrors.slice(errors);
    console.log(`errors in the console: ${newErrors.length}`);
    for (const error of [...new Set(newErrors)].slice(0, 10)) console.log(`  ${error}`);
    return failed === 0 && caught && sameIds && format.complete && leftOut === 0 && putBack.every(Boolean) && newErrors.length === 0;
  },
};

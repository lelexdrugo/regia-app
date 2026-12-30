// Forced colours (#490, #748, #993, #995), for the proofs that read them: Chrome's emulated contrast theme, the
// system's colours as it writes them, and the mark of a choice, a line under the name of the one chosen and of no other.
// The theme draws a transparent border too, so a line is seen when it has a width and not the colour of the ground it
// lies on. The same reading serves the mark without the theme, in the lamp's colour.

/** The numbers of a computed colour, alone or at the end of a border: red, green, blue and the alpha, 1 if not written. */
function channels(text) {
  const numbers = text.slice(text.indexOf("rgb")).match(/[\d.]+/g).map(Number);
  return numbers.length === 3 ? [...numbers, 1] : numbers;
}

/** Highlight can have an alpha, as Chrome 158 writes it on CI's Linux and Chrome 148 on Windows does not: two colours
 * are compared as numbers, never as texts. */
export const sameColour = (a, b) => channels(a).join() === channels(b).join();

/** Turns Chrome's emulated contrast theme on or off. */
export const emulate = (page, on) =>
  page.send("Emulation.setEmulatedMedia", { features: on ? [{ name: "forced-colors", value: "active" }] : [] });

/** The colour `name`, the system's or a token's, on a probe that keeps its own. */
const colourOf = (page, name) => page.evaluate(`(() => {
  const probe = document.createElement("span");
  probe.style.cssText = "position:absolute;forced-color-adjust:none;color:${name}";
  document.body.append(probe);
  const { color } = getComputedStyle(probe);
  probe.remove();
  return color;
})()`);

/** Each element of `entries`: its name, whether it is the current one, its line and the ground the line lies on. The line
 * is `mark`'s in the entry, or the entry's own with no `mark`: its bottom border, its underline if `underline`, or the
 * border of its `::after` if `after`. With `under`, a line out of the flow fits when it is as wide as that element of the
 * entry, where it is, and not above its bottom. */
const read = (page, { entries, mark, underline, after, under }) => page.evaluate(`[...document.querySelectorAll(${JSON.stringify(entries)})].map((entry) => {
  const mark = ${mark ? `entry.querySelector(${JSON.stringify(mark)})` : "entry"};
  const current = entry.matches('[aria-current]:not([aria-current="false"]), [aria-pressed="true"]');
  const name = (mark ?? entry).textContent.trim();
  if (!mark) return { name, current, width: 0, colour: null, ground: null };
  const style = getComputedStyle(mark, ${after ? '"::after"' : "null"});
  if (${after} && style.content === "none") return { name, current, width: 0, colour: null, ground: null };
  let ground = mark;
  while (ground.parentElement && /^rgba.*, 0\\)$/.test(getComputedStyle(ground).backgroundColor)) ground = ground.parentElement;
  const line = ${underline}
    ? { width: style.textDecorationLine === "underline" ? Number.parseFloat(style.textDecorationThickness) : 0, colour: style.textDecorationColor }
    : { width: style.borderBottomStyle === "solid" ? Number.parseFloat(style.borderBottomWidth) : 0, colour: style.borderBottomColor };
  let fits = true;
  if (${under !== undefined}) {
    const [host, box] = [mark, entry.querySelector(${JSON.stringify(under ?? "")})].map((element) => element.getBoundingClientRect());
    const [left, top, width] = [style.left, style.top, style.width].map(Number.parseFloat);
    fits = Math.abs(host.left + left - box.left) <= 0.01 && Math.abs(width - box.width) <= 0.01 && host.top + top >= box.bottom - 0.01;
  }
  return { name, current, ...line, ground: getComputedStyle(ground).backgroundColor, fits };
})`);

/** Takes the selectors that begin with one of `starts` out of the page's rules whose media query names `feature`, until
 * its next load: the build joins rules that say the same, so a rule goes only with its last selector. How many went. */
const without = (page, starts, feature) => page.evaluate(`(() => {
  let gone = 0;
  for (const sheet of document.styleSheets) {
    for (const media of sheet.cssRules) {
      if (!media.media?.mediaText.includes(${JSON.stringify(feature)})) continue;
      for (let i = media.cssRules.length - 1; i >= 0; i--) {
        const selectors = media.cssRules[i].selectorText.split(", ");
        const left = selectors.filter((selector) => !${JSON.stringify(starts)}.some((start) => selector.startsWith(start)));
        gone += selectors.length - left.length;
        if (left.length === 0) media.deleteRule(i);
        else if (left.length < selectors.length) media.cssRules[i].selectorText = left.join(", ");
      }
    }
  }
  return gone;
})()`);

/**
 * The mark of a choice under forced colours, in the page as it is: the current entry has a 1 px line in Highlight, and
 * every other has none, or one in its ground's colour. `place.rules` begin the selectors that make it so. The negative
 * control takes them out, and must find the current entry wrong, and with a border every other that has a line too: the
 * theme draws them all. The page keeps the control's rules until its next load. With `lamp`, the same without the theme:
 * the line is in the lamp's colour, and `place.rules` are those of a narrow window.
 */
export async function onlyCurrent(page, place) {
  await emulate(page, !place.lamp);
  try {
    const wanted = await colourOf(page, place.lamp ? "var(--accent)" : "Highlight");
    const misread = (entries) => entries.filter(({ current, width, colour, ground, fits }) => {
      const seen = width > 0 && !sameColour(colour, ground);
      return current ? !(seen && width === 1 && sameColour(colour, wanted) && fits) : seen;
    }).map(({ name }) => name);
    const entries = await read(page, place);
    const wrong = misread(entries);
    const [on, off] = [true, false].map((current) => entries.filter((entry) => entry.current === current));
    const gone = await without(page, place.rules, place.lamp ? "width" : "forced-colors");
    const bare = misread(await read(page, place));
    const falls = entries.filter(({ current, width }) => current || (!place.underline && width > 0)).map(({ name }) => name);
    return {
      ok: on.length === 1 && off.length > 0 && wrong.length === 0,
      detail: `${wrong.length ? `wrong: ${wrong.join(", ")}; ` : ""}«${on[0]?.name}» ${on[0]?.width}px ${on[0]?.colour}, ${place.lamp ? "the lamp" : "Highlight"} ${wanted}; ${off.length} others ${[...new Set(off.map(({ width, colour, ground }) => (width ? `${width}px ${colour} on ${ground}` : "no line")))].join(", ")}`,
      caught: gone > 0 && bare.join() === falls.join(),
      control: `${gone} selectors out; wrong: ${bare.join(", ") || "none"}`,
    };
  } finally {
    await emulate(page, false);
  }
}

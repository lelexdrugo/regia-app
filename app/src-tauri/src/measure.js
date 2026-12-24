// Runs in the webview before the page's scripts, and only in a build with the `measure` feature: see measure.rs. It
// reads what the DOM says already and changes nothing. Observers alone, with no frame and no timer: a window that
// another covers gets neither in time. It stops watching once the brief is whole, so an app at rest carries no watch.
(() => {
  const said = new Set();
  const mark = (word) => {
    if (!said.has(word)) {
      said.add(word);
      void window.__TAURI_INTERNALS__.invoke("measure_mark", { mark: word });
    }
  };
  const watch = new MutationObserver(() => {
    if (!document.getElementById("root")?.childElementCount) {
      return;
    }
    mark("page");
    if (document.querySelector("[data-setup]")) {
      mark("setup");
    }
    const { brief, machine } = document.querySelector("[data-brief]")?.dataset ?? {};
    if (brief !== "ready" && brief !== "failed") {
      return;
    }
    mark(`brief-${brief}`);
    // Before the queue is there the second phase is `idle`, and `checking` until it answers.
    if (machine === "ready" || machine === "failed") {
      mark(`machine-${machine}`);
      watch.disconnect();
    }
  });
  watch.observe(document, {
    subtree: true,
    childList: true,
    attributes: true,
    attributeFilter: ["data-brief", "data-machine", "data-setup"],
  });
})();

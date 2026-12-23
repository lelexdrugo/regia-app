<script lang="ts">
  // The story as text: the text alternative of the stage, the core's `moviola export` of the whole project (the
  // document the CLI writes, the prototype's `esporta` byte for byte in Italian), in the language the app speaks. It is
  // shown as it comes, every byte: a timeline of every moment, then a section for each direction with its moments, the
  // decisions of each period as pointers and the references resolved on this machine. Closed at first, asked for only
  // when opened and let go when closed; asked again when the project, its timeline or the language changes, and a late
  // answer to an older ask is dropped. Titles, reasons and references are text from others.
  import type { Catalog } from "../../lib/i18n";
  import type { Model } from "../../lib/moviola/model";
  import type { MoviolaSource } from "../../lib/moviola/types";

  interface Props {
    strings: Catalog;
    source: MoviolaSource;
    project: string;
    /** The timeline shown: a new one asks for the story again. */
    model: Model;
  }

  let { strings, source, project, model }: Props = $props();

  type Story = { kind: "closed" } | { kind: "loading" } | { kind: "ready"; text: string } | { kind: "failed"; reason: string };
  let open = $state(false);
  let story: Story = $state({ kind: "closed" });
  // The last ask: an answer to an older one is dropped.
  let asked = 0;

  $effect(() => {
    const id = project;
    void strings;
    void model;
    // Closing counts as an ask too: an answer still on its way is dropped, and nothing is built in the closed view.
    const ask = ++asked;
    if (!open) {
      story = { kind: "closed" };
      return;
    }
    story = { kind: "loading" };
    source.story(id).then(
      (text) => {
        if (ask === asked) story = { kind: "ready", text };
      },
      (reason) => {
        if (ask === asked) story = { kind: "failed", reason: String(reason) };
      },
    );
  });
</script>

<details class="story-text" bind:open data-open={open ? "true" : "false"} data-state={story.kind}>
  <summary>{strings.message("moviola-text-title")}</summary>
  {#if story.kind === "loading"}
    <p class="faint" role="status">{strings.message("moviola-text-loading")}</p>
  {:else if story.kind === "failed"}
    <p class="faint" role="alert">{strings.message("moviola-text-failed")} <span data-raw>{story.reason}</span></p>
  {:else if story.kind === "ready"}
    <pre class="story-document" data-raw>{story.text}</pre>
  {/if}
</details>

<script lang="ts">
  // A memo whose language changes under it (#968, #439/D13). In the app the language is chosen in the settings, and going
  // there leaves the memo; here `window.harnessSpeak` changes it with an option chosen and not confirmed, so the proof
  // sees that the choice is a letter and no word. The seconds to undo are a fifth of one.
  import { untrack } from "svelte";

  import { Decisions, type DecisionSource } from "../src/lib/decisions.svelte";
  import type { Catalog } from "../src/lib/i18n";
  import Memo from "../src/screens/brief/Memo.svelte";

  interface Props {
    strings: Catalog;
    catalogFor: (language: string) => Catalog;
    source: DecisionSource;
    number: number;
    onready: () => void;
  }

  let { strings, catalogFor, source, number, onready }: Props = $props();

  let words: Catalog = $state.raw(untrack(() => strings));
  const decisions = untrack(() => new Decisions(source, 0.2));

  window.harnessSpeak = (language) => {
    words = catalogFor(language);
  };
</script>

<div class="screen">
  <Memo strings={words} {decisions} {number} due={null} step={() => null} remaining={() => null} reading={null} finish="#/speaking" {onready} />
</div>

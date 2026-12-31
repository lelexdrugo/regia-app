<script lang="ts">
  // A text of the tracker as it was written, with the links the core found in it (`split_links`, #820): the page looks for
  // none by itself (threat model §3.7). No space of this file's own between the parts: the text keeps its own.
  import type { TextPart } from "../bindings";
  import type { Catalog } from "../i18n";
  import ExternalLink from "./ExternalLink.svelte";

  interface Props {
    strings: Catalog;
    parts: TextPart[];
  }

  let { strings, parts }: Props = $props();
</script>

{#each parts as part, index (index)}{#if part.kind === "words"}<span data-raw>{part.text}</span>{:else}<ExternalLink {strings} url={part.url} text={part.text} host={part.host} />{/if}{/each}

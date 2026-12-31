<script lang="ts">
  // A link that opens in the system's browser (#820): a button, never an <a href>, so nothing navigates, drags or opens by
  // itself (threat model §3.7, point 6). It says that it opens, and what: the address is in its title when its text is not
  // the address. If the browser does not open, the address to copy shows under it.
  import type { Catalog } from "../i18n";
  import { opensLinks, Press } from "../links.svelte";
  import LinkNote from "./LinkNote.svelte";

  interface Props {
    strings: Catalog;
    url: string;
    /** What the button reads; the address itself without it. */
    text?: string;
    /** The text is data, of the tracker or of an address, and not the catalog's words. */
    raw?: boolean;
    /** The address's host, when the text does not say it: beside it, so the text cannot pass for another page. */
    host?: string | null;
    mono?: boolean;
    /** Given where the note cannot be beside the button, as in a heading: who gives it shows the note. */
    press?: Press | null;
  }

  let { strings, url, text = url, raw = true, host = null, mono = false, press = null }: Props = $props();
  const own = new Press(opensLinks());

  /** A double click is one press: its second click opens no second page. */
  function pressed(event: MouseEvent): void {
    if (event.detail <= 1) {
      void (press ?? own).open(url);
    }
  }

  const title = $derived(text === url ? strings.message("content-link-open") : strings.message("content-link-open-url", { url }));
</script>

<button type="button" class="link" class:mono data-raw={raw ? "" : undefined} data-url={url} {title} onclick={(event) => pressed(event)}
  >{text}{#if host}<span class="link-host" data-raw>{` (${host})`}</span>{/if}</button
>{#if !press}<LinkNote {strings} press={own} {url} />{/if}

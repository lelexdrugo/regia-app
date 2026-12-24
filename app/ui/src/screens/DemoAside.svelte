<script lang="ts">
  // What the guided demo shows in place of a screen that works on the person's own data (#845): the settings, the
  // guided setup and a session on a task, which would read or change this computer, or start an agent. It says so,
  // and offers the way out of the demo.
  import { onMount, tick } from "svelte";

  import type { Catalog } from "../lib/i18n";

  interface Props {
    strings: Catalog;
    onexit: () => void;
    onsettled?: () => void;
  }

  let { strings, onexit, onsettled }: Props = $props();

  onMount(() => void tick().then(() => onsettled?.()));
</script>

<div class="screen" data-demo-aside>
  <header class="titlerow">
    <div class="titlerow-main">
      <h1 tabindex="-1">{strings.message("demo-aside-title")}</h1>
      <p class="titlerow-sub">{strings.message("demo-aside-text")}</p>
    </div>
  </header>
  <p><button type="button" class="btn" onclick={onexit}>{strings.message("demo-exit")}</button></p>
</div>

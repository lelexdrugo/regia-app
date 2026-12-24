<script lang="ts">
  // The guided demo's bar (#845), above the shell for as long as the demo is open, so the sample is never taken for
  // the person's own data: «Sample data», the tour's step and what its screen is for, Back, Next and Skip, and «Exit
  // the demo», which goes back to where the person was. A move of the tour puts the focus on the step's words
  // (App.svelte), so a screen reader reads the new step and the keyboard reaches its buttons next. Skipped, the tour
  // leaves the bar to explore the sample freely, and can be resumed.
  import { STEPS, type Tour } from "../lib/demo/tour.svelte";
  import type { Catalog } from "../lib/i18n";

  interface Props {
    strings: Catalog;
    tour: Tour;
    onmove: (index: number) => void;
    onskip: () => void;
    onexit: () => void;
  }

  let { strings, tour, onmove, onskip, onexit }: Props = $props();
</script>

<section class="demo-bar" data-demo-bar data-step={tour.skipped ? "skipped" : tour.step.id} aria-label={strings.message("demo-bar")}>
  <span class="pill accent demo-sample">{strings.message("demo-sample")}</span>
  <div class="demo-words">
    {#if tour.skipped}
      <h2 id="demo-step" class="demo-step" tabindex="-1">{strings.message("demo-exploring")}</h2>
    {:else}
      <!-- The step's words describe its heading, so a screen reader reads both when the focus lands on it. -->
      <h2 id="demo-step" class="demo-step" tabindex="-1" aria-describedby="demo-text">
        {strings.message("demo-step", { n: tour.index + 1, total: STEPS.length, title: strings.message(`demo-step-${tour.step.id}`) })}
      </h2>
      <p class="demo-text" id="demo-text">{strings.message(`demo-text-${tour.step.id}`)}</p>
    {/if}
  </div>
  <div class="demo-actions">
    {#if tour.skipped}
      <button type="button" class="btn" data-tour="resume" onclick={() => onmove(tour.index)}>{strings.message("demo-resume")}</button>
    {:else}
      {#if !tour.first}
        <button type="button" class="btn" data-tour="back" onclick={() => onmove(tour.index - 1)}>{strings.message("demo-back")}</button>
      {/if}
      {#if !tour.last}
        <button type="button" class="btn primary" data-tour="next" onclick={() => onmove(tour.index + 1)}>{strings.message("demo-next")}</button>
        <button type="button" class="btn quiet" data-tour="skip" onclick={onskip}>{strings.message("demo-skip")}</button>
      {/if}
    {/if}
    <button type="button" class="btn" class:primary={tour.last && !tour.skipped} data-demo-exit onclick={onexit}>{strings.message("demo-exit")}</button>
  </div>
</section>

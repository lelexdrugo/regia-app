<script lang="ts">
  // The card of the moment under the pointer (#618), the prototype viewer's: what the moment is, without opening it.
  // Its mark, drawn by the stage's own renderer, its type and instant, its title, its direction with its state, its
  // health, then each sign beside the mark with what it means, and that a click opens it. An aid for the pointer alone,
  // so it is hidden from the accessibility tree: the list of moments and the status line say the same (Timeline.svelte,
  // lib/moviola/listbox.ts). The stage says which moment and where it is (lib/moviola/stage.ts, `onpoint`), only when
  // that changes: moving within a mark costs nothing. It floats above the screen, out of its flow and out of the
  // pointer's way, and comes and goes at once, as everything here. Titles and directions' names are text from others.
  import type { Catalog } from "../../lib/i18n";
  import { cardOf, placeCard } from "../../lib/moviola/card";
  import type { Model } from "../../lib/moviola/model";
  import type { Pointed } from "../../lib/moviola/stage";
  import { HEALTH_ID, KIND_ID, signWords, stateWords, timecode } from "../../lib/moviola/text";

  interface Props {
    strings: Catalog;
    model: Model;
    at: Pointed;
    /** The moment is open already: the card does not offer to open it. */
    chosen: boolean;
    /** Draws the moment's mark on a small canvas, in the stage's palette and density. */
    paint: (canvas: HTMLCanvasElement, index: number) => void;
  }

  let { strings, model, at, chosen, paint }: Props = $props();

  const TONE = { healthy: "positive", at_risk: "negative", waiting_on_owner: "accent" } as const;
  const card = $derived(cardOf(model, at.index));
  let element: HTMLElement | undefined = $state();
  let mark: HTMLCanvasElement | undefined = $state();

  $effect(() => {
    if (mark) paint(mark, at.index);
  });

  // Measured in the page once its words are in, and placed before it is painted: another moment, another language or
  // the last line gone is another size. Its room is the shell's box, which the guided demo's bar makes shorter than the
  // window; there the shell also holds and cuts what is fixed in it, so the place is counted from where the card's own
  // zero is, wherever that is.
  $effect(() => {
    void [card, strings, chosen];
    if (!element) return;
    element.style.left = element.style.top = "0";
    const { left, top, width, height } = element.getBoundingClientRect();
    const room = element.closest(".shell")?.getBoundingClientRect() ?? { left: 0, top: 0, right: innerWidth, bottom: innerHeight };
    const place = placeCard(at.around, { w: width, h: height }, room);
    element.style.left = `${place.x - left}px`;
    element.style.top = `${place.y - top}px`;
  });
</script>

<div class="moment-card" aria-hidden="true" data-card={model.nodes[at.index]?.milestone.id} bind:this={element}>
  <div class="card-head">
    <canvas class="card-mark" data-field="mark" bind:this={mark}></canvas>
    <span class="card-kind" data-field="kind">{strings.message(KIND_ID[card.kind])}</span>
    <span class="mono faint" data-field="when">{timecode(strings, card.t)}</span>
  </div>
  <div class="card-title" data-field="title" data-raw>{card.title}</div>
  <dl class="card-rows">
    <dt>{strings.message("moviola-card-direction")}</dt>
    <dd data-field="direction">
      {#if card.direction.main}
        <span>{strings.message("moviola-direction-main-title")}</span>
      {:else}
        <span data-raw>{card.direction.name}</span>
      {/if}
      <span class="faint">· {stateWords(strings, card.direction.status)}</span>
    </dd>
    <dt>{strings.message("moviola-health")}</dt>
    <dd data-field="health">
      {#if card.health}
        <span class="pill {TONE[card.health]}">{strings.message(HEALTH_ID[card.health])}</span>
        <span class="faint">{strings.message("moviola-at-then")}</span>
      {:else}
        <span class="faint">{strings.message("moviola-not-declared")}</span>
      {/if}
    </dd>
    {#each card.signs as sign (sign.sign)}
      <!-- The sign as the stage draws it: a mark, not a word of the catalog. -->
      <dt><span class="card-sign" data-raw>{sign.sign}</span></dt>
      <dd data-field="sign">{signWords(strings, sign)}</dd>
    {/each}
  </dl>
  {#if !chosen}
    <div class="faint" data-field="click">{strings.message("moviola-card-open")}</div>
  {/if}
</div>

<script module lang="ts">
  import type { UpdateCheck } from "../lib/bindings";

  /** This build's version, and the round of updates the core runs at start, run now (`check_for_update`). */
  export interface Updates {
    version: string;
    check: () => Promise<UpdateCheck>;
  }
</script>

<script lang="ts">
  // The settings this version has, in their general area: how the app looks and how dense it is, each a group of
  // radio buttons, so the arrow keys move within it; whether the system opens the app at login (#481), a checkbox.
  // Each saves itself. Then the updates: a button that runs the round of the start now, whose question is the
  // system's, not the page's (#812).
  import type { Density, Direction, LanguageTag } from "../lib/bindings";
  import type { Catalog } from "../lib/i18n";
  import { DENSITIES, DIRECTIONS, type Look, type Saving } from "../lib/look";
  import LanguageSwitch from "../shell/LanguageSwitch.svelte";

  interface Props {
    strings: Catalog;
    catalogFor: (language: LanguageTag) => Catalog;
    look: Look;
    /** What the last save said. */
    saving: Saving;
    onlook: (change: Partial<Look>) => void;
    onlanguage: (language: LanguageTag) => void;
    /** «Open at login» (#481), off unless the owner turns it on. */
    login: boolean;
    onlogin: (on: boolean) => void;
    /** None where nothing updates, as in the harness. */
    updates?: Updates | null;
  }

  let { strings, catalogFor, look, saving, onlook, onlanguage, login, onlogin, updates = null }: Props = $props();

  let checking = $state(false);
  let heard: UpdateCheck | null = $state(null);

  const HEARD: Record<Exclude<UpdateCheck["kind"], "failed">, string> = {
    up_to_date: "settings-updates-current",
    declined: "settings-updates-declined",
    installed: "settings-updates-installed",
    busy: "settings-updates-busy",
    unavailable: "settings-updates-unavailable",
  };

  async function check(run: Updates): Promise<void> {
    checking = true;
    heard = null;
    try {
      heard = await run.check();
    } catch (error) {
      heard = { kind: "failed", reason: String(error) };
    } finally {
      checking = false;
    }
  }

  const DIRECTION_NAMES: Record<Direction, string> = {
    montaggio: "dir-montaggio",
    foglio: "dir-foglio",
    nero: "dir-nero",
  };
  const DENSITY_NAMES: Record<Density, string> = {
    compact: "settings-density-compact",
    comfortable: "settings-density-comfortable",
  };
</script>

<div class="screen">
  <header class="titlerow">
    <h1 tabindex="-1">{strings.message("settings-title", { area: strings.message("settings-area-general") })}</h1>
  </header>
  <div class="settings">
    <section class="setting" aria-labelledby="setting-language">
      <div class="setting-label">
        <h2 id="setting-language">{strings.message("settings-language")}</h2>
        <p class="note">{strings.message("settings-language-help-app")}</p>
      </div>
      <LanguageSwitch {strings} {catalogFor} name="language-settings" labelledby="setting-language" {onlanguage} />
    </section>
    <section class="setting" aria-labelledby="setting-look">
      <div class="setting-label">
        <h2 id="setting-look">{strings.message("settings-look")}</h2>
        <p class="note" id="setting-look-help">{strings.message("settings-look-help-three")}</p>
      </div>
      <div class="choices" role="radiogroup" aria-labelledby="setting-look" aria-describedby="setting-look-help">
        {#each DIRECTIONS as direction (direction)}
          <label class="choice">
            <input
              type="radio"
              name="direction"
              value={direction}
              checked={look.direction === direction}
              onchange={() => onlook({ direction })}
            />
            <span>{strings.message(DIRECTION_NAMES[direction])}</span>
          </label>
        {/each}
      </div>
    </section>
    <section class="setting" aria-labelledby="setting-login">
      <div class="setting-label">
        <h2 id="setting-login">{strings.message("settings-login")}</h2>
        <p class="note" id="setting-login-help">{strings.message("settings-login-help")}</p>
      </div>
      <div class="choices">
        <label class="choice">
          <input
            type="checkbox"
            name="open-at-login"
            checked={login}
            aria-describedby="setting-login-help"
            onchange={(event) => onlogin(event.currentTarget.checked)}
          />
          <span>{strings.message("settings-login-on")}</span>
        </label>
      </div>
    </section>
    <section class="setting" aria-labelledby="setting-density">
      <div class="setting-label">
        <h2 id="setting-density">{strings.message("settings-density")}</h2>
        <p class="note" id="setting-density-help">{strings.message("settings-density-help")}</p>
      </div>
      <div class="choices" role="radiogroup" aria-labelledby="setting-density" aria-describedby="setting-density-help">
        {#each DENSITIES as density (density)}
          <label class="choice">
            <input
              type="radio"
              name="density"
              value={density}
              checked={look.density === density}
              onchange={() => onlook({ density })}
            />
            <span>{strings.message(DENSITY_NAMES[density])}</span>
          </label>
        {/each}
      </div>
    </section>
    {#if updates}
      {@const run = updates}
      <section class="setting" aria-labelledby="setting-updates">
        <div class="setting-label">
          <h2 id="setting-updates">{strings.message("settings-updates")}</h2>
          <p class="note" id="setting-updates-help">{strings.message("settings-updates-help", { version: run.version })}</p>
        </div>
        <div class="choices">
          <button type="button" class="btn" disabled={checking} aria-describedby="setting-updates-help" onclick={() => check(run)}>
            {strings.message(checking ? "settings-updates-checking" : "settings-updates-check")}
          </button>
          <p class="note" role="status">
            {#if heard?.kind === "failed"}
              <span class="warning">{strings.message("settings-updates-failed", { reason: heard.reason })}</span>
            {:else if heard}
              {strings.message(HEARD[heard.kind])}
            {/if}
          </p>
        </div>
      </section>
    {/if}
  </div>
  <p class="saving note" role="status">
    {#if saving.kind === "saved"}
      {strings.message("settings-saved")}
    {:else if saving.kind === "failed"}
      <span class="warning">{strings.message("settings-save-failed", { reason: saving.reason })}</span>
    {/if}
  </p>
</div>
